//! The Mods page: what it shows of `<root>\mods`, and what it asks for, done
//! through `wool-modman`.
//!
//! Nothing the page sends is taken for a path. A mod is named by its id, which
//! is only compared with the ids of what is in the folder; files to add are
//! the ones dropped on the window or picked in Windows' dialog, kept here and
//! never told to the page. Adding is planned first, the page shows the plan,
//! and its number is all it sends back.
//!
//! The page hears of it by `wool.mods(...)` (the list), `wool.modsPlan(...)`
//! and `wool.modsSay(...)` (how something went, as a key of its texts).

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use wool_modman::{Installed, Plan, Refused, Turn, What, ZipFault};

use crate::files::{self, Paths};

/// How many names of files that are left out the page is told; of the rest
/// their count.
const NAMED_LEFT_OUT: usize = 4;

/// What the page's requests need kept between them.
#[derive(Default)]
pub struct Mods {
    /// The files last dropped on the window.
    pub dropped: Vec<PathBuf>,
    /// Files are being looked into or added, on a thread of their own.
    pub busy: bool,
    /// The plan shown, and its number.
    plan: Option<(u64, Plan)>,
    plans: u64,
    /// The mod last removed, and whether it was on.
    undo: Option<(String, bool)>,
    /// What was on when the game was last started: ids and sizes.
    at_start: Vec<(String, u64)>,
}

/// What a request comes to.
#[derive(Default)]
pub struct Answer {
    /// The list is read again and sent.
    pub list: bool,
    /// For `wool.modsSay`.
    pub say: Option<Value>,
    /// For `wool.modsPlan`.
    pub plan: Option<Value>,
    /// To be done on a thread of its own.
    pub work: Option<Work>,
    /// A folder or file to open.
    pub open: Option<PathBuf>,
    /// Windows' dialog is to ask for files.
    pub pick: bool,
}

/// What takes too long for the window's thread.
pub enum Work {
    Look { files: Vec<PathBuf>, game: Option<PathBuf> },
    Add(Plan),
}

/// How it ended.
pub enum Ended {
    Looked(Result<Plan, Refused>),
    Added { result: Result<Vec<String>, Refused>, replaced: bool },
}

pub fn dir(paths: &Paths) -> PathBuf {
    paths.root.join("mods")
}

impl Work {
    /// As [`Work::run`], and an end also where it breaks off: the window waits for one.
    pub fn run_to_an_end(self, dir: &Path) -> Ended {
        let run = std::panic::AssertUnwindSafe(|| self.run(dir));
        std::panic::catch_unwind(run).unwrap_or_else(|_| Ended::Looked(Err(io::Error::other("it broke off").into())))
    }

    fn run(self, dir: &Path) -> Ended {
        match self {
            Work::Look { files, game } => Ended::Looked(wool_modman::plan_add(dir, game.as_deref(), &files)),
            Work::Add(plan) => Ended::Added { result: plan.carry_out(true), replaced: plan.replaces() },
        }
    }
}

/// The page's words for an error (`e_<key>`), and the file's name in them.
fn told(refused: &Refused) -> (&'static str, Option<&str>) {
    match refused {
        Refused::NoMod => ("notMod", None),
        Refused::NoModInZip => ("noneIn", None),
        Refused::Zip(ZipFault::Locked) => ("zipLocked", None),
        Refused::Zip(ZipFault::TooLarge) => ("zipBig", None),
        Refused::Zip(_) => ("zipBad", None),
        Refused::Twice(name) => ("twice", Some(name)),
        Refused::Name(name) => ("name", Some(name)),
        Refused::Itself(name) => ("itself", Some(name)),
        Refused::NoGame => ("noGame", None),
        Refused::NotTheGames(name) => ("notGames", Some(name)),
        Refused::WhichOne(name) => ("which", Some(name)),
        Refused::Changed => ("changed", None),
        Refused::Io(error) => (io_told(error), None),
    }
}

fn io_told(error: &io::Error) -> &'static str {
    // Windows' numbers: a file another program uses or has locked a part of; a
    // full disk or quota; no right to it, or a disk that is read only.
    match error.raw_os_error() {
        Some(32 | 33) => "inUse",
        Some(39 | 112 | 1295) => "full",
        Some(5 | 19) => "rights",
        _ if wool_modman::is_wrong_place(error) => "inGame",
        _ => match error.kind() {
            ErrorKind::NotFound => "changed",
            ErrorKind::AlreadyExists => "inTheWay",
            _ => "fail",
        },
    }
}

fn failed(refused: &Refused) -> Value {
    let (key, name) = told(refused);
    json!({ "key": key, "bad": true, "n": name })
}

impl Mods {
    /// Does what the page asks with the command `cmd` (`None`: not one of the
    /// Mods page's). While files are being added nothing else is done.
    pub fn act(&mut self, cmd: &str, msg: &Value, paths: &Paths) -> Option<Answer> {
        let dir = dir(paths);
        let text = |key: &str| msg.get(key).and_then(Value::as_str).unwrap_or_default();
        let list = Answer { list: true, ..Default::default() };
        let after = |result: io::Result<()>| Answer {
            list: true,
            say: result.err().map(|error| failed(&Refused::Io(error))),
            ..Default::default()
        };
        Some(match cmd {
            "mods" => list,
            "modsFolder" => {
                let _ = std::fs::create_dir_all(&dir);
                Answer { open: Some(dir), ..Default::default() }
            }
            "modsLog" => {
                let log = files::logs(paths, usize::MAX).into_iter().find(|l| l.name.starts_with("wool-series"));
                Answer { open: log.map(|l| paths.logs().join(l.name)), ..Default::default() }
            }
            "modsCancel" => {
                self.plan = None;
                Answer::default()
            }
            "modsOn" | "modsOff" | "modsOrder" | "modsRemove" | "modsUndo" | "modsBack" | "modsPick" | "modsDropped"
            | "modsGo"
                if self.busy =>
            {
                list
            }
            "modsOn" => match msg.get("on").and_then(Value::as_bool) {
                Some(on) => after(wool_modman::set_enabled(&dir, text("id"), on)),
                None => list,
            },
            "modsOff" => match msg.get("off").and_then(Value::as_bool) {
                Some(off) => after(wool_modman::set_all_off(&dir, off)),
                None => list,
            },
            "modsOrder" => {
                let ids = msg.get("ids").and_then(Value::as_array).cloned().unwrap_or_default();
                let ids: Option<Vec<String>> = ids.iter().map(|id| id.as_str().map(str::to_owned)).collect();
                match ids {
                    Some(ids) if !ids.is_empty() => after(wool_modman::set_order(&dir, &ids)),
                    _ => list,
                }
            }
            "modsRemove" => self.remove(&dir, text("id")),
            "modsUndo" => match self.undo.take() {
                Some((id, on)) => self.put_back(&dir, &id, on),
                None => list,
            },
            "modsBack" => self.put_back(&dir, text("id"), true),
            "modsPick" => Answer { pick: true, ..Default::default() },
            "modsDropped" => {
                let files = std::mem::take(&mut self.dropped);
                self.look(files, paths)
            }
            "modsGo" => {
                let number = msg.get("plan").and_then(Value::as_u64);
                match self.plan.take() {
                    Some((n, plan)) if Some(n) == number => {
                        self.busy = true;
                        Answer { list: true, work: Some(Work::Add(plan)), ..Default::default() }
                    }
                    _ => Answer { say: Some(failed(&Refused::Changed)), ..list },
                }
            }
            _ => return None,
        })
    }

    /// Has `files` looked into: what adding them would change.
    pub fn look(&mut self, files: Vec<PathBuf>, paths: &Paths) -> Answer {
        if files.is_empty() || self.busy {
            return Answer::default();
        }
        self.busy = true;
        let game = files::game_dir(paths).filter(|dir| files::has_game(dir));
        Answer { work: Some(Work::Look { files, game }), ..Default::default() }
    }

    fn remove(&mut self, dir: &Path, id: &str) -> Answer {
        let mods = wool_modman::installed(dir, |_| false).unwrap_or_default();
        let was_on = mods.iter().find(|m| m.id == id).is_some_and(|m| m.enabled);
        match wool_modman::remove(dir, id) {
            Ok(gone) => {
                self.undo = Some((gone, was_on));
                let say = json!({ "key": "gone", "n": file_name(id), "undo": true });
                Answer { list: true, say: Some(say), ..Default::default() }
            }
            Err(error) => Answer { list: true, say: Some(failed(&Refused::Io(error))), ..Default::default() },
        }
    }

    /// Puts a removed mod back at once, or shows what it would replace.
    fn put_back(&mut self, dir: &Path, id: &str, on: bool) -> Answer {
        let plan = match wool_modman::plan_put_back(dir, id) {
            Ok(plan) => plan,
            Err(refused) => return Answer { list: true, say: Some(failed(&refused)), ..Default::default() },
        };
        if plan.replaces() {
            return Answer { list: true, plan: Some(self.show(plan, true)), ..Default::default() };
        }
        let say = match plan.carry_out(on) {
            Ok(ids) => json!({ "key": "back", "n": file_name(id), "ids": ids }),
            Err(refused) => failed(&refused),
        };
        Answer { list: true, say: Some(say), ..Default::default() }
    }

    /// Keeps `plan` as the one shown; what the page shows of it.
    fn show(&mut self, plan: Plan, put_back: bool) -> Value {
        self.plans += 1;
        let items: Vec<Value> = plan
            .items
            .iter()
            .map(|i| {
                let what = match i.what {
                    What::New => "new",
                    What::Swap => "swap",
                    What::Keep => "keep",
                };
                json!({ "name": i.name, "kind": i.kind.as_str(), "size": i.size, "place": i.place, "what": what })
            })
            .collect();
        let shown = json!({
            "plan": self.plans,
            "back": put_back,
            "from": if put_back { Vec::new() } else { plan.files() },
            "items": items,
            "left": plan.left_out.iter().take(NAMED_LEFT_OUT).collect::<Vec<_>>(),
            "more": plan.left_out.len().saturating_sub(NAMED_LEFT_OUT),
        });
        self.plan = Some((self.plans, plan));
        shown
    }

    /// What the work on the other thread came to.
    pub fn ended(&mut self, ended: Ended) -> Answer {
        self.busy = false;
        match ended {
            Ended::Looked(Ok(plan)) => Answer { list: true, plan: Some(self.show(plan, false)), ..Default::default() },
            Ended::Looked(Err(refused)) => Answer { list: true, say: Some(failed(&refused)), ..Default::default() },
            Ended::Added { result, replaced } => {
                let say = match result {
                    Ok(ids) => json!({ "key": if replaced { "swapped" } else { "added" }, "ids": ids }),
                    Err(refused) => failed(&refused),
                };
                Answer { list: true, say: Some(say), ..Default::default() }
            }
        }
    }

    /// The game starts: what is on now is what it runs with.
    pub fn game_started(&mut self, paths: &Paths) {
        let mods = wool_modman::installed(&dir(paths), |_| false).unwrap_or_default();
        self.at_start = mods.into_iter().filter(|m| m.enabled).map(|m| (m.id, m.size)).collect();
    }

    /// What the page shows. `running`: the game runs, so a mod changed since its
    /// start is marked.
    pub fn list(&self, paths: &Paths, running: bool) -> Value {
        let dir = dir(paths);
        let last = wool_modman::read_last_start(&paths.logs());
        let game = files::game_dir(paths).filter(|dir| files::has_game(dir));
        let row = |m: Installed| {
            let failed = last.iter().find(|o| o.is_of(&m.path)).and_then(|o| o.error);
            // An archive the game has none of: it reads nothing in its place.
            let lost = matches!((&m.place, &game), (Some(place), Some(game)) if !game.join(place).is_file());
            let began_on = self.at_start.iter().any(|(id, size)| *id == m.id && *size == m.size);
            let (turn, host) = match &m.turn {
                Turn::Early => ("early", None),
                Turn::Ordered => ("order", None),
                Turn::LeftTo(host) => ("host", Some(host.clone())),
                Turn::None => ("", None),
            };
            json!({
                "id": m.id, "name": m.name, "kind": m.kind.as_str(), "place": m.place, "size": m.size,
                "on": m.enabled, "turn": turn, "host": host, "failed": failed, "lost": lost,
                "soon": running && m.enabled != began_on,
            })
        };
        let mods = wool_modman::installed(&dir, wool_modman::is_windows_dll);
        let gone = wool_modman::removed(&dir).unwrap_or_default();
        let gone = gone.into_iter().map(|r| {
            json!({ "id": r.id, "name": r.name, "kind": r.kind.as_str(), "size": r.size, "place": r.place, "changed": r.changed })
        });
        json!({
            "unread": mods.is_err(),
            "mods": mods.unwrap_or_default().into_iter().map(row).collect::<Vec<_>>(),
            "gone": gone.collect::<Vec<_>>(),
            "off": wool_modman::is_all_off(&dir),
            "busy": self.busy,
        })
    }
}

/// The file name at the end of an id.
fn file_name(id: &str) -> &str {
    id.rsplit('\\').next().unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A play folder with mods, and a game with an archive; removed when dropped.
    struct Play(PathBuf, Paths);

    impl Play {
        fn new(test: &str) -> Play {
            let root = std::env::temp_dir().join(format!("wool-launcher-mods-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let paths = Paths { root: root.join("play"), bin: root.join("play").join("bin") };
            let play = Play(root, paths);
            play.file("play/mods/a.dll", "a1");
            play.file("play/mods/a.ini", "mine");
            play.file("play/mods/b.asi", "b1");
            play.file("play/mods/disabled/c.dll", "c1");
            play.file("play/outside.dll", "keep");
            play.file("play/logs/x.txt", "");
            play.file("game/data/sky.rpf", "the game's");
            play.file(&format!("game/{}", files::GAME_EXE), "");
            files::save_game_dir(&play.1, &play.0.join("game")).unwrap();
            play
        }

        fn file(&self, relative: &str, text: &str) -> PathBuf {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        }

        fn has(&self, relative: &str) -> bool {
            self.0.join(relative).exists()
        }

        fn ask(&self, mods: &mut Mods, msg: Value) -> Answer {
            let cmd = msg["cmd"].as_str().unwrap().to_owned();
            mods.act(&cmd, &msg, &self.1).expect("a command of the Mods page")
        }

        /// The rows as `id on`.
        fn rows(&self, mods: &Mods) -> Vec<String> {
            let list = mods.list(&self.1, false);
            let rows = list["mods"].as_array().unwrap();
            rows.iter().map(|m| format!("{} {}", m["id"].as_str().unwrap(), m["on"])).collect()
        }

        fn work(&self, mods: &mut Mods, answer: Answer) -> Answer {
            let ended = answer.work.expect("work").run(&dir(&self.1));
            mods.ended(ended)
        }
    }

    impl Drop for Play {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn key(answer: &Answer) -> &str {
        answer.say.as_ref().map_or("", |s| s["key"].as_str().unwrap())
    }

    #[test]
    fn the_page_turns_orders_removes_and_puts_back() {
        let play = Play::new("asks");
        let mods = &mut Mods::default();
        assert_eq!(play.rows(mods), ["a.dll true", "b.asi true", "c.dll false"]);
        assert_eq!(key(&play.ask(mods, json!({ "cmd": "modsOn", "id": "c.dll", "on": true }))), "");
        play.ask(mods, json!({ "cmd": "modsOrder", "ids": ["c.dll", "b.asi", "a.dll"] }));
        play.ask(mods, json!({ "cmd": "modsOn", "id": "b.asi", "on": false }));
        assert_eq!(play.rows(mods), ["c.dll true", "b.asi false", "a.dll true"]);
        // Removed and undone: as it was, off and in its place.
        let gone = play.ask(mods, json!({ "cmd": "modsRemove", "id": "b.asi" }));
        assert_eq!(gone.say.unwrap(), json!({ "key": "gone", "n": "b.asi", "undo": true }));
        assert_eq!(mods.list(&play.1, false)["gone"][0]["id"], "b.asi");
        assert_eq!(key(&play.ask(mods, json!({ "cmd": "modsUndo" }))), "back");
        assert_eq!(play.rows(mods), ["c.dll true", "b.asi false", "a.dll true"]);
        assert_eq!(key(&play.ask(mods, json!({ "cmd": "modsUndo" }))), "");
        // Put back from the list of the removed: on.
        play.ask(mods, json!({ "cmd": "modsRemove", "id": "b.asi" }));
        assert_eq!(key(&play.ask(mods, json!({ "cmd": "modsBack", "id": "b.asi" }))), "back");
        assert_eq!(play.rows(mods), ["c.dll true", "b.asi true", "a.dll true"]);
        play.ask(mods, json!({ "cmd": "modsOff", "off": true }));
        assert_eq!(mods.list(&play.1, false)["off"], true);
        play.ask(mods, json!({ "cmd": "modsOff", "off": false }));
        assert_eq!(mods.list(&play.1, false)["off"], false);
        assert!(mods.act("play", &json!({}), &play.1).is_none());
    }

    #[test]
    fn a_name_the_page_makes_up_reaches_nothing() {
        let play = Play::new("names");
        let mods = &mut Mods::default();
        let before = play.rows(mods);
        for id in [
            json!("..\\outside.dll"),
            json!("../outside.dll"),
            json!(play.0.join("play").join("outside.dll")),
            json!("disabled\\c.dll"),
            json!("rpf\\..\\..\\outside.dll"),
            json!("C:a.dll"),
            json!("a.dll:x"),
            json!("CON.dll"),
            json!("a.ini"),
            json!(""),
            json!(null),
            json!(7),
            json!(["a.dll"]),
        ] {
            for cmd in ["modsOn", "modsRemove", "modsBack"] {
                let answer = play.ask(mods, json!({ "cmd": cmd, "id": id, "on": false }));
                let say = answer.say.unwrap_or_else(|| panic!("{cmd} {id}"));
                assert_eq!(say["bad"], true, "{cmd} {id}");
                assert!(answer.list && answer.plan.is_none() && answer.work.is_none());
            }
            let order = play.ask(mods, json!({ "cmd": "modsOrder", "ids": [id] }));
            assert!(order.say.is_none_or(|say| say["bad"] == true), "{id}");
        }
        for msg in [
            json!({ "cmd": "modsOn", "id": "a.dll" }),
            json!({ "cmd": "modsOn", "id": "a.dll", "on": "0" }),
            json!({ "cmd": "modsOff", "off": "yes" }),
            json!({ "cmd": "modsOrder" }),
            json!({ "cmd": "modsOrder", "ids": "a.dll" }),
            json!({ "cmd": "modsGo", "plan": 1 }),
            json!({ "cmd": "modsGo" }),
        ] {
            let answer = play.ask(mods, msg);
            assert!(answer.work.is_none());
        }
        assert_eq!(play.rows(mods), before);
        assert!(play.has("play/outside.dll") && !play.has("play/mods/load-order.txt"));
        assert!(!play.has("play/mods/all-off.txt"));
    }

    #[test]
    fn files_are_added_only_by_the_number_of_the_plan_shown() {
        let play = Play::new("adds");
        let mods = &mut Mods::default();
        mods.dropped = vec![
            play.file("down/a.dll", "a2"),
            play.file("down/sky.rpf", "mine"),
            play.file("down/readme.txt", "x"),
        ];
        let asked = play.ask(mods, json!({ "cmd": "modsDropped" }));
        assert!(mods.busy && mods.dropped.is_empty());
        // Meanwhile nothing else is changed.
        play.ask(mods, json!({ "cmd": "modsRemove", "id": "b.asi" }));
        assert!(play.has("play/mods/b.asi"));
        let plan = play.work(mods, asked).plan.unwrap();
        assert_eq!(plan["from"], json!(["a.dll", "sky.rpf", "readme.txt"]));
        assert_eq!(plan["items"][0], json!({ "name": "a.dll", "kind": "dll", "size": 2, "place": null, "what": "swap" }));
        assert_eq!(plan["items"][1]["place"], "data\\sky.rpf");
        assert_eq!((&plan["left"], &plan["more"]), (&json!(["readme.txt"]), &json!(0)));
        assert_eq!(std::fs::read_to_string(play.0.join("play/mods/a.dll")).unwrap(), "a1");

        // Another number is not it, and the plan is gone with the question.
        assert_eq!(key(&play.ask(mods, json!({ "cmd": "modsGo", "plan": 99 }))), "changed");
        mods.dropped = vec![play.file("down/a.dll", "a2")];
        let asked = play.ask(mods, json!({ "cmd": "modsDropped" }));
        let number = play.work(mods, asked).plan.unwrap()["plan"].clone();
        let going = play.ask(mods, json!({ "cmd": "modsGo", "plan": number }));
        let done = play.work(mods, going);
        assert_eq!(done.say.unwrap(), json!({ "key": "swapped", "ids": ["a.dll"] }));
        assert_eq!(std::fs::read_to_string(play.0.join("play/mods/a.dll")).unwrap(), "a2");
        assert!(play.has("play/mods/removed/a.dll"));
        // Putting the old one back asks first, as it takes the new one's place.
        let back = play.ask(mods, json!({ "cmd": "modsBack", "id": "a.dll" }));
        assert_eq!((back.plan.as_ref().unwrap()["back"].clone(), key(&back)), (json!(true), ""));
        play.ask(mods, json!({ "cmd": "modsCancel" }));
        assert!(play.ask(mods, json!({ "cmd": "modsGo", "plan": back.plan.unwrap()["plan"] })).work.is_none());
    }

    #[test]
    fn the_list_marks_what_failed_what_is_lost_and_what_waits_for_the_next_start() {
        let play = Play::new("marks");
        let mods = &mut Mods::default();
        play.file("play/mods/rpf/data/sky.rpf", "x");
        play.file("play/mods/rpf/data/none.rpf", "x");
        let bad = wool_modman::Outcome::of(&play.0.join("play/mods/b.asi"), Some(126)).unwrap();
        wool_modman::write_last_start(&play.1.logs(), &[bad]).unwrap();
        mods.game_started(&play.1);
        play.ask(mods, json!({ "cmd": "modsOn", "id": "a.dll", "on": false }));
        let marks = |running: bool| -> Vec<String> {
            let list = mods.list(&play.1, running);
            let row = |m: &Value| {
                let mark = |key: &str| (m[key] == true).then(|| key.to_owned());
                let failed = m["failed"].as_u64().map(|code| code.to_string());
                let marks: Vec<String> = [mark("soon"), mark("lost"), failed].into_iter().flatten().collect();
                format!("{} {}", m["name"].as_str().unwrap(), marks.join(" "))
            };
            list["mods"].as_array().unwrap().iter().map(row).collect()
        };
        assert_eq!(marks(true), ["a.dll soon", "b.asi 126", "c.dll ", "none.rpf lost", "sky.rpf "]);
        assert_eq!(marks(false)[0], "a.dll ");
        // Another file of that name since: it has not failed.
        play.file("play/mods/b.asi", "a newer one");
        assert_eq!(marks(false)[1], "b.asi ");
    }

    #[test]
    fn each_error_has_its_sentence() {
        let io = |code: i32| io_told(&io::Error::from_raw_os_error(code));
        assert_eq!([io(32), io(33), io(112), io(5), io(19)], ["inUse", "inUse", "full", "rights", "rights"]);
        assert_eq!([io(2), io(3), io(1)], ["changed", "changed", "fail"]);
        let play = Play::new("errors");
        let mods = &mut Mods::default();
        let mut say = |files: Vec<PathBuf>| {
            mods.dropped = files;
            let asked = play.ask(mods, json!({ "cmd": "modsDropped" }));
            let answer = play.work(mods, asked);
            assert!(answer.list && answer.plan.is_none() && !mods.busy);
            answer.say.unwrap()
        };
        assert_eq!(say(vec![play.file("down/x.txt", "")])["key"], "notMod");
        assert_eq!(say(vec![play.file("down/x.zip", "no zip")])["key"], "zipBad");
        let twice = say(vec![play.file("down/x.dll", ""), play.file("down/2/x.dll", "")]);
        assert_eq!(twice, json!({ "key": "twice", "bad": true, "n": "x.dll" }));
        assert_eq!(say(vec![play.file("down/no.rpf", "")])["key"], "notGames");
        assert_eq!(say(vec![play.0.join("play/mods/a.dll")])["key"], "itself");
        // Mods in the game's own folder are shown and never changed.
        play.file(&format!("play/{}", files::GAME_EXE), "");
        assert_eq!(say(vec![play.file("down/x.dll", "")])["key"], "inGame");
        let refused = play.ask(mods, json!({ "cmd": "modsOn", "id": "a.dll", "on": false }));
        assert_eq!(key(&refused), "inGame");
        assert!(play.has("play/mods/a.dll"));
    }
}
