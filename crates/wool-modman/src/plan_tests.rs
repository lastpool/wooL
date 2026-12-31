//! Adding and putting back, ZIPs that mean harm, and changes that fail halfway.

use super::tests::Temp;
use super::zip::{MOST, Most, Zip};
use super::*;

/// A file of a ZIP made here, with what a hostile one would say of it.
struct File<'a> {
    name: &'a [u8],
    data: Vec<u8>,
    deflate: bool,
    flags: u16,
    attributes: u32,
    /// Said in place of the true ones.
    size: Option<u32>,
    crc: Option<u32>,
    /// The name in the file's own header.
    own_name: Option<&'a [u8]>,
    /// Its header is said to be here.
    header: Option<u32>,
    /// Bytes after its packed ones, counted with them.
    tail: &'a [u8],
}

fn zipped<'a>(name: &'a str, data: &str) -> File<'a> {
    File {
        name: name.as_bytes(),
        data: data.into(),
        deflate: true,
        flags: 0,
        attributes: 0,
        size: None,
        crc: None,
        own_name: None,
        header: None,
        tail: &[],
    }
}

fn deflated(data: &[u8]) -> Vec<u8> {
    let mut buffer = vec![0u8; data.len() + 64];
    let config = zlib_rs::DeflateConfig {
        window_bits: -15,
        ..Default::default()
    };
    let (done, code) = zlib_rs::compress_slice(&mut buffer, data, config);
    assert_eq!(code, zlib_rs::ReturnCode::Ok);
    done.to_vec()
}

/// The bytes of a ZIP of `files`; `list_first` is where its list starts.
fn zip_of(files: &[File]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for f in files {
        let mut packed = if f.deflate {
            deflated(&f.data)
        } else {
            f.data.clone()
        };
        packed.extend(f.tail);
        let method: u16 = if f.deflate { 8 } else { 0 };
        let crc = f.crc.unwrap_or_else(|| zlib_rs::crc32::crc32(0, &f.data));
        let size = f.size.unwrap_or(f.data.len() as u32);
        let header = f.header.unwrap_or(out.len() as u32);
        let common = |out: &mut Vec<u8>| {
            out.extend(f.flags.to_le_bytes());
            out.extend(method.to_le_bytes());
            out.extend([0u8; 4]);
            out.extend(crc.to_le_bytes());
            out.extend((packed.len() as u32).to_le_bytes());
            out.extend(size.to_le_bytes());
        };
        let own = f.own_name.unwrap_or(f.name);
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(20u16.to_le_bytes());
        common(&mut out);
        out.extend((own.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(own);
        out.extend(&packed);

        list.extend(0x0201_4b50u32.to_le_bytes());
        list.extend([20u8, 3, 20, 0]);
        common(&mut list);
        list.extend((f.name.len() as u16).to_le_bytes());
        list.extend([0u8; 8]);
        list.extend(f.attributes.to_le_bytes());
        list.extend(header.to_le_bytes());
        list.extend(f.name);
    }
    let start = out.len() as u32;
    let count = (files.len() as u16).to_le_bytes();
    out.extend(&list);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(count);
    out.extend(count);
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0u8; 2]);
    out
}

/// Everything in the mods folder: each path, and a file's text.
fn all(dir: &Path) -> Vec<(PathBuf, Option<String>)> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path.clone());
                found.push((path, None));
            } else {
                let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
                found.push((path, Some(text)));
            }
        }
    }
    found.sort();
    found
}

/// A play folder with mods in it, and a game with archives.
fn play() -> Temp {
    let temp = Temp::new();
    temp.file("mods/a.dll", "a1");
    temp.file("mods/a.ini", "mine");
    temp.file("mods/disabled/b.asi", "b1");
    temp.file("mods/disabled/b.ini", "mine too");
    temp.file("mods/rpf/data/sky/clouds.rpf", "old clouds");
    temp.file("game/data/sky/clouds.rpf", "the game's");
    temp.file("game/data/city/signs.rpf", "the game's");
    temp.file("game/data/one/map.rpf", "the game's");
    temp.file("game/data/two/map.rpf", "the game's");
    temp
}

impl Temp {
    fn zip(&self, files: &[File]) -> PathBuf {
        let path = self.0.join("downloads").join("mod.zip");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, zip_of(files)).unwrap();
        path
    }

    fn plan(&self, files: &[PathBuf]) -> Result<Plan, Refused> {
        plan::plan_add(&self.mods(), Some(&self.0.join("game")), files)
    }
}

/// `plan`'s items as `name what`.
fn said(plan: &Plan) -> Vec<String> {
    plan.items
        .iter()
        .map(|i| format!("{} {:?}", i.name, i.what))
        .collect()
}

/// Opens a file as a program that uses it does: nobody else may move it.
fn in_use(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(path)
        .unwrap()
}

/// Windows' "used by another process".
fn is_in_use(refused: &Refused) -> bool {
    matches!(refused, Refused::Io(e) if e.raw_os_error() == Some(32))
}

#[test]
fn a_zip_is_added_as_its_plan_said() {
    let temp = play();
    let zip = temp.zip(&[
        zipped("New mod/", ""),
        zipped("New mod/new.asi", &"new".repeat(100_000)),
        zipped("New mod/New.ini", "its own"),
        zipped("New mod/other.ini", "of nothing"),
        zipped("New mod/a.dll", "a2"),
        zipped("New mod/a.ini", "not taken"),
        zipped("New mod/readme.txt", "hello"),
        File {
            deflate: false,
            ..zipped("New mod/data/sky/clouds.rpf", "new clouds")
        },
        zipped("signs.rpf", "new signs"),
        zipped("__MACOSX/New mod/._new.asi", "x"),
    ]);
    let before = all(&temp.mods());
    let plan = temp.plan(&[zip]).unwrap();
    assert_eq!(all(&temp.mods()), before, "a plan writes nothing");
    assert_eq!(
        said(&plan),
        [
            "new.asi New",
            "New.ini New",
            "a.dll Swap",
            "a.ini Keep",
            "clouds.rpf Swap",
            "signs.rpf New"
        ]
    );
    assert_eq!(
        plan.items[4].place.as_deref(),
        Some("data\\sky\\clouds.rpf")
    );
    assert_eq!(
        plan.items[5].place.as_deref(),
        Some("data\\city\\signs.rpf")
    );
    assert_eq!(plan.left_out, ["readme.txt", "other.ini"]);
    assert!(plan.replaces());

    let ids = plan.carry_out(true).unwrap();
    assert_eq!(
        ids,
        [
            "new.asi",
            "a.dll",
            "rpf\\data\\sky\\clouds.rpf",
            "rpf\\data\\city\\signs.rpf"
        ]
    );
    assert_eq!(temp.read("mods/new.asi"), "new".repeat(100_000));
    assert_eq!(temp.read("mods/New.ini"), "its own");
    assert_eq!(temp.read("mods/a.dll"), "a2");
    assert_eq!(temp.read("mods/a.ini"), "mine");
    assert_eq!(temp.read("mods/removed/a.dll"), "a1");
    assert_eq!(temp.read("mods/rpf/data/sky/clouds.rpf"), "new clouds");
    assert_eq!(
        temp.read("mods/removed/rpf/data/sky/clouds.rpf"),
        "old clouds"
    );
    assert_eq!(temp.read("mods/rpf/data/city/signs.rpf"), "new signs");
    assert_eq!(temp.read("game/data/sky/clouds.rpf"), "the game's");
    let left = fs::read_dir(temp.mods()).unwrap().flatten();
    assert!(
        !left
            .into_iter()
            .any(|e| e.file_name().to_string_lossy().contains("incoming"))
    );
}

#[test]
fn loose_files_are_added_and_a_mod_that_was_off_brings_its_settings() {
    let temp = play();
    let files = [
        temp.file("downloads/B.asi", "b2"),
        temp.file("downloads/b.ini", "not taken"),
        temp.file("downloads/lone.ini", "of nothing"),
        temp.file("downloads/notes.txt", "x"),
    ];
    let plan = temp.plan(&files).unwrap();
    assert_eq!(said(&plan), ["B.asi Swap", "b.ini Keep"]);
    assert_eq!(plan.left_out, ["notes.txt", "lone.ini"]);
    assert_eq!(plan.carry_out(true).unwrap(), ["B.asi"]);
    assert_eq!(temp.read("mods/B.asi"), "b2");
    assert_eq!(temp.read("mods/b.ini"), "mine too");
    assert_eq!(temp.read("mods/removed/b.asi"), "b1");
    assert!(!temp.has("mods/disabled/b.asi") && !temp.has("mods/disabled/b.ini"));
    assert_eq!(temp.read("downloads/B.asi"), "b2");
}

#[test]
fn what_is_no_mod_is_refused() {
    let temp = play();
    let before = all(&temp.mods());
    let text = temp.file("downloads/readme.txt", "x");
    let lone = temp.file("downloads/a.ini", "x");
    assert!(matches!(temp.plan(&[text, lone]), Err(Refused::NoMod)));
    assert!(matches!(temp.plan(&[]), Err(Refused::NoMod)));
    // A folder, whatever it is called.
    fs::create_dir_all(temp.0.join("downloads/folder.dll")).unwrap();
    let folder = temp.0.join("downloads/folder.dll");
    assert!(matches!(temp.plan(&[folder]), Err(Refused::NoMod)));
    let gone = temp.0.join("downloads/gone.dll");
    assert!(matches!(temp.plan(&[gone]), Err(Refused::Io(e)) if e.kind() == ErrorKind::NotFound));
    let zip = temp.zip(&[zipped("readme.txt", "x"), zipped("inner.zip", "x")]);
    assert!(matches!(temp.plan(&[zip]), Err(Refused::NoModInZip)));
    let own = temp.mods().join("a.dll");
    assert!(matches!(temp.plan(&[own]), Err(Refused::Itself(_))));
    let hash = temp.file("downloads/#x.dll", "x");
    assert!(matches!(temp.plan(&[hash]), Err(Refused::Name(_))));
    assert_eq!(all(&temp.mods()), before);
}

#[test]
fn an_archive_needs_its_place_in_the_game() {
    let temp = play();
    let place = |file: &str| {
        let path = temp.file(file, "new");
        temp.plan(&[path])
            .map(|plan| plan.items[0].place.clone().unwrap())
    };
    // The only one of its name, whatever its folder is called.
    assert_eq!(
        place("downloads/signs.rpf").unwrap(),
        "data\\city\\signs.rpf"
    );
    assert_eq!(
        place("downloads/any/SIGNS.rpf").unwrap(),
        "data\\city\\signs.rpf"
    );
    // One of two: its own folders say which.
    assert!(matches!(place("downloads/map.rpf"), Err(Refused::WhichOne(n)) if n == "map.rpf"));
    assert_eq!(
        place("downloads/My mod/data/two/map.rpf").unwrap(),
        "data\\two\\map.rpf"
    );
    assert!(matches!(place("downloads/no.rpf"), Err(Refused::NotTheGames(n)) if n == "no.rpf"));
    let path = temp.file("downloads/signs.rpf", "new");
    assert!(matches!(
        plan::plan_add(&temp.mods(), None, &[path]),
        Err(Refused::NoGame)
    ));
}

/// Each refusal, and that nothing at all came of it.
#[test]
fn hostile_zips_change_nothing() {
    let temp = play();
    let before = all(&temp.0.join("mods"));
    let refuse = |what: &str, files: &[File], right: &dyn Fn(&Refused) -> bool| {
        let zip = temp.zip(files);
        let refused = match temp.plan(std::slice::from_ref(&zip)) {
            Ok(plan) => plan.carry_out(true).expect_err(what),
            Err(refused) => refused,
        };
        assert!(right(&refused), "{what}: {refused:?}");
        assert_eq!(all(&temp.0.join("mods")), before, "{what}");
        assert!(
            !temp.has("evil.dll") && !temp.has("mods/evil.dll"),
            "{what}"
        );
    };
    let unsafe_name = |r: &Refused| matches!(r, Refused::Zip(ZipFault::Unsafe(_)));
    let unreadable = |r: &Refused| matches!(r, Refused::Zip(ZipFault::Unreadable));
    let locked = |r: &Refused| matches!(r, Refused::Zip(ZipFault::Locked));
    let twice = |r: &Refused| matches!(r, Refused::Twice(_));
    let good = || zipped("good.dll", "good");

    for name in [
        // Absolute, and up and out.
        "/evil.dll",
        "\\evil.dll",
        "//server/share/evil.dll",
        "\\\\?\\C:\\evil.dll",
        "../evil.dll",
        "..\\evil.dll",
        "a/../../evil.dll",
        "a\\..\\..\\evil.dll",
        "./evil.dll",
        "a//evil.dll",
        // Drives and streams.
        "C:/evil.dll",
        "C:evil.dll",
        "good.dll:evil.dll",
        "a:b/evil.dll",
        // Devices, and names Windows changes.
        "CON.dll",
        "nul.asi",
        "a/AUX/evil.dll",
        "com1.dll",
        "LPT\u{b9}.dll",
        "evil.dll.",
        "evil.dll ",
        "a./evil.dll",
        "a /evil.dll",
        "",
        "ev\u{0}il.dll",
        "ev\nil.dll",
        "evil?.dll",
        "e\"vil.dll",
        // Of a file that would not even be taken, and of a folder.
        "../readme.txt",
        "../",
        "CON/",
    ] {
        refuse(name, &[good(), zipped(name, "evil")], &unsafe_name);
    }
    // Links and devices of Unix, and Windows' links.
    for attributes in [0o120_777 << 16, 0o020_666 << 16, 0o010_644 << 16, 0x400] {
        refuse(
            "a link",
            &[
                good(),
                File {
                    attributes,
                    ..zipped("evil.dll", "x")
                },
            ],
            &unsafe_name,
        );
    }
    for flags in [1, 1 | 1 << 6, 1 << 13] {
        refuse(
            "locked",
            &[
                good(),
                File {
                    flags,
                    ..zipped("evil.dll", "x")
                },
            ],
            &locked,
        );
    }
    // Two for one place: as listed, in another case, once unpacked side by
    // side, and by the archives' places.
    refuse(
        "same",
        &[zipped("x.dll", "1"), zipped("x.dll", "2")],
        &twice,
    );
    refuse(
        "case",
        &[zipped("a/x.dll", "1"), zipped("A/X.DLL", "2")],
        &twice,
    );
    refuse(
        "folders",
        &[zipped("a/x.dll", "1"), zipped("b/X.dll", "2")],
        &twice,
    );
    refuse(
        "notes",
        &[good(), zipped("Readme.txt", "1"), zipped("readme.txt", "2")],
        &twice,
    );
    let settings = ["a/x.dll", "a/x.ini", "b/y.dll", "b/y.ini"].map(|n| zipped(n, "1"));
    assert!(temp.plan(&[temp.zip(&settings)]).is_ok());
    refuse(
        "archives",
        &[
            zipped("signs.rpf", "1"),
            zipped("q/data/city/signs.rpf", "2"),
        ],
        &twice,
    );
    // Not what was said: the checksum, the size, more than the size (a bomb).
    refuse(
        "crc",
        &[
            good(),
            File {
                crc: Some(1),
                ..zipped("evil.dll", "x")
            },
        ],
        &unreadable,
    );
    refuse(
        "short",
        &[
            good(),
            File {
                size: Some(9),
                ..zipped("evil.dll", "x")
            },
        ],
        &unreadable,
    );
    let bomb = zipped("evil.dll", "");
    let bomb = File {
        data: vec![0; 5 << 20],
        size: Some(100),
        ..bomb
    };
    refuse("bomb", &[good(), bomb], &unreadable);
    let more = File {
        tail: b"more",
        ..zipped("evil.dll", "x")
    };
    refuse("bytes after its own", &[good(), more], &unreadable);
    let stored = File {
        deflate: false,
        size: Some(9),
        ..zipped("evil.dll", "x")
    };
    refuse("stored", &[good(), stored], &unreadable);
    // Its own header says another name, or it uses another file's bytes.
    let other = File {
        own_name: Some(b"nice.dll"),
        ..zipped("evil.dll", "x")
    };
    refuse("two names", &[good(), other], &unreadable);
    let shared = File {
        header: Some(0),
        ..zipped("good.dll", "good")
    };
    let shared = File {
        own_name: Some(b"evil.dll"),
        ..shared
    };
    refuse(
        "shared bytes",
        &[zipped("evil.dll", "x"), shared],
        &unreadable,
    );
    // A whole file of its own inside another one's bytes.
    let inner = zip_of(&[zipped("good.dll", "good")]);
    let outer = File {
        data: inner,
        deflate: false,
        ..zipped("evil.dll", "")
    };
    let within = File {
        header: Some(30 + 8),
        ..zipped("good.dll", "good")
    };
    refuse("a file within a file", &[outer, within], &unreadable);
    // A name of a mod that is not text; one of a readme is only left out.
    refuse(
        "name",
        &[File {
            name: b"ev\xe9l.dll",
            ..zipped("", "x")
        }],
        &unreadable,
    );
    let readme = File {
        name: b"l\xe9ame.txt",
        ..zipped("", "x")
    };
    assert!(temp.plan(&[temp.zip(&[good(), readme])]).is_ok());
}

#[test]
fn damaged_zips_change_nothing() {
    let temp = play();
    let before = all(&temp.mods());
    let whole = zip_of(&[
        zipped("evil.dll", &"evil".repeat(1000)),
        zipped("two.dll", "two"),
    ]);
    let end = whole.len() - 22;
    let path = temp.0.join("downloads/mod.zip");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut wrongs: Vec<(String, Vec<u8>)> = vec![
        ("empty".into(), Vec::new()),
        ("no zip".into(), b"MZ this is a program".repeat(20)),
        (
            "bytes after its end".into(),
            [whole.as_slice(), b"more"].concat(),
        ),
        (
            "bytes before it".into(),
            [b"MZ".as_slice(), &whole].concat(),
        ),
    ];
    for cut in [1, 21, 22, 40, whole.len() / 2] {
        wrongs.push((format!("cut by {cut}"), whole[..whole.len() - cut].to_vec()));
    }
    // The end record: one file more, one less, a list elsewhere, another disk.
    for (at, value) in [(8, 3u8), (10, 3), (8, 1), (12, 0), (16, 0), (4, 1)] {
        let mut wrong = whole.clone();
        wrong[end + at] = value;
        wrongs.push((format!("end record byte {at} = {value}"), wrong));
    }
    let mut less = whole.clone();
    (less[end + 8], less[end + 10]) = (1, 1);
    wrongs.push(("a list longer than its files".into(), less));
    let mut big = whole.clone();
    big.splice(
        end..end,
        [&0x0706_4b50u32.to_le_bytes()[..], &[0; 16]].concat(),
    );
    wrongs.push(("a ZIP64".into(), big));
    for (what, bytes) in wrongs {
        fs::write(&path, bytes).unwrap();
        let refused = temp.plan(std::slice::from_ref(&path)).expect_err(&what);
        assert!(
            matches!(refused, Refused::Zip(ZipFault::Unreadable)),
            "{what}: {refused:?}"
        );
    }
    // Any one byte of it changed: refused, or the same as before, never a mix.
    for at in (0..whole.len()).step_by(3) {
        let mut wrong = whole.clone();
        wrong[at] ^= 0x55;
        fs::write(&path, wrong).unwrap();
        let Ok(plan) = temp.plan(std::slice::from_ref(&path)) else {
            continue;
        };
        if plan.items.iter().any(|i| i.size > 10_000) || plan.carry_out(true).is_err() {
            assert_eq!(all(&temp.mods()), before, "byte {at}");
            continue;
        }
        for item in &plan.items {
            let text = fs::read(temp.mods().join(&item.name)).unwrap();
            assert!(text == b"two" || text == b"evil".repeat(1000), "byte {at}");
            fs::remove_file(temp.mods().join(&item.name)).unwrap();
        }
        assert_eq!(all(&temp.mods()), before, "byte {at}");
    }
}

#[test]
fn a_zip_has_its_limits() {
    let temp = play();
    let files: Vec<File> = (0..3).map(|_| zipped("", "12345")).collect();
    let names = ["1.dll", "2.dll", "3.dll"];
    let files: Vec<File> = files
        .into_iter()
        .zip(names)
        .map(|(f, n)| File {
            name: n.as_bytes(),
            ..f
        })
        .collect();
    let zip = temp.zip(&files);
    let bytes = fs::metadata(&zip).unwrap().len();
    let exact = || Most {
        entries: 3,
        bytes,
        list: 3 * 51,
        unpacked: 15,
    };
    let open = |most: Most| Zip::open_within(&zip, &most).map(|z| z.entries.len());
    assert_eq!(open(exact()).unwrap(), 3);
    for most in [
        Most {
            entries: 2,
            ..exact()
        },
        Most {
            bytes: bytes - 1,
            ..exact()
        },
        Most {
            list: 3 * 51 - 1,
            ..exact()
        },
        Most {
            unpacked: 14,
            ..exact()
        },
    ] {
        assert!(matches!(open(most), Err(ZipFault::TooLarge)));
    }
    // One that holds more than it says is stopped there, not at its end.
    let bomb = File {
        data: vec![0; 5 << 20],
        size: Some(100),
        ..zipped("evil.dll", "")
    };
    let mut bomb = Zip::open(&temp.zip(&[bomb])).unwrap();
    let (entry, out) = (bomb.entries[0].clone(), temp.0.join("out"));
    assert!(matches!(
        bomb.unpack(&entry, &out),
        Err(ZipFault::Unreadable)
    ));
    assert!(fs::metadata(&out).unwrap().len() <= 100);
    // The real ones: more files than allowed, more bytes than allowed.
    let names: Vec<String> = (0..=MOST.entries).map(|n| format!("{n}.txt")).collect();
    let many: Vec<File> = names.iter().map(|n| zipped(n, "")).collect();
    let refused = temp.plan(&[temp.zip(&many)]).unwrap_err();
    assert!(
        matches!(refused, Refused::Zip(ZipFault::TooLarge)),
        "{refused:?}"
    );
    let large: Vec<File> = names[..5]
        .iter()
        .map(|n| File {
            size: Some(0xF000_0000),
            ..zipped(n, "x")
        })
        .collect();
    let refused = temp.plan(&[temp.zip(&large)]).unwrap_err();
    assert!(
        matches!(refused, Refused::Zip(ZipFault::TooLarge)),
        "{refused:?}"
    );
}

#[test]
fn adding_that_fails_halfway_leaves_everything_as_it_was() {
    let temp = play();
    let zip = temp.zip(&[
        zipped("new.dll", "new"),
        zipped("new.ini", "new"),
        zipped("signs.rpf", "new signs"),
        zipped("b.asi", "b2"),
        zipped("a.dll", "a2"),
    ]);
    let plan = temp.plan(std::slice::from_ref(&zip)).unwrap();
    let before = all(&temp.mods());
    // The last one to be replaced is in use: four files are in place by then.
    let used = in_use(&temp.mods().join("a.dll"));
    assert!(is_in_use(&plan.carry_out(true).unwrap_err()));
    assert_eq!(all(&temp.mods()), before);
    drop(used);
    // Something no mod is lies in the way.
    fs::create_dir_all(temp.mods().join("new.ini")).unwrap();
    let before = all(&temp.mods());
    assert!(plan.carry_out(true).is_err());
    assert_eq!(all(&temp.mods()), before);
    fs::remove_dir(temp.mods().join("new.ini")).unwrap();
    // Then the very same plan goes through.
    assert_eq!(plan.carry_out(true).unwrap().len(), 4);
    assert_eq!(temp.read("mods/a.dll"), "a2");
    // And where there was no mods folder, none is left by a failure.
    let bad = temp.zip(&[File {
        crc: Some(1),
        ..zipped("x.dll", "x")
    }]);
    let nowhere = temp.0.join("other").join("mods");
    let plan = plan::plan_add(&nowhere, None, &[bad]).unwrap();
    assert!(plan.carry_out(true).is_err());
    assert!(!nowhere.exists());
}

#[test]
fn a_plan_that_is_no_longer_true_is_not_carried_out() {
    let temp = play();
    let zip = temp.zip(&[zipped("new.dll", "new")]);
    let changed = |plan: &Plan| matches!(plan.carry_out(true), Err(Refused::Changed));
    let plan = temp.plan(std::slice::from_ref(&zip)).unwrap();
    // A mod of that name came in since: it would be replaced unasked.
    temp.file("mods/new.dll", "by hand");
    assert!(changed(&plan));
    assert_eq!(temp.read("mods/new.dll"), "by hand");
    fs::remove_file(temp.mods().join("new.dll")).unwrap();
    // The ZIP is another one now.
    temp.zip(&[zipped("new.dll", "NEW")]);
    assert!(changed(&plan));
    temp.zip(&[zipped("new.dll", "new"), zipped("more.dll", "x")]);
    assert!(changed(&plan));
    // So is the loose file.
    let loose = temp.file("downloads/loose.dll", "one");
    let plan = temp.plan(std::slice::from_ref(&loose)).unwrap();
    fs::write(&loose, "another").unwrap();
    assert!(changed(&plan));
    assert!(!temp.has("mods/loose.dll") && !temp.has("mods/new.dll"));
}

#[test]
fn removed_mods_are_put_back_as_they_were() {
    let temp = play();
    let dir = temp.mods();
    let before = all(&dir);
    for (id, on) in [
        ("a.dll", true),
        ("b.asi", false),
        ("rpf\\data\\sky\\clouds.rpf", true),
    ] {
        let gone = remove(&dir, id).unwrap();
        assert!(
            !installed(&dir, |_| false)
                .unwrap()
                .iter()
                .any(|m| m.id == id)
        );
        assert!(removed(&dir).unwrap().iter().any(|r| r.id == gone));
        let plan = plan::plan_put_back(&dir, &gone).unwrap();
        assert!(!plan.replaces());
        assert_eq!(plan.carry_out(on).unwrap(), [id]);
    }
    assert!(removed(&dir).unwrap().is_empty());
    let files = |all: Vec<(PathBuf, Option<String>)>| -> Vec<_> {
        all.into_iter().filter(|(_, text)| text.is_some()).collect()
    };
    assert_eq!(files(all(&dir)), files(before));
    for id in [
        "a.dll",
        "..\\a.dll",
        "",
        "2\\a.dll",
        "C:\\x.dll",
        "rpf\\..\\..\\a.dll",
    ] {
        assert!(
            matches!(plan::plan_put_back(&dir, id), Err(Refused::Io(_))),
            "{id}"
        );
    }
}

#[test]
fn putting_back_exchanges_a_mod_and_its_settings() {
    let temp = play();
    let dir = temp.mods();
    remove(&dir, "a.dll").unwrap();
    temp.file("mods/disabled/A.dll", "a2");
    temp.file("mods/disabled/a.ini", "newer");
    let plan = plan::plan_put_back(&dir, "a.dll").unwrap();
    assert_eq!(said(&plan), ["a.dll Swap", "a.ini Swap"]);
    // In use: nothing moves.
    let before = all(&dir);
    let used = in_use(&dir.join("removed").join("a.ini"));
    assert!(is_in_use(&plan.carry_out(true).unwrap_err()));
    assert_eq!(all(&dir), before);
    drop(used);
    plan.carry_out(true).unwrap();
    assert_eq!(
        (temp.read("mods/a.dll"), temp.read("mods/a.ini")),
        ("a1".into(), "mine".into())
    );
    assert_eq!(temp.read("mods/removed/2/A.dll"), "a2");
    assert_eq!(temp.read("mods/removed/2/a.ini"), "newer");
    // One that went without settings leaves those that are there.
    temp.file("mods/removed/3/a.dll", "a3");
    let plan = plan::plan_put_back(&dir, "3\\a.dll").unwrap();
    assert_eq!(said(&plan), ["a.dll Swap"]);
    plan.carry_out(true).unwrap();
    assert_eq!(
        (temp.read("mods/a.dll"), temp.read("mods/a.ini")),
        ("a3".into(), "mine".into())
    );
}

#[test]
fn settings_go_with_their_mod_unless_another_needs_them() {
    let temp = play();
    let dir = temp.mods();
    set_enabled(&dir, "a.dll", false).unwrap();
    assert!(temp.has("mods/disabled/a.ini") && !temp.has("mods/a.ini"));
    set_enabled(&dir, "a.dll", true).unwrap();
    assert!(!temp.has("mods/disabled/a.ini") && temp.has("mods/a.ini"));
    // a.asi reads the same file: it stays while one of the two is on.
    temp.file("mods/a.asi", "sister");
    set_enabled(&dir, "a.dll", false).unwrap();
    assert!(temp.has("mods/a.ini"));
    remove(&dir, "a.dll").unwrap();
    assert!(temp.has("mods/a.ini"));
    set_enabled(&dir, "a.asi", false).unwrap();
    assert!(temp.has("mods/disabled/a.ini"));
    // Others in the way are not replaced.
    temp.file("mods/a.ini", "others");
    set_enabled(&dir, "a.asi", true).unwrap();
    assert_eq!(temp.read("mods/a.ini"), "others");
    assert_eq!(temp.read("mods/disabled/a.ini"), "mine");
}

#[test]
fn moves_that_fail_halfway_are_undone() {
    let temp = play();
    let dir = temp.mods();
    let before = all(&dir);
    // The mod moves, its settings are in use: the mod moves back.
    let used = in_use(&dir.join("a.ini"));
    assert_eq!(
        set_enabled(&dir, "a.dll", false)
            .unwrap_err()
            .raw_os_error(),
        Some(32)
    );
    assert_eq!(all(&dir), before);
    assert_eq!(remove(&dir, "a.dll").unwrap_err().raw_os_error(), Some(32));
    assert_eq!(all(&dir), before);
    drop(used);
    // A folder where the file would go.
    fs::create_dir_all(dir.join("disabled").join("a.dll")).unwrap();
    let before = all(&dir);
    assert_eq!(
        set_enabled(&dir, "a.dll", false).unwrap_err().kind(),
        ErrorKind::AlreadyExists
    );
    assert_eq!(all(&dir), before);
    // An archive the game has open, and the folders made for it.
    let used = in_use(&dir.join("rpf/data/sky/clouds.rpf"));
    assert!(set_enabled(&dir, "rpf\\data\\sky\\clouds.rpf", false).is_err());
    assert_eq!(all(&dir), before);
    drop(used);
    set_enabled(&dir, "RPF\\Data\\Sky\\Clouds.rpf", false).unwrap();
    assert!(temp.has("mods/disabled/rpf/data/sky/clouds.rpf"));
    set_enabled(&dir, "rpf\\data\\sky\\clouds.rpf", true).unwrap();
    assert_eq!(temp.read("mods/rpf/data/sky/clouds.rpf"), "old clouds");
}

#[test]
fn an_id_never_becomes_a_path() {
    let temp = play();
    let dir = temp.mods();
    temp.file("outside.rpf", "keep");
    let before = all(&temp.0);
    for id in [
        "rpf\\..\\..\\outside.rpf",
        "rpf\\C:\\outside.rpf",
        "rpf\\",
        "rpf",
        "rpf/data/sky/clouds.rpf",
        "disabled\\b.asi",
        "a.ini",
        "all-off.txt",
        "\\\\server\\a.dll",
    ] {
        assert!(set_enabled(&dir, id, false).is_err(), "{id}");
        assert!(remove(&dir, id).is_err(), "{id}");
        assert!(set_order(&dir, &[id.to_owned()]).is_err(), "{id}");
    }
    assert_eq!(all(&temp.0), before);
}

#[test]
fn the_whole_order_is_written_with_the_mods_that_are_off_in_their_places() {
    let temp = play();
    let dir = temp.mods();
    temp.file("mods/c.dll", "c");
    temp.file("mods/#d.dll", "d");
    temp.file("mods/load-order.txt", "# mine\r\nc.dll\r\ngone.dll\r\n");
    let order = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|&s| s.to_owned()).collect();
        set_order(&dir, &ids)
    };
    let now = || -> Vec<String> {
        let all = installed(&dir, |_| false).unwrap();
        all.into_iter()
            .filter(|m| m.kind != ModKind::Rpf)
            .map(|m| m.name)
            .collect()
    };
    assert_eq!(now(), ["c.dll", "#d.dll", "a.dll", "b.asi"]);
    order(&["a.dll", "B.ASI", "#d.dll", "c.dll"]).unwrap();
    assert_eq!(
        temp.read("mods/load-order.txt"),
        "# mine\r\na.dll\r\nb.asi\r\nc.dll\r\ngone.dll\r\n"
    );
    assert_eq!(now(), ["a.dll", "b.asi", "c.dll", "#d.dll"]);
    // Off or on, it stays where it is.
    set_enabled(&dir, "b.asi", true).unwrap();
    assert_eq!(now(), ["a.dll", "b.asi", "c.dll", "#d.dll"]);
    let before = all(&dir);
    assert!(order(&["a.dll", "nobody.dll"]).is_err());
    assert!(order(&["a.dll", "A.dll"]).is_err());
    assert_eq!(all(&dir), before);
}

#[test]
fn the_list_says_when_each_mod_loads() {
    let temp = play();
    let dir = temp.mods();
    temp.file("mods/z-early.dll", "z");
    temp.file("mods/winmm.dll", "w");
    temp.file("mods/load-early.txt", "Z-Early.dll\r\n");
    let turns = || -> Vec<(String, Turn)> {
        let all = installed(&dir, |name| name == "winmm.dll").unwrap();
        all.into_iter().map(|m| (m.name, m.turn)).collect()
    };
    let is = |name: &str, turn: Turn| (name.to_owned(), turn);
    assert_eq!(
        turns(),
        [
            is("winmm.dll", Turn::Early),
            is("z-early.dll", Turn::Early),
            is("a.dll", Turn::Ordered),
            is("b.asi", Turn::Ordered),
            is("clouds.rpf", Turn::None),
        ]
    );
    // A plugin host loads the .asi files itself, while it is on.
    temp.file("mods/ViceHook.dll", "host");
    let left = Turn::LeftTo("ViceHook.dll".into());
    assert_eq!(
        turns()[2..5],
        [
            is("ViceHook.dll", Turn::Ordered),
            is("a.dll", Turn::Ordered),
            is("b.asi", left)
        ]
    );
    set_enabled(&dir, "vicehook.dll", false).unwrap();
    assert!(turns().contains(&is("b.asi", Turn::Ordered)));
    // There twice: the one that is on is told of.
    temp.file("mods/disabled/a.dll", "older");
    let all = installed(&dir, |_| false).unwrap();
    let twins: Vec<bool> = all
        .iter()
        .filter(|m| m.name == "a.dll")
        .map(|m| m.enabled)
        .collect();
    assert_eq!(twins, [true]);
}

#[test]
fn the_last_start_is_read_as_it_was_written() {
    let temp = play();
    let logs = temp.0.join("logs");
    let mod_file = temp.mods().join("a.dll");
    let told = Outcome::of(&mod_file, Some(126)).unwrap();
    let odd = Outcome {
        name: "a\tb.asi".into(),
        size: 0,
        changed: 7,
        error: None,
    };
    // Without a logs folder nothing is written, and nothing is known.
    write_last_start(&logs, std::slice::from_ref(&told)).unwrap();
    assert!(!logs.exists() && read_last_start(&logs).is_empty());
    fs::create_dir_all(&logs).unwrap();
    write_last_start(&logs, &[told.clone(), odd.clone()]).unwrap();
    assert_eq!(read_last_start(&logs), [told.clone(), odd]);
    assert!(told.is_of(&mod_file) && !told.is_of(&temp.mods().join("disabled/b.asi")));
    // Another file of that name since: the word is not about it.
    fs::write(&mod_file, "a newer one").unwrap();
    assert!(!told.is_of(&mod_file));
    write_last_start(&logs, &[]).unwrap();
    assert!(read_last_start(&logs).is_empty());
    fs::write(
        logs.join(LAST_START_FILE),
        "failed x\t1\t1\ta\nfailed\nloaded\t1\n\u{0}",
    )
    .unwrap();
    assert!(read_last_start(&logs).is_empty());
}

#[test]
fn a_linked_archive_folder_into_the_game_is_refused() {
    let temp = play();
    let dir = temp.mods();
    temp.file("game/game_scarlett_master.exe", "");
    fs::remove_dir_all(dir.join("rpf")).unwrap();
    let link = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(dir.join("rpf"))
        .arg(temp.0.join("game"))
        .output();
    if !link.is_ok_and(|out| out.status.success()) {
        eprintln!("junctions unavailable: test skipped");
        return;
    }
    let file = temp.file("downloads/signs.rpf", "evil");
    let refused = temp.plan(&[file]).unwrap_err();
    assert!(
        matches!(&refused, Refused::Io(e) if is_wrong_place(e)),
        "{refused:?}"
    );
    assert!(is_wrong_place(
        &set_enabled(&dir, "a.dll", false).unwrap_err()
    ));
    assert!(is_wrong_place(
        &set_order(&dir, &["a.dll".into()]).unwrap_err()
    ));
    assert_eq!(temp.read("game/data/city/signs.rpf"), "the game's");
    fs::remove_dir(dir.join("rpf")).unwrap();
}
