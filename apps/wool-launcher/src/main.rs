//! wooL's launcher: one window in place of the old start scripts. It finds
//! which pad is plugged in, asks for the game folder once, edits
//! `controls.ini`, lists the logs, and starts `wool.exe` with the switches
//! the scripts set (the console `auto` plays as the Series S).
//!
//! When it opens it makes the shaders' pipelines the earlier runs listed
//! (`wool prepare`), so the title creates them from their blobs: Play
//! pressed meanwhile starts the title once they are made.
//!
//! The window is a WebView2 page (`ui/`, built into the executable) in a
//! borderless window. The page asks with `window.ipc.postMessage` (JSON
//! with a `cmd`); the launcher answers by calling `wool.state(...)` and
//! `wool.toast(...)` in it, and for the Mods page `wool.mods(...)` and its
//! like (`mods`).
//!
//! Files dropped on the window come to the launcher, with their paths, and not
//! to the page ([`dropped_on`]): it is only told that some are over it.

#![windows_subsystem = "windows"]

#[cfg(feature = "release-ui")]
mod art;
mod detect;
mod files;
mod game;
mod mods;
mod play;
mod restart;
mod update;
mod win;

use std::borrow::Cow;
use std::collections::VecDeque;
use std::io::BufRead;
use std::path::PathBuf;
use std::process::Child;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use wry::http::{Request, Response, StatusCode, header::CONTENT_TYPE};
use wry::{DragDropEvent, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

use files::{Paths, Settings};
use restart::{Restart, Told};

/// The community's Discord, opened from About.
const DISCORD: &str = "https://discord.gg/cNrZR9qhUx";
const KOFI: &str = "https://ko-fi.com/lastpool";

/// How often the pads are looked at.
const PAD_EVERY: Duration = Duration::from_millis(1500);
/// How long after a run's end its reports are looked at once more.
const REPORT_AFTER: Duration = Duration::from_secs(4);

enum Ev {
    /// A message from the page.
    Ipc(String),
    /// The pad plugged in changed.
    Pad(&'static str),
    /// The shader heap was read.
    Heap(play::Heap),
    /// The cache of versions up to 0.1.4 was measured (bytes), or removed.
    OldCache { bytes: u64, removed: Option<bool> },
    /// The shader list of earlier runs was counted.
    Listed(Option<u64>),
    /// What the title's run tells: its end, and that it asks to be started again.
    Run(Told),
    /// A moment after a run ended: a report still being written then is there now.
    ReportsAgain,
    /// The zip of the logs and reports is made, or could not be.
    Zipped(Option<PathBuf>),
    /// Files are over the window, are no longer, or were dropped on it.
    Over(bool),
    Dropped(Vec<PathBuf>),
    /// Files to add as mods were looked into, or added.
    Mods(mods::Ended),
    /// A line of `wool prepare`'s.
    Prep(play::Progress),
    /// `wool prepare`'s output ended.
    PrepEnded,
    /// A newer release was found.
    UpdateFound(update::Release),
    /// Bytes of the update downloaded so far, of how many (0: not known).
    UpdateGot(u64, u64),
    /// The update was downloaded, checked and unpacked, or why not.
    UpdateFetched(Result<(), update::Fail>),
}

/// A newer release.
enum Upd {
    None,
    /// Found: offered on the page.
    Offered(update::Release),
    /// Being downloaded and checked.
    Getting { release: update::Release, done: u64, total: u64 },
    /// It failed (the page says why, and offers it again).
    Failed(update::Release),
    /// Unpacked: the installer runs as the launcher closes.
    Installing,
    /// Put off for now.
    Later,
}

/// Making the shaders ahead of the title.
enum Prep {
    /// Not started: no game folder yet, or the title runs.
    Idle,
    Running {
        child: Child,
        done: u64,
        of: u64,
        /// Its counts of the last [`ETA_OVER`], for the time left.
        seen: VecDeque<(Instant, u64)>,
        /// What it ended with, from its last line.
        end: Option<(u64, u64, u64)>,
        /// Stopped from here (the window closed).
        stopped: bool,
    },
    /// Every one made: how many, and of them compiled now.
    Done { of: u64, compiled: u64 },
    /// Stopped before the end; the title makes the rest.
    Skipped,
    /// It failed twice.
    Failed,
}

/// The time left is told from the progress of this long.
const ETA_OVER: Duration = Duration::from_secs(20);

struct App {
    paths: Paths,
    settings: Settings,
    pad: &'static str,
    /// `None` until read.
    heap: Option<play::Heap>,
    /// The bytes of the old versions' cache, and whether it is being deleted.
    old_cache: u64,
    old_cache_going: bool,
    listed: Option<Option<u64>>,
    running: bool,
    /// The last run's exit code and log name.
    last: Option<(Option<i32>, String)>,
    log: Option<PathBuf>,
    /// When the last run started, and the report of what stopped it.
    started: SystemTime,
    report: Option<files::Report>,
    zipping: bool,
    prep: Prep,
    /// Times `wool prepare` was started (once more after a failure).
    prep_tries: u8,
    /// The options it was started for that the shaders depend on.
    prep_for: game::ShaderChoices,
    /// Play was pressed while it ran: the title starts when it ends.
    play_when_ready: bool,
    /// The title asked to be started again.
    restart: Restart,
    /// The console the title was started with, which it is started again with.
    ran_as: String,
    update: Upd,
    /// The saved versions, newest first.
    saved: Vec<update::Saved>,
    /// How the last update went (`--update-result`), said once the page is up.
    update_note: Option<String>,
    mods: mods::Mods,
    /// Asked for while mods were being added, and done after that: the window is to close, the
    /// title to start.
    then_close: bool,
    then_play: bool,
}

impl App {
    fn console(&self) -> &str {
        if self.restart.again() { &self.ran_as } else { detect::console(&self.settings.console) }
    }
    /// The controls played with: the F1 menu's choice, or the controller found.
    fn input(&self) -> &'static str {
        match files::input_choice(&self.paths) {
            "auto" => self.pad,
            other => other,
        }
    }
    fn state(&self) -> Value {
        let game = files::game_dir(&self.paths);
        let heap = match self.heap {
            None => json!({ "state": "wait" }),
            Some(play::Heap::NoNvidia) => json!({ "state": "none" }),
            Some(play::Heap::Unread) => json!({ "state": "unread" }),
            Some(play::Heap::Read(None)) => json!({ "state": "unset", "mb": 512 }),
            Some(play::Heap::Read(Some(mb))) => json!({ "state": if mb >= 1024 { "set" } else { "unset" }, "mb": mb }),
        };
        let saved: Vec<Value> = self
            .saved
            .iter()
            .map(|s| json!({ "name": s.name, "version": s.version, "when": s.when, "bytes": s.bytes }))
            .collect();
        let controls: Vec<Value> =
            files::controls(&self.paths).into_iter().map(|(k, v)| json!([k, v, game::control_name(&self.settings.lang, k)])).collect();
        json!({
            "settings": { "lang": self.settings.lang, "console": self.settings.console, "input": files::input_choice(&self.paths), "keep": self.settings.keep(),
                "ultimate_edition": self.settings.ultimate_edition, "vice_city_pack": self.settings.vice_city_pack },
            "saved": saved,
            "console": {
                "auto": detect::AUTO_CONSOLE,
                "now": self.console(),
                // The PS5 Pro chosen on a card too small for it, and the card's memory in GB.
                "small": detect::too_small(self.console(), game::card_memory()),
                "cardGb": game::card_memory().map(|bytes| (bytes as f64 / (1u64 << 30) as f64).round()),
            },
            "input": { "detected": self.pad, "now": self.input() },
            "game": {
                "dir": game.as_ref().map(|d| d.to_string_lossy().into_owned()),
                "ok": game.as_deref().is_some_and(files::has_game),
            },
            "heap": heap,
            "old": { "bytes": self.old_cache, "busy": self.old_cache_going },
            // NVIDIA's driver, where it is one that draws this card's sun shadows slowly.
            "slowDriver": game::slow_driver(),
            "listed": match self.listed { None => json!("wait"), Some(n) => json!(n) },
            "running": self.running,
            "restart": self.restart.word(),
            "prep": self.prep_state(),
            "queued": self.play_when_ready,
            "last": self.last.as_ref().map(|(code, log)| json!({ "code": code, "log": log })),
            "report": self.report,
            "reports": files::reports(&self.paths, 5),
            "zipping": self.zipping,
            "logs": files::logs(&self.paths, 30),
            "controls": controls,
            "root": self.paths.root.to_string_lossy(),
            "version": update::VERSION,
            // When this version was put in place: its game program's time (the Versions page).
            "installed": std::fs::metadata(self.paths.wool_exe())
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
            "update": self.update_state(),
        })
    }
}

impl App {
    fn update_state(&self) -> Value {
        match &self.update {
            Upd::Offered(r) => json!({ "state": "offered", "version": r.version, "notes": r.notes }),
            Upd::Getting { release, done, total } => json!({ "state": "getting", "version": release.version, "notes": release.notes, "done": done, "total": total }),
            Upd::Failed(r) => json!({ "state": "failed", "version": r.version, "notes": r.notes }),
            Upd::Installing => json!({ "state": "installing" }),
            Upd::None | Upd::Later => json!({ "state": "none" }),
        }
    }

    fn prep_state(&self) -> Value {
        match &self.prep {
            Prep::Idle => json!({ "state": "idle" }),
            Prep::Running { done, of, seen, .. } => {
                let eta = match (seen.front(), seen.back()) {
                    (Some(&(t0, d0)), Some(&(t1, d1))) if d1 > d0 && t1 - t0 >= Duration::from_secs(3) => {
                        let rate = (d1 - d0) as f64 / (t1 - t0).as_secs_f64();
                        Some((of.saturating_sub(*done) as f64 / rate).ceil() as u64)
                    }
                    _ => None,
                };
                json!({ "state": "run", "done": done, "of": of, "eta": eta })
            }
            Prep::Done { of, compiled } => json!({ "state": if *of == 0 { "none" } else { "done" }, "of": of, "compiled": compiled }),
            Prep::Skipped => json!({ "state": "skipped" }),
            Prep::Failed => json!({ "state": "failed" }),
        }
    }

    fn preparing(&self) -> bool {
        matches!(self.prep, Prep::Running { .. })
    }

    /// Stops `wool prepare` if it runs; its end comes as [`Ev::PrepEnded`].
    fn stop_prep(&mut self) {
        if let Prep::Running { child, stopped, .. } = &mut self.prep {
            *stopped = true;
            let _ = child.kill();
        }
    }
}

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    // Run as the installer: swaps the files once the launcher has closed.
    if args.get(1).is_some_and(|a| a == "--install-update") {
        update::run_installer(&args[2..]);
        return;
    }
    let update_note = args
        .iter()
        .position(|a| a == "--update-result")
        .and_then(|i| args.get(i + 1))
        .map(|k| k.to_string_lossy().into_owned())
        .filter(|k| ["updDone", "updRolled", "updWait", "verDone"].contains(&k.as_str()));
    // What an earlier update left: its download, and the installer.
    let _ = std::fs::remove_dir_all(update::work_dir());
    let paths = Paths::find();
    // The release page's artwork, sealed beside the programs (none: the page from source).
    #[cfg(feature = "release-ui")]
    art::load(&paths.bin);
    let _ = std::fs::remove_file(paths.bin.join(update::INSTALLER));
    let mut settings = Settings::load(&paths);
    // A controls choice from before the F1 menu's file kept it, moved there once.
    if settings.input != "auto" {
        if files::input_choice(&paths) == "auto" {
            let _ = files::set_input_choice(&paths, &settings.input);
        }
        settings.input = "auto".into();
        settings.save(&paths);
    }
    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("wooL")
        .with_inner_size(LogicalSize::new(1280.0, 720.0))
        .with_resizable(false)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .build(&event_loop)
        .expect("the launcher window");
    win::round_corners(win::hwnd(window.hwnd()));
    win::set_icon(win::hwnd(window.hwnd()));

    let mut context = WebContext::new(Some(paths.root.join("cache").join("launcher-webview")));
    let (ipc, drops) = (proxy.clone(), proxy.clone());
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("wool".into(), |_, request| asset(&request))
        .with_url("http://wool.localhost/index.html")
        .with_initialization_script(icons_script())
        .with_ipc_handler(move |request: Request<String>| {
            let _ = ipc.send_event(Ev::Ipc(request.into_body()));
        })
        .with_drag_drop_handler(move |event| dropped_on(event, &drops))
        .with_navigation_handler(|url| url.starts_with("http://wool.localhost/"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_background_color((11, 6, 20, 255))
        .with_hotkeys_zoom(false)
        .with_default_context_menus(false)
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .expect("the launcher page (WebView2)");

    let mut app = App {
        pad: detect::pad(),
        paths,
        settings,
        heap: None,
        old_cache: 0,
        old_cache_going: false,
        listed: None,
        running: false,
        last: None,
        log: None,
        started: SystemTime::now(),
        report: None,
        zipping: false,
        prep: Prep::Idle,
        prep_tries: 0,
        prep_for: Default::default(),
        play_when_ready: false,
        restart: Restart::No,
        ran_as: String::new(),
        update: Upd::None,
        saved: Vec::new(),
        update_note,
        mods: Default::default(),
        then_close: false,
        then_play: false,
    };
    update::prune(&app.paths.root, app.settings.keep());
    app.saved = update::saved(&app.paths.root);
    check_update(proxy.clone());
    start_prep(&mut app, &proxy);
    read_heap(&app.paths, proxy.clone());
    count_listed(&app.paths, proxy.clone());
    measure_old_cache(&app.paths, proxy.clone());
    watch_pads(app.pad, proxy.clone());

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => leave(&mut app, &window, flow),
            // A half-made set is not left running behind a closed window.
            Event::LoopDestroyed => app.stop_prep(),
            Event::UserEvent(ev) => {
                let refresh = match ev {
                    Ev::Ipc(text) => on_message(&text, &mut app, &window, &webview, &proxy, flow),
                    Ev::Pad(pad) => {
                        app.pad = pad;
                        true
                    }
                    Ev::Heap(heap) => {
                        app.heap = Some(heap);
                        true
                    }
                    Ev::OldCache { bytes, removed } => {
                        app.old_cache = bytes;
                        app.old_cache_going = false;
                        if let Some(all) = removed {
                            toast(&webview, if all { "oldGone" } else { "oldFail" });
                        }
                        true
                    }
                    Ev::Listed(count) => {
                        app.listed = Some(count);
                        true
                    }
                    Ev::Prep(line) => {
                        if let Prep::Running { done, of, seen, end, .. } = &mut app.prep {
                            match line {
                                play::Progress::At { done: d, of: o } => {
                                    (*done, *of) = (d, o);
                                    let now = Instant::now();
                                    seen.push_back((now, d));
                                    while seen.front().is_some_and(|&(t, _)| now - t > ETA_OVER) {
                                        seen.pop_front();
                                    }
                                }
                                play::Progress::End { of, compiled, failed } => *end = Some((of, compiled, failed)),
                            }
                        }
                        true
                    }
                    Ev::PrepEnded => {
                        prep_ended(&mut app, &proxy);
                        if app.play_when_ready && !app.preparing() {
                            app.play_when_ready = false;
                            play(&mut app, &window, &webview, &proxy);
                        }
                        true
                    }
                    Ev::UpdateFound(release) => {
                        app.update = Upd::Offered(release);
                        true
                    }
                    Ev::UpdateGot(done, total) => {
                        if let Upd::Getting { done: d, total: t, .. } = &mut app.update {
                            (*d, *t) = (done, total);
                        }
                        true
                    }
                    Ev::UpdateFetched(result) => {
                        let release = match std::mem::replace(&mut app.update, Upd::None) {
                            Upd::Getting { release, .. } => release,
                            other => {
                                app.update = other;
                                return;
                            }
                        };
                        match result {
                            Ok(()) if app.running || update::running("wool.exe") => {
                                app.update = Upd::Offered(release);
                                toast(&webview, "updBusy");
                            }
                            Ok(()) => match update::start_installer(&update::work_dir().join("staging"), &app.paths.root, &app.paths.bin, update::Mode::Update) {
                                Ok(()) => {
                                    app.update = Upd::Installing;
                                    send_state(&webview, &app);
                                    leave(&mut app, &window, flow);
                                }
                                Err(_) => {
                                    app.update = Upd::Failed(release);
                                    toast(&webview, "updFail");
                                }
                            },
                            Err(fail) => {
                                app.update = Upd::Failed(release);
                                toast(&webview, fail.key());
                            }
                        }
                        true
                    }
                    Ev::ReportsAgain => {
                        if !app.running && app.last.is_some() && app.report.is_none() {
                            app.report = files::report_since(&app.paths, app.started);
                        }
                        true
                    }
                    Ev::Over(over) => {
                        run(&webview, "modsOver", &json!(over));
                        false
                    }
                    Ev::Dropped(files) => {
                        app.mods.dropped = files;
                        run(&webview, "modsDrop", &Value::Null);
                        false
                    }
                    Ev::Mods(ended) => {
                        let answer = app.mods.ended(ended);
                        answer_mods(answer, &mut app, &window, &webview, &proxy);
                        if app.then_close {
                            *flow = ControlFlow::Exit;
                        } else if std::mem::take(&mut app.then_play) {
                            play(&mut app, &window, &webview, &proxy);
                        }
                        true
                    }
                    Ev::Zipped(zip) => {
                        app.zipping = false;
                        match zip {
                            Some(zip) => win::reveal(&zip),
                            None => toast(&webview, "zipFail"),
                        }
                        true
                    }
                    Ev::Run(Told::Shown(game)) => {
                        app.restart.shown();
                        if let Some(game) = game {
                            restart::to_front(game);
                            window.set_minimized(true);
                        }
                        true
                    }
                    // Over what is left of the title, until the new one shows its window.
                    Ev::Run(Told::Asked) => {
                        app.restart.asked();
                        window.set_minimized(false);
                        window.set_focus();
                        true
                    }
                    Ev::Run(Told::Late) => {
                        app.restart.late();
                        true
                    }
                    Ev::Run(Told::Exited(code)) => {
                        app.running = false;
                        send_mods(&webview, &app);
                        let again = app.restart.ended();
                        let log = app.log.take().and_then(|l| l.file_name().map(|n| n.to_string_lossy().into_owned()));
                        app.last = Some((code, log.unwrap_or_default()));
                        app.report = files::report_since(&app.paths, app.started);
                        let later = proxy.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(REPORT_AFTER);
                            let _ = later.send_event(Ev::ReportsAgain);
                        });
                        window.set_minimized(false);
                        window.set_focus();
                        // The run may have set the heap or written a longer list.
                        read_heap(&app.paths, proxy.clone());
                        count_listed(&app.paths, proxy.clone());
                        prepare_again(&mut app, &proxy);
                        if again {
                            if app.preparing() {
                                app.play_when_ready = true;
                            } else {
                                play(&mut app, &window, &webview, &proxy);
                            }
                        }
                        true
                    }
                };
                if refresh {
                    send_state(&webview, &app);
                }
            }
            _ => {}
        }
    });
}

fn send_state(webview: &WebView, app: &App) {
    let _ = webview.evaluate_script(&format!("window.wool&&wool.state({})", app.state()));
}

fn toast(webview: &WebView, key: &str) {
    run(webview, "toast", &json!(key));
}

/// Calls `wool.<name>(<value>)` in the page, if its page has that.
fn run(webview: &WebView, name: &str, value: &Value) {
    let _ = webview.evaluate_script(&format!("window.wool&&wool.{name}&&wool.{name}({value})"));
}

/// What wry tells of files over the window. With this set, WebView2's own handling of drops is
/// off (wry puts its drop target in the place of WebView2's): the page gets no HTML drag events
/// at all. Its rows are dragged by the pointer's events, which this leaves alone.
fn dropped_on(event: DragDropEvent, proxy: &EventLoopProxy<Ev>) -> bool {
    let told = match event {
        DragDropEvent::Enter { .. } => Ev::Over(true),
        DragDropEvent::Leave => Ev::Over(false),
        DragDropEvent::Drop { paths, .. } => Ev::Dropped(paths),
        _ => return true,
    };
    let _ = proxy.send_event(told);
    true
}

/// Closes the launcher; while mods are being added, once they are.
fn leave(app: &mut App, window: &Window, flow: &mut ControlFlow) {
    if app.mods.busy {
        app.then_close = true;
        window.set_visible(false);
    } else {
        *flow = ControlFlow::Exit;
    }
}

/// Hands the page the mods as they are now.
fn send_mods(webview: &WebView, app: &App) {
    run(webview, "mods", &app.mods.list(&app.paths, app.running));
}

/// Does and tells the page what a request of its Mods page comes to.
fn answer_mods(mut answer: mods::Answer, app: &mut App, window: &Window, webview: &WebView, proxy: &EventLoopProxy<Ev>) {
    if answer.pick {
        let files = win::pick_files(win::hwnd(window.hwnd()), "wooL", "ZIP, DLL, ASI, RPF", "*.zip;*.dll;*.asi;*.rpf;*.ini");
        answer = app.mods.look(files, &app.paths);
    }
    if let Some(path) = answer.open {
        win::open(&path);
    }
    if let Some(work) = answer.work {
        let (dir, proxy) = (mods::dir(&app.paths), proxy.clone());
        std::thread::spawn(move || {
            let _ = proxy.send_event(Ev::Mods(work.run_to_an_end(&dir)));
        });
    }
    if answer.list {
        send_mods(webview, app);
    }
    if let Some(plan) = answer.plan {
        run(webview, "modsPlan", &plan);
    }
    if let Some(say) = answer.say {
        run(webview, "modsSay", &say);
    }
}

/// Hands the page the Game Settings page's options (`wool.game(...)`).
fn send_game(app: &App, webview: &WebView) {
    let table = game::table(&app.paths, &app.settings.lang);
    let _ = webview.evaluate_script(&format!("window.wool&&wool.game&&wool.game({table})"));
}

/// Acts on a message from the page; true when the page's state changed.
fn on_message(
    text: &str,
    app: &mut App,
    window: &Window,
    webview: &WebView,
    proxy: &EventLoopProxy<Ev>,
    flow: &mut ControlFlow,
) -> bool {
    let Ok(msg) = serde_json::from_str::<Value>(text) else { return false };
    let arg = |key: &str| msg.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    match arg("cmd").as_str() {
        "ready" => {
            if let Some(note) = app.update_note.take() {
                toast(webview, &note);
            }
            true
        }
        "discord" => {
            win::open_url(DISCORD);
            false
        }
        "kofi" => {
            win::open_url(KOFI);
            false
        }
        // The Game Settings page's options as the files hold them now.
        "game" => {
            send_game(app, webview);
            false
        }
        // One of them changed: written where the F1 menu keeps it, never
        // while the game runs (it writes these files too).
        "gameSet" => {
            let index = msg.get("index").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
            if app.running || update::running("wool.exe") {
                toast(webview, "gameBusy");
            } else if game::refused(&app.paths, &arg("key"), index) {
                // (The row says why.)
            } else if game::set(&app.paths, &arg("key"), index).is_err() {
                toast(webview, "saveFailed");
            }
            send_game(app, webview);
            prepare_again(app, proxy)
        }
        // A link in the update's notes: https only (`win::open_url`).
        "openUrl" => {
            win::open_url(&arg("url"));
            false
        }
        "update" => {
            let release = match &app.update {
                Upd::Offered(r) | Upd::Failed(r) => r.clone(),
                _ => return false,
            };
            if app.running || update::running("wool.exe") {
                toast(webview, "updBusy");
                return false;
            }
            app.update = Upd::Getting { release: release.clone(), done: 0, total: 0 };
            fetch_update(release, proxy.clone());
            true
        }
        "restore" => {
            let Some(from) = update::saved_dir(&app.paths.root, &arg("name")) else {
                app.saved = update::saved(&app.paths.root);
                return true;
            };
            if app.running || update::running("wool.exe") {
                toast(webview, "updBusy");
                return false;
            }
            if update::start_installer(&from, &app.paths.root, &app.paths.bin, update::Mode::Restore).is_err() {
                toast(webview, "updRolled");
                return false;
            }
            app.update = Upd::Installing;
            leave(app, window, flow);
            true
        }
        "deleteVersion" => {
            if update::delete_saved(&app.paths.root, &arg("name")).is_err() {
                toast(webview, "delFailed");
            }
            app.saved = update::saved(&app.paths.root);
            true
        }
        // The page asked twice before this.
        "deleteOldCache" => {
            if app.old_cache_going || app.old_cache == 0 {
                return false;
            }
            if app.running || (!app.preparing() && update::running("wool.exe")) {
                toast(webview, "oldFail");
                return false;
            }
            app.old_cache_going = true;
            let (paths, proxy) = (app.paths.clone(), proxy.clone());
            std::thread::spawn(move || {
                let removed = files::remove_old_cache(&paths).is_ok();
                let _ = proxy.send_event(Ev::OldCache { bytes: files::old_cache(&paths), removed: Some(removed) });
            });
            true
        }
        "updateLater" => {
            if matches!(app.update, Upd::Offered(_) | Upd::Failed(_)) {
                app.update = Upd::Later;
            }
            true
        }
        "drag" => {
            let _ = window.drag_window();
            false
        }
        "min" => {
            window.set_minimized(true);
            false
        }
        "close" => {
            leave(app, window, flow);
            false
        }
        "pick" => {
            let picked = pick_game(app, window, webview);
            if picked && matches!(app.prep, Prep::Idle) {
                start_prep(app, proxy);
            }
            picked
        }
        "set" => {
            let (key, value) = (arg("key"), arg("value"));
            if key == "input" {
                if files::INPUTS.contains(&value.as_str()) && files::set_input_choice(&app.paths, &value).is_err() {
                    toast(webview, "saveFailed");
                }
            } else if app.settings.set(&key, &value) {
                app.settings.save(&app.paths);
                if key == "keep" {
                    update::prune(&app.paths.root, app.settings.keep());
                    app.saved = update::saved(&app.paths.root);
                }
                if key == "console" {
                    prepare_again(app, proxy);
                }
            }
            true
        }
        "control" => {
            let (key, value) = (arg("key"), arg("value"));
            let clean = |s: &str| !s.is_empty() && !s.contains(['\r', '\n', '=', ';']);
            if clean(&key) && clean(&value) && files::set_control(&app.paths, &key, &value).is_err() {
                toast(webview, "saveFailed");
            }
            true
        }
        "play" => {
            if app.preparing() && files::game_dir(&app.paths).is_some_and(|d| files::has_game(&d)) {
                app.play_when_ready = true;
            } else {
                play(app, window, webview, proxy);
            }
            true
        }
        "openLog" => {
            let name = arg("name");
            if !name.is_empty() && !name.contains(['\\', '/', ':']) {
                win::open(&app.paths.logs().join(name));
            }
            false
        }
        "openReport" => {
            let name = arg("name");
            if files::report_kind(&name).is_some() {
                win::open(&app.paths.reports().join(name));
            }
            false
        }
        "zip" => {
            if app.zipping {
                return false;
            }
            app.zipping = true;
            let (paths, proxy) = (app.paths.clone(), proxy.clone());
            std::thread::spawn(move || {
                let _ = proxy.send_event(Ev::Zipped(play::zip_logs(&paths)));
            });
            true
        }
        "openLogs" => {
            let _ = std::fs::create_dir_all(app.paths.logs());
            win::open(&app.paths.logs());
            false
        }
        "openRoot" => {
            win::open(&app.paths.root);
            false
        }
        cmd => {
            if let Some(answer) = app.mods.act(cmd, &msg, &app.paths) {
                answer_mods(answer, app, window, webview, proxy);
            }
            false
        }
    }
}

/// Asks for the game folder; keeps it only when the title is in it.
fn pick_game(app: &App, window: &Window, webview: &WebView) -> bool {
    let Some(dir) = win::pick_folder(win::hwnd(window.hwnd()), "Game folder") else { return false };
    if !files::has_game(&dir) {
        toast(webview, "noGame");
        return false;
    }
    if files::save_game_dir(&app.paths, &dir).is_err() {
        toast(webview, "saveFailed");
        return false;
    }
    true
}

/// Starts the title: for the player, or again as it asked. Then the window stays until the
/// title's is there, so that there is always something to see.
fn play(app: &mut App, window: &Window, webview: &WebView, proxy: &EventLoopProxy<Ev>) {
    if app.running {
        return;
    }
    // Not with half of the mods in their place: once they are all there.
    if app.mods.busy {
        app.then_play = true;
        return;
    }
    let again = app.restart.again();
    let started = start_title(app, window, webview, proxy);
    app.restart.started(started);
    if started && !again {
        window.set_minimized(true);
    }
}

fn start_title(app: &mut App, window: &Window, webview: &WebView, proxy: &EventLoopProxy<Ev>) -> bool {
    app.stop_prep();
    let again = app.restart.again();
    let mut game = files::game_dir(&app.paths).filter(|d| files::has_game(d));
    if game.is_none() && !again && pick_game(app, window, webview) {
        game = files::game_dir(&app.paths);
    }
    let Some(game) = game else { return false };
    if !app.paths.wool_exe().is_file() {
        toast(webview, "noWool");
        return false;
    }
    let (console, input) = (app.console().to_owned(), app.input().to_owned());
    let ask = restart::Ask::new();
    app.started = SystemTime::now();
    match play::start(&app.paths, &game, &console, &input, app.settings.owned().as_deref(), ask.as_ref().map(|a| a.name.as_str())) {
        Ok((child, log)) => {
            app.running = true;
            app.log = Some(log);
            app.last = None;
            app.report = None;
            app.ran_as = console;
            app.mods.game_started(&app.paths);
            send_mods(webview, app);
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                restart::follow(child, ask, again, |told| {
                    let _ = proxy.send_event(Ev::Run(told));
                });
            });
            true
        }
        Err(_) => {
            toast(webview, "startFailed");
            false
        }
    }
}

/// Starts `wool prepare` when there is a game folder and nothing runs; a
/// thread hands its lines to the window.
fn start_prep(app: &mut App, proxy: &EventLoopProxy<Ev>) {
    if app.running || app.preparing() || !app.paths.wool_exe().is_file() {
        return;
    }
    let Some(game) = files::game_dir(&app.paths).filter(|d| files::has_game(d)) else { return };
    app.prep_tries += 1;
    app.prep_for = game::shader_choices(&app.paths, app.console());
    let Ok(mut child) = play::prepare(&app.paths, &game, app.console()) else {
        app.prep = Prep::Failed;
        return;
    };
    let out = child.stdout.take();
    app.prep = Prep::Running { child, done: 0, of: 0, seen: VecDeque::new(), end: None, stopped: false };
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        if let Some(out) = out {
            for line in std::io::BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if let Some(p) = play::Progress::read(&line) {
                    let _ = proxy.send_event(Ev::Prep(p));
                }
            }
        }
        let _ = proxy.send_event(Ev::PrepEnded);
    });
}

/// An option the shaders depend on (Max Ray Tracing, a screen effect) was changed since they
/// were made, here or in the game's menu: made once more, a few seconds when only its own
/// programs are missing. True if it was started.
fn prepare_again(app: &mut App, proxy: &EventLoopProxy<Ev>) -> bool {
    if app.running || app.preparing() || matches!(app.prep, Prep::Idle) || game::shader_choices(&app.paths, app.console()) == app.prep_for {
        return false;
    }
    app.prep_tries = 0;
    start_prep(app, proxy);
    true
}

/// `wool prepare`'s output ended: it is done, was stopped, or failed (and
/// is started once more: what it made is on disk, so it goes on from there).
fn prep_ended(app: &mut App, proxy: &EventLoopProxy<Ev>) {
    let Prep::Running { mut child, end, stopped, .. } = std::mem::replace(&mut app.prep, Prep::Idle) else { return };
    let ok = child.wait().is_ok_and(|s| s.success());
    app.prep = match (stopped, ok, end) {
        (true, ..) => Prep::Skipped,
        (false, true, Some((of, compiled, _))) => Prep::Done { of, compiled },
        _ if app.prep_tries < 2 => {
            start_prep(app, proxy);
            return;
        }
        _ => Prep::Failed,
    };
}

/// Asks once for a newer release; nothing is said when that fails.
fn check_update(proxy: EventLoopProxy<Ev>) {
    std::thread::spawn(move || {
        if let Some(release) = update::check() {
            let _ = proxy.send_event(Ev::UpdateFound(release));
        }
    });
}

/// Downloads, checks and unpacks `release` into the update's folder.
fn fetch_update(release: update::Release, proxy: EventLoopProxy<Ev>) {
    std::thread::spawn(move || {
        let staging = update::work_dir().join("staging");
        let mut told = Instant::now();
        let mut progress = |done: u64, total: u64| {
            if told.elapsed() >= Duration::from_millis(150) || (total > 0 && done >= total) {
                told = Instant::now();
                let _ = proxy.send_event(Ev::UpdateGot(done, total));
            }
        };
        let result = update::fetch(&release, &staging, &mut progress);
        let _ = proxy.send_event(Ev::UpdateFetched(result));
    });
}

fn read_heap(paths: &Paths, proxy: EventLoopProxy<Ev>) {
    let paths = paths.clone();
    std::thread::spawn(move || {
        let _ = proxy.send_event(Ev::Heap(play::heap(&paths)));
    });
}

fn measure_old_cache(paths: &Paths, proxy: EventLoopProxy<Ev>) {
    let paths = paths.clone();
    std::thread::spawn(move || {
        let _ = proxy.send_event(Ev::OldCache { bytes: files::old_cache(&paths), removed: None });
    });
}

fn count_listed(paths: &Paths, proxy: EventLoopProxy<Ev>) {
    let paths = paths.clone();
    std::thread::spawn(move || {
        let _ = proxy.send_event(Ev::Listed(files::listed_pipelines(&paths)));
    });
}

fn watch_pads(mut last: &'static str, proxy: EventLoopProxy<Ev>) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(PAD_EVERY);
            let now = detect::pad();
            if now != last {
                last = now;
                if proxy.send_event(Ev::Pad(now)).is_err() {
                    break;
                }
            }
        }
    });
}

/// The page's files, built in.
fn asset(request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let found = page_file(request.uri().path());
    match found {
        Some((body, kind)) => Response::builder().header(CONTENT_TYPE, kind).body(Cow::Borrowed(body)),
        None => Response::builder().status(StatusCode::NOT_FOUND).body(Cow::Borrowed(&[][..])),
    }
    .expect("a response")
}

/// A file of the page a build from source shows.
fn source_page_file(path: &str) -> Option<(&'static [u8], &'static str)> {
    match path {
        "/" | "/index.html" => Some((include_bytes!("../ui/index.html"), "text/html; charset=utf-8")),
        "/background.png" => Some((include_bytes!("../ui/background.png"), "image/png")),
        "/WOOL.png" => Some((include_bytes!("../ui/WOOL.png"), "image/png")),
        "/Man.webp" => Some((include_bytes!("../ui/Man.webp"), "image/webp")),
        _ => None,
    }
}

#[cfg(not(feature = "release-ui"))]
fn page_file(path: &str) -> Option<(&'static [u8], &'static str)> {
    source_page_file(path)
}

/// A file of the page: with the `release-ui` feature and the release
/// package's artwork beside the launcher (`art`), the release page, its
/// fonts and its images; else the page a build from source shows.
#[cfg(feature = "release-ui")]
fn page_file(path: &str) -> Option<(&'static [u8], &'static str)> {
    macro_rules! font {
        ($name:literal) => {
            include_bytes!(concat!("../ui/release/fonts/ibm-plex-sans-arabic/IBMPlexSansArabic-", $name, ".ttf"))
        };
    }
    if !art::here() {
        return source_page_file(path);
    }
    if let Some(image) = art::image(path) {
        return Some(image);
    }
    match path {
        "/" | "/index.html" => Some((include_bytes!("../ui/release/index.html"), "text/html; charset=utf-8")),
        "/fonts/inter/InterVariable.woff2" => Some((include_bytes!("../ui/release/fonts/inter/InterVariable.woff2"), "font/woff2")),
        "/fonts/ibm-plex-sans-arabic/IBMPlexSansArabic-Regular.ttf" => Some((font!("Regular"), "font/ttf")),
        "/fonts/ibm-plex-sans-arabic/IBMPlexSansArabic-Medium.ttf" => Some((font!("Medium"), "font/ttf")),
        "/fonts/ibm-plex-sans-arabic/IBMPlexSansArabic-SemiBold.ttf" => Some((font!("SemiBold"), "font/ttf")),
        "/fonts/ibm-plex-sans-arabic/IBMPlexSansArabic-Bold.ttf" => Some((font!("Bold"), "font/ttf")),
        _ => None,
    }
}

/// The icons (Tabler, MIT) as `window.WOOL_ICONS`, name to SVG.
fn icons_script() -> String {
    macro_rules! icons {
        ($($name:literal),* $(,)?) => {
            [$(($name, include_str!(concat!("../ui/icons/", $name, ".svg")))),*]
        };
    }
    let all = icons![
        "adjustments", "alert-triangle", "check", "chevron-down", "device-desktop", "device-gamepad-2", "download",
        "external-link", "file-text", "folder", "home", "info-circle", "keyboard", "minus", "player-play",
        "refresh", "world", "x",
    ];
    let map: serde_json::Map<String, Value> = all.iter().map(|(n, svg)| (n.to_string(), json!(svg))).collect();
    format!("window.WOOL_ICONS={};", Value::Object(map))
}
