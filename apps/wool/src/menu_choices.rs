//! The start options chosen in the settings menu, given to this run.

use std::path::Path;

/// The menu's own values given to this run: the option's key, its variable, and
/// what the variable is for each value that is not the default. None of these
/// names another pipeline (`wool-gpu` `pipeline/manifest.rs`, `RUNTIME_ONLY`).
const GIVEN: &[(&str, &str, &[(&str, &str)])] = &[
    ("controls", "WOOL_CONTROLS", &[("mnk", "mnk"), ("pad", "pad")]),
    ("prompts", "WOOL_PROMPTS", &[("xbox", "xbox"), ("playstation", "playstation"), ("keys", "keys")]),
    ("ds_triggers", "WOOL_DS_TRIGGERS", &[("0", "0"), ("1", "1")]),
    ("ds_speaker", "WOOL_DS_SPEAKER", &[("0", "0")]),
    ("perf_overlay", "WOOL_PERF_OVERLAY", &[("fps", "fps"), ("mini", "mini"), ("1", "medium"), ("medium", "medium")]),
    ("advisor", "WOOL_NO_ADVISOR", &[("0", "1")]),
    ("stretch", "WOOL_STRETCH", &[("1", "1")]),
    ("panel_corner", "WOOL_PANEL_CORNER", &[("top-right", "top-right"), ("bottom-left", "bottom-left"), ("bottom-right", "bottom-right")]),
    ("panel_opacity", "WOOL_PANEL_OPACITY", &[("0", "0"), ("25", "25"), ("75", "75"), ("100", "100")]),
    ("panel_small_detail", "WOOL_PANEL_SMALL_DETAIL", &[("0", "0")]),
    ("panel_scale", "WOOL_PANEL_SCALE", &[("50", "50"), ("60", "60"), ("70", "70"), ("80", "80"), ("90", "90"), ("110", "110"), ("120", "120"), ("130", "130"), ("140", "140"), ("150", "150")]),
    ("panel_color", "WOOL_PANEL_COLOR", &[("plum", "plum"), ("graphite", "graphite"), ("navy", "navy"), ("petrol", "petrol"), ("forest", "forest"), ("wine", "wine"), ("violet", "violet"), ("brown", "brown"), ("midnight", "midnight")]),
    ("game_language", "WOOL_GAME_LANGUAGE", &[("en-US", "en-US"), ("de-DE", "de-DE"), ("es-ES", "es-ES"), ("es-MX", "es-MX"), ("fr-FR", "fr-FR"), ("it-IT", "it-IT"), ("pl-PL", "pl-PL"), ("pt-BR", "pt-BR"), ("ru-RU", "ru-RU"), ("ko-KR", "ko-KR"), ("zh-SG", "zh-SG"), ("zh-TW", "zh-TW")]),
    ("skip_intro", "WOOL_SKIP_INTRO", &[("1", "1")]),
    ("no_tearing", "WOOL_NO_TEARING", &[("1", "1")]),
    ("cache_size", "WOOL_DSTORAGE_CACHE_GB", &[("10", "10"), ("25", "25"), ("50", "50"), ("100", "100")]),
];

fn given(values: &'static [(&str, &str)], value: &str) -> Option<&'static str> {
    values.iter().find(|(v, _)| *v == value).map(|&(_, to)| to)
}

/// The start options chosen in the settings menu (its own file beside the
/// title's settings file, `wool_hle::settings`): each variable the
/// environment does not set is set from it, each budget the command line
/// does not give is taken from it. Also reads NVIDIA's shader heap for the
/// menu. Run before anything reads them (the advisor, the mods, the title).
pub fn menu_choices(exe: &Path, stream: Option<u64>, card: Option<u64>) -> (Option<u64>, Option<u64>) {
    wool_hle::settings::shader_heap_is(crate::nvprofile::query_heap_mb("wool.exe"));
    let Ok(cfg) = wool_core::Config::load() else { return (stream, card) };
    let settings = crate::translate::settings_path(&cfg, &[exe.parent().unwrap_or(Path::new(".")).to_owned()]);
    let value = |key: &str| wool_hle::settings::menu_value(&settings, key);
    for &(key, var, values) in GIVEN {
        if std::env::var_os(var).is_some() {
            continue;
        }
        if let Some(to) = value(key).as_deref().and_then(|v| given(values, v)) {
            // SAFETY: at the start, before any thread of ours reads the environment.
            unsafe { std::env::set_var(var, to) };
            wool_hle::settings::set_by_menu(var);
            println!("settings       menu: {var}={to}");
        }
    }
    // The window opens borderless unless the menu's file keeps it windowed
    // (the menu's row and Alt+Enter write it); without a word of it there,
    // as another version's settings file says.
    if std::env::var_os("WOOL_DISPLAY_MODE").is_none() {
        let kept = value("display_mode");
        let kept = kept.as_deref().or_else(|| wool_hle::settings::layer::display_mode(&settings));
        let to = if kept == Some("windowed") { "windowed" } else { "borderless" };
        // SAFETY: at the start, before any thread of ours reads the environment.
        unsafe { std::env::set_var("WOOL_DISPLAY_MODE", to) };
        wool_hle::settings::set_by_menu("WOOL_DISPLAY_MODE");
        println!("settings       menu: WOOL_DISPLAY_MODE={to}");
    }
    let budget = |key: &str| value(key).and_then(|v| crate::parse_budget_mb(&v).ok());
    (stream.or_else(|| budget("stream_budget")), card.or_else(|| budget("card_budget")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every start option of the menu's own file is given to the run, or taken
    /// from it elsewhere; its default gives nothing.
    #[test]
    fn every_start_option_of_the_menu_reaches_the_run() {
        // By `menu_choices` itself, by the console's choice, or at once and not kept.
        let elsewhere = ["display_mode", "stream_budget", "card_budget", "panel_shown", "graphics_preset"];
        for (key, var, values) in wool_hle::settings::start_options() {
            if elsewhere.contains(&key) {
                continue;
            }
            let row = GIVEN.iter().find(|g| g.0 == key).unwrap_or_else(|| panic!("{key} is not given"));
            assert_eq!(Some(row.1), var, "{key}");
            for (i, value) in values.iter().enumerate() {
                let default = value == &wool_hle::settings::start_default(key);
                assert_eq!(given(row.2, value).is_none(), default || *value == "auto", "{key} = {value} ({i})");
            }
        }
        assert!(GIVEN.iter().all(|g| wool_hle::settings::start_options().any(|(key, ..)| key == g.0)));
        assert_eq!(given(GIVEN[0].2, "nonsense"), None);
    }

    /// The source files a build compiles of `apps` and `crates`: from each
    /// crate's root through its `mod x;`, without comments and test modules.
    fn compiled() -> std::collections::BTreeMap<std::path::PathBuf, String> {
        use std::path::PathBuf;
        fn walk(file: PathBuf, seen: &mut std::collections::BTreeMap<PathBuf, String>) {
            if seen.contains_key(&file) {
                return;
            }
            let Ok(text) = std::fs::read_to_string(&file) else { return };
            let lines: Vec<&str> = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            let (mut code, mut testing) = (Vec::new(), false);
            for (i, line) in lines.iter().enumerate() {
                testing |= line.trim() == "#[cfg(test)]" && lines.get(i + 1).is_some_and(|l| l.starts_with("mod ") && l.ends_with('{'));
                if !testing {
                    code.push(*line);
                }
                testing &= *line != "}";
            }
            seen.insert(file.clone(), code.join("\n"));
            let dir = file.parent().unwrap();
            let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
            let below = if matches!(stem.as_str(), "lib" | "main" | "mod") { dir.to_owned() } else { dir.join(stem) };
            for (i, line) in code.iter().enumerate() {
                let line = line.trim();
                let Some(name) = line.strip_suffix(';').and_then(|l| l.split_once("mod ")).filter(|(before, _)| before.is_empty() || before.starts_with("pub")) else {
                    continue;
                };
                let at = i.checked_sub(1).and_then(|p| code[p].trim().strip_prefix("#[path = \"")).and_then(|p| p.strip_suffix("\"]"));
                match at {
                    Some(path) => walk(dir.join(path), seen),
                    None => {
                        walk(below.join(format!("{}.rs", name.1)), seen);
                        walk(below.join(name.1).join("mod.rs"), seen);
                    }
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut seen = Default::default();
        for part in ["apps", "crates"] {
            for dir in std::fs::read_dir(root.join(part)).unwrap().flatten() {
                for name in ["lib.rs", "main.rs"] {
                    walk(dir.path().join("src").join(name), &mut seen);
                }
            }
        }
        seen
    }

    /// The logos are skipped by what every DLL's and the title's own imports are
    /// bound through: each place that binds them goes through it.
    #[test]
    fn the_logos_can_be_skipped_wherever_imports_are_bound() {
        let sources = compiled();
        let run = sources.iter().find(|(f, _)| f.ends_with("wool/src/run.rs")).expect("run.rs is compiled").1;
        let bound: Vec<(usize, &str)> = run
            .match_indices(".bind_imports(&")
            .map(|(at, m)| (at, run[at + m.len()..].split([',', ')']).next().unwrap()))
            .collect();
        assert!(bound.len() >= 3, "{bound:?}");
        for (at, name) in bound {
            let made = run[..at].rfind(&format!("let {name} = ")).unwrap_or_else(|| panic!("{name} is made in run.rs"));
            let made = run[made..].lines().next().unwrap();
            assert!(made.contains("bink::SkipMovies {"), "imports bound past the skipper: {made}");
        }
    }

    /// A variable the menu sets, or says it is fixed by, is read somewhere in
    /// what is compiled: else its row does nothing.
    #[test]
    fn every_variable_of_the_menu_has_a_reader() {
        let sources = compiled();
        assert!(sources.len() > 200, "{} files found", sources.len());
        let of = |end: &str| sources.iter().find(|(f, _)| f.ends_with(end)).unwrap_or_else(|| panic!("{end} is compiled")).1.as_str();
        let quoted = |text: &str| -> Vec<String> {
            text.split('"').skip(1).step_by(2).filter(|w| w.starts_with("WOOL_")).map(str::to_owned).collect()
        };
        // Where they are only listed or set.
        let lists = ["wool/src/menu_choices.rs", "settings/extra.rs", "pipeline/manifest.rs", "wool-launcher/src/game.rs"];
        // The panels' values are read by their keys (`overlay/panels.rs`).
        let panels = of("overlay/panels.rs");
        assert!(panels.contains("format!(\"WOOL_{}\", key.to_ascii_uppercase())"));
        let by_key = |var: &str| var.strip_prefix("WOOL_").is_some_and(|k| panels.contains(&format!("\"{}\"", k.to_ascii_lowercase())));
        let readers: Vec<&str> = sources.iter().filter(|(f, _)| !lists.iter().any(|l| f.ends_with(l))).map(|(_, t)| t.as_str()).collect();
        let read = |var: &str| by_key(var) || readers.iter().any(|t| t.contains(&format!("\"{var}\"")));
        let table = |file: &str| {
            let text = of(file);
            let at = text.find("const STARTS").unwrap_or_else(|| panic!("{file}: its table"));
            quoted(&text[at..at + text[at..].find("\n];").unwrap()])
        };
        let mut set: Vec<String> = GIVEN.iter().map(|g| g.1.to_owned()).chain(["WOOL_DISPLAY_MODE".to_owned()]).collect();
        set.extend(table("settings/extra.rs"));
        set.extend(table("wool-launcher/src/game.rs"));
        set.sort_unstable();
        set.dedup();
        assert!(set.len() >= GIVEN.len(), "{set:?}");
        let dead: Vec<&String> = set.iter().filter(|v| !read(v)).collect();
        assert!(dead.is_empty(), "set by the menu and read by nobody: {dead:?}");
        // The search itself: a name nobody has is found nowhere.
        assert!(!read("WOOL_NOBODY_READS_THIS"));
    }
}
