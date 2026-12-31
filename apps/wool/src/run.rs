use std::path::Path;

use anyhow::{Context, Result};

use wool_hle::console::Console as Model;

use crate::{Console, Unimplemented};

#[path = "gi_ultra.rs"]
mod gi_ultra;

// Match title_opt's defaults and explicit switches. Verification alone does not
// enable the cache, and turning off all four bit-exact defaults skips install.
fn title_opt_requested(mut get: impl FnMut(&str) -> Option<String>) -> bool {
    let mut flag = |key: &str| match get(key)?.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    };
    let cas_on = flag("WOOL_CAS_TO_LOCK_ADD")
        .or_else(|| flag("WOOL_RAGE_REFCOUNT_PATCH"))
        .unwrap_or(true);
    let default_on = [
        "WOOL_PSO_CACHE",
        "WOOL_DIV4_PATCH",
        "WOOL_FAST_SCAN_4DA9EC0",
    ]
    .iter()
    .any(|key| flag(key).unwrap_or(true));
    let opt_in = [
        "WOOL_FAST_TANF",
        "WOOL_RT_COLLECTOR_PREFETCH",
        "WOOL_FAST_SCAN_4D9D9F0",
    ]
    .iter()
    .any(|key| flag(key) == Some(true));
    cas_on || default_on || opt_in
}

#[test]
fn title_optimizations_default_on_for_bit_exact_levers_and_respect_opt_outs() {
    let requested = |vars: &[(&str, &str)]| {
        title_opt_requested(|key| vars.iter().find(|(name, _)| *name == key).map(|(_, v)| v.to_string()))
    };
    let all_defaults_off = [
        ("WOOL_CAS_TO_LOCK_ADD", "0"),
        ("WOOL_PSO_CACHE", "0"),
        ("WOOL_DIV4_PATCH", "0"),
        ("WOOL_FAST_SCAN_4DA9EC0", "0"),
    ];
    assert!(requested(&[]));
    assert!(!requested(&all_defaults_off));
    let mut with_verify_only = all_defaults_off.to_vec();
    with_verify_only.push(("WOOL_PSO_CACHE_VERIFY", "1"));
    assert!(!requested(&with_verify_only));
    let mut with_opt_in = all_defaults_off.to_vec();
    with_opt_in.push(("WOOL_FAST_SCAN_4D9D9F0", " YES "));
    assert!(requested(&with_opt_in));
}

// VODKA v0.7.7 1e913fe (skuzadev, GPL-3.0-or-later). TerminateProcess
// bypasses the LLVM profile runtime's normal exit handler.
#[cfg(feature = "pgo-flush")]
fn start_pgo_flusher() {
    unsafe extern "C" {
        fn __llvm_profile_write_file() -> i32;
    }
    let started = std::thread::Builder::new().name("pgo-flush".into()).spawn(|| {
        let _policy = wool_core::thread_policy::apply_background_thread("pgo-flush");
        loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            // SAFETY: -Cprofile-generate links the matching LLVM profile runtime.
            let rc = unsafe { __llvm_profile_write_file() };
            tracing::info!(rc, "pgo: flushed LLVM profile data");
        }
    });
    if let Err(error) = started {
        tracing::warn!(%error, "pgo: could not start the profile writer");
    }
}

// The GPU callback switches between in-world work and bulk loading. Keep the
// original thread selection until the worker returns to bulk loading.
fn background_worker(background: bool) {
    use wool_core::thread_policy::{BackgroundThreadPolicy, apply_background_thread};
    thread_local! {
        static POLICY: std::cell::RefCell<Option<BackgroundThreadPolicy>> = const { std::cell::RefCell::new(None) };
    }
    POLICY.with_borrow_mut(|policy| {
        if background {
            policy.get_or_insert_with(|| apply_background_thread("gpu worker"));
        } else {
            *policy = None;
        }
    });
}

pub fn run(
    exe: &Path,
    unimplemented: Unimplemented,
    strict: bool,
    execute: bool,
    console: Option<Console>,
    stream_budget: Option<u64>,
    card_budget: Option<u64>,
    title_args: &[String],
    late_mods: crate::mods::LateMods,
) -> Result<()> {
    use std::sync::Arc;
    use wool_hle::{HleResolver, HostPolicy};
    use wool_loader::{BindReport, UnimplementedPolicy, WithTitleDlls};

    // A title that relaunched itself: the old process must be gone first.
    wool_hle::modules::lifecycle::wait_for_previous();
    wool_hle::reports::start();
    let cfg = wool_core::Config::load()?;
    let original = std::fs::read(exe).with_context(|| format!("reading {}", exe.display()))?;
    let mut prepared = wool_loader::prepare(&original)?;
    let hash = prepared.original_hash.to_hex();
    match wool_game::identify(&hash) {
        Some(build) => {
            println!("build          {} ({hash})", build.label);
            wool_hle::reports::note_build(build.label.to_string());
        }
        None => println!("build          unknown ({hash})"),
    }

    // Patch only the loader's private copy. The original hash selects the
    // supported image, and both ends of each span must be file-backed.
    if hash.as_str() == gi_ultra::BUILD {
        let mut repair = |rva: u32, len: usize, fix: fn(&mut [u8]) -> bool| {
            let start = prepared.info.rva_to_file_offset(rva);
            let end = prepared.info.rva_to_file_offset(rva + len as u32 - 1);
            start.zip(end)
                .and_then(|(lo, hi)| prepared.bytes.get_mut(lo as usize..=hi as usize))
                .is_some_and(fix)
        };
        if repair(gi_ultra::TABLE, gi_ultra::SIZE, gi_ultra::repair) {
            tracing::info!("reflections: restored finite Ultra GI ranges in the prepared image");
        } else {
            tracing::warn!("reflections: unrecognized GI table, leaving ranges unchanged");
        }
    }
    let images = cfg.cache_subdir("images")?;
    let settings = crate::translate::settings_path(&cfg, &[exe.parent().unwrap_or(Path::new(".")).to_owned()]);
    keep_graphics_pipelines(&settings);
    wool_hle::modules::d3d12x::use_shader_cache(cfg.cache_subdir("shaders")?, pipelines_dir(&cfg, &settings)?);
    let title_dir = exe.parent().unwrap_or(Path::new("."));
    // DirectStorage's decoded results, beside the translations.
    match cfg.cache_subdir("dstorage") {
        Ok(dir) => wool_hle::modules::dstorage::use_cache(dir),
        Err(error) => tracing::warn!(%error, "dstorage store: cache unavailable, decoding directly"),
    }
    // The image takes its place first: the libraries that come with the
    // device would take addresses and TLS indices before it.
    let mapped = wool_loader::map(&prepared, &images)?;
    // The low addresses the title's graphics heap needs, before the system is
    // asked for its cards below: what hooks it could take them.
    if execute {
        wool_hle::modules::xmem::reserve_low4g_cushion();
    }
    // Our replacement shaders, before the title starts. Max Ray Tracing leaves
    // one out; it asks for the card's name, so it comes after the image.
    let chosen = wool_hle::settings::layer::chosen_console(&settings);
    wool_hle::settings::console_from_command_line(console.is_some());
    let console = pick_console(console.map(Into::into), chosen);
    wool_hle::settings::prepare_beer(&settings, console);
    wool_hle::modules::d3d12x::shader_replace::open().map_err(anyhow::Error::msg)?;
    // A missing manifest leaves id 0 and no storage quota.
    let manifest =
        std::fs::read_to_string(title_dir.join("MicrosoftGame.config")).unwrap_or_default();
    let title = wool_hle::runtime::Title::from_manifest(&manifest);
    let storage = cfg.data_subdir(&format!("{:08X}/storage", title.id))?;
    println!(
        "title          {:08X}, storage {} ({} MB)",
        title.id,
        storage.display(),
        title.storage_bytes >> 20
    );
    // The console's fixed drives: the package as `G:`, temporary files `T:`.
    wool_hle::modules::files::mount_at('G', title_dir);
    // Rebuilt copies of the package's archives (`WOOL_RPF_DIR`, `<root>\mods\rpf`).
    let rebuilt_archives = crate::mods::redirect_archives();
    let temp = cfg.data_subdir(&format!("{:08X}/temp", title.id))?;
    wool_hle::modules::files::mount_at('T', &temp);
    wool_hle::runtime::set_title(wool_hle::runtime::Title { storage, ..title });
    wool_hle::console::set(console);
    println!("console        {}", wool_hle::console::current().name());
    wool_hle::cardmem::ask(card_budget.map(|mb| mb << 20));
    // Made on its own thread while this one readies the title's code and
    // hooks; the upscalers' set-up below waits for it.
    let _device = execute.then(|| {
        before_the_device(&temp);
        wool_gpu::make_device_ahead()
    });
    let image = mapped.finish()?;
    if execute {
        // SAFETY: load finished TLS redirection and clzero patching. This
        // thread exclusively owns the mapped image until the hooks below.
        unsafe { wool_ultrawide::apply_now(image.base()) }.context("applying ultrawide patches")?;
        wool_ultrawide::settle();
    }
    // The PS5 Pro's preset is one patch of the title's code in memory; with
    // it refused the run is a plain Series X, which the title sees either way.
    if console == Model::Ps5Pro && !crate::hooks::ps5_pro_preset(&hash, image.base()) {
        println!("preset         PS5 Pro not possible with this build: this run plays as the Xbox Series X");
        wool_hle::console::set(Model::SeriesX);
    }
    // The title's watchdog is fed while a draw or dispatch waits for its
    // pipeline (`wool_gpu::pipeline`, "wait for every pipeline").
    if let Some(heartbeat) = wool_loader::watchdog_heartbeat(image.base(), &prepared.original_hash) {
        wool_hle::modules::d3d12x::feed_watchdog_at(heartbeat);
    }
    crate::watchdog::quiet(image.base(), &prepared.original_hash);
    // The program is mapped from the copy `load` wrote: the file's bytes
    // and their patched copy are not read again, and were held for the
    // whole run (two blocks of 114.7 MB each for the title, in
    // physical memory: one run's memory map).
    drop(prepared);
    drop(original);
    wool_hle::runtime::set_main_image(image.base());
    wool_hle::runtime::set_image_path(image.base(), exe);
    wool_hle::modules::kernel::set_title_args(exe, title_args);
    println!(
        "mapped at      {:#x} (preferred {:#x})",
        image.base(),
        image.info().image_base
    );
    let resolver = HleResolver::new(if strict {
        HostPolicy::none()
    } else {
        HostPolicy::default()
    });
    let wanted = |dll: &str| title_dll(&resolver.host, dll);
    let dlls = wool_loader::load_title_dlls(image.info(), title_dir, &images, &wanted)?;
    for (name, dll) in &dlls {
        println!("title dll      {name} at {:#x}", dll.base());
        wool_hle::runtime::set_image_path(dll.base(), &title_dir.join(name));
    }

    let policy = match unimplemented {
        Unimplemented::Trap => UnimplementedPolicy::Trap,
        Unimplemented::Zero => UnimplementedPolicy::ReturnZero,
    };
    let with_dlls = WithTitleDlls {
        inner: &resolver,
        dlls: &dlls,
    };
    // The logos skipped (`WOOL_SKIP_INTRO`, `WOOL_SKIP_BINK`).
    let with_dlls = wool_hle::modules::bink::SkipMovies { inner: &with_dlls };
    let show = |name: &str, report: BindReport| {
        println!(
            "bound          {name}: {} hle, {} host, {} title, {} missing",
            report.hle,
            report.host,
            report.title,
            report.missing.len()
        );
        for m in &report.missing {
            println!("  missing      {}!{}", m.dll, m.symbol);
        }
    };
    for (name, dll) in &dlls {
        show(name, dll.bind_imports(&with_dlls, policy)?);
    }
    let exe_name = exe.file_name().unwrap_or_default().to_string_lossy();
    show(&exe_name, image.bind_imports(&with_dlls, policy)?);
    if !execute {
        println!("not executing (pass --execute to start the title)");
        return Ok(());
    }
    // Issue #121 / #96: prevent Windows display sleep and screensavers while playing
    // (especially on gamepad / cutscenes where no mouse/keyboard events arrive).
    struct SleepInhibitGuard;
    impl Drop for SleepInhibitGuard {
        fn drop(&mut self) {
            unsafe extern "system" {
                fn SetThreadExecutionState(es_flags: u32) -> u32;
            }
            const ES_CONTINUOUS: u32 = 0x8000_0000;
            // SAFETY: resets this thread's execution-state request on exit.
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
    }
    let _sleep_guard = {
        unsafe extern "system" {
            fn SetThreadExecutionState(es_flags: u32) -> u32;
        }
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
        const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
        // SAFETY: Win32 kernel32 call with valid documented flags.
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
        }
        SleepInhibitGuard
    };
    // On-screen button prompts (PC keyboard key caps, PlayStation, or stock Xbox):
    //   WOOL_PROMPTS env var overrides; otherwise `Prompts` in `bindings.ini`
    //   (`auto` selects PC keyboard key caps whenever `bindings.ini` is active).
    {
        use wool_game::prompts::Style;
        use wool_hle::modules::gameinput::mnk::{self, PromptMode};
        let env_style = std::env::var("WOOL_PROMPTS")
            .ok()
            .map(|s| s.trim().to_ascii_lowercase());
        enum SelectedPrompts {
            Auto,
            Fixed(Style),
            Off,
        }
        let selected = match env_style.as_deref() {
            Some("0" | "off" | "xbox" | "none") => SelectedPrompts::Off,
            Some("playstation" | "ps" | "dualsense") => SelectedPrompts::Fixed(Style::PlayStation),
            Some("keys" | "keycaps" | "keyboard" | "kb") => SelectedPrompts::Fixed(Style::KeyCaps),
            Some("auto") => SelectedPrompts::Auto,
            _ => match mnk::prompt_mode() {
                PromptMode::Auto => SelectedPrompts::Auto,
                PromptMode::Keys => SelectedPrompts::Fixed(Style::KeyCaps),
                PromptMode::PlayStation => SelectedPrompts::Fixed(Style::PlayStation),
                PromptMode::Xbox => SelectedPrompts::Off,
            },
        };
        if mnk::available() {
            wool_game::prompts::use_bound_keys(mnk::bound_keys());
        }
        if let Some(b) = wool_game::identify(&hash) {
            match selected {
                SelectedPrompts::Auto => {
                    let at_start = if wool_hle::modules::gameinput::playstation::connected() {
                        Some(Style::PlayStation)
                    } else if wool_hle::modules::gameinput::xinput_connected() {
                        None
                    } else if mnk::enabled() {
                        Some(Style::KeyCaps)
                    } else {
                        None
                    };
                    let pick: wool_game::prompts::hook::Pick = Box::new(move || {
                        use wool_hle::modules::gameinput::LastInput;
                        match wool_hle::modules::gameinput::last_input() {
                            None => at_start,
                            Some(LastInput::KeyboardMouse) => Some(Style::KeyCaps),
                            Some(LastInput::PlayStationPad) => Some(Style::PlayStation),
                            Some(LastInput::Pad) => None,
                        }
                    });
                    // SAFETY: image is mapped and no title threads run yet.
                    match unsafe {
                        wool_game::prompts::hook::install(
                            &image,
                            b.key_prompts,
                            vec![Style::KeyCaps, Style::PlayStation],
                            pick,
                        )
                    } {
                        Ok(()) => println!("prompts        live auto (KBM / PlayStation / Xbox): hook placed"),
                        Err(refused) => println!("prompts        live auto: {refused}"),
                    }
                }
                SelectedPrompts::Fixed(style) => {
                    let label = match style {
                        Style::PlayStation => "PlayStation symbols",
                        Style::KeyCaps => "Keyboard key caps",
                    };
                    let pick: wool_game::prompts::hook::Pick = Box::new(move || Some(style));
                    // SAFETY: image is mapped and no title threads run yet.
                    match unsafe {
                        wool_game::prompts::hook::install(&image, b.key_prompts, vec![style], pick)
                    } {
                        Ok(()) => println!("prompts        {label}: hook placed"),
                        Err(refused) => println!("prompts        {label}: {refused}"),
                    }
                }
                SelectedPrompts::Off => {}
            }
        }
    }
    // DualSense adaptive triggers, R2 notch, PS5 rumble curve, light bar and
    // USB haptics (ported from #1525/#1380/#1672): hooks into
    // the title before it runs, and their release when `run` returns.
    wool_hle::modules::gameinput::install_dualsense_triggers();
    struct PadReleaseGuard;
    impl Drop for PadReleaseGuard {
        fn drop(&mut self) {
            wool_hle::modules::gameinput::shutdown();
        }
    }
    let _pad_release = PadReleaseGuard;
    // It takes one call of one mission, by its program, its place in it and its arguments: nothing else is changed.
    if std::env::var("WOOL_PARACHUTE_GUARD").is_ok_and(|v| v.trim() == "0") {
        tracing::info!("parachute mission guard: off (WOOL_PARACHUTE_GUARD=0)");
    } else if wool_loader::enable_parachute_guard(&hash, image.base()) {
        tracing::info!("parachute mission guard enabled");
    } else {
        tracing::info!("parachute mission guard unavailable for this title image");
    }
    // A script that asks a field of no object goes on instead of ending the title.
    if std::env::var("WOOL_SCRIPT_GUARD").is_ok_and(|v| v.trim() == "0") {
        tracing::info!("script guard: off (WOOL_SCRIPT_GUARD=0)");
    } else if wool_loader::enable_script_guard(&hash, image.base()) {
        tracing::info!("script guard: a field of no object reads as zero (WOOL_SCRIPT_GUARD=0 turns it off)");
    } else {
        tracing::info!("script guard: not for this build of the title");
    }
    wool_hle::modules::kernel::save_pipelines_on_console_close();
    // Every thread's stack when the title stops for good (the stall observer).
    wool_hle::modules::d3d12x::stacks_at_stall(wool_loader::dump_stacks);
    // And when it stops for some seconds only.
    wool_hle::modules::d3d12x::stacks_at_stop(wool_loader::stacks_together);
    // Where the processors go (`WOOL_THREAD_CPU`).
    wool_loader::thread_cpu_with(wool_loader::locate);
    // The game's speed every 5 s, and each of its clocks (`WOOL_GAME_CLOCK`).
    wool_hle::gameclock::start();
    #[cfg(feature = "diagnostics")]
    diagnostics();
    // Before any hook: it aims the title's instructions at moved arrays, and a detour's copy of some would not follow.
    crate::subrender::recording_threads(&hash, image.base());
    bvh_builder(&image, &hash)?;
    crate::hooks::constant_uploads(&hash, image.base());
    crate::hooks::fence_wait(&hash, image.base());
    crate::hooks::spatial_audio_init(&hash, image.base());
    // SAFETY: the image matches the original hash and the title has not started.
    unsafe { crate::hooks::audio_mix_unlock(&hash, image.base()) };
    // SAFETY: as above.
    unsafe { crate::hooks::audio_no_output(&hash, image.base()) };
    crate::hooks::capacities(&hash, image.base());
    // SAFETY: this is the mapped image for this hash, before the title runs.
    unsafe { crate::hooks::range_allocator(&hash, image.base()) };
    if rebuilt_archives > 0 {
        crate::hooks::archive_signatures(&image);
    }
    // Pool guards (sister v0.6.3, Wave 6L): more parallel-for batch
    // contexts, the long-session record pools, the pool-full trap, and the
    // vehicle free list's cycle/out-of-bounds checks and lock.
    crate::jobpool::install(&hash, image.base());
    crate::poolfix::install(&hash, image.base());
    // VODKA #3802 (GPL-3.0-or-later). Pool sizing defaults on, but the
    // scratch fallback can omit textures on overflow and is opt-in only.
    if std::env::var_os("WOOL_RECORD_POOL_FALLBACK").is_some_and(|v| v == "1") {
        crate::record_room::install_fallback(&hash, image.base());
    }
    crate::poolfull::install(&hash, image.base());
    crate::vehfree::install(&hash, image.base(), image.info().size_of_image as usize);
    crate::vehlock::install();
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::crashguard::install(&hash, image.base()) };
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::repairguard::install(&hash, image.base()) };
    // SAFETY: as above.
    unsafe { wool_hle::vehicleguard::install(&hash, image.base()) };
    // SAFETY: as above.
    unsafe { wool_hle::vehicle_lod_distances::install(&hash, image.base()) };
    // SAFETY: as above.
    unsafe { wool_hle::kept_request::install(&hash, image.base()) };
    // Record-set overflow guard (sister v0.6.3): only acts on the
    // retail build whose bytes it verifies; `WOOL_RECSET_GUARD=0` disables it.
    let known_build = wool_game::hooks::hooks(&hash).is_some();
    // SAFETY: the mapped title image of that size; no title thread runs yet.
    unsafe { wool_hle::recguard::install(image.base(), image.info().size_of_image as usize, known_build) };
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::viewwatch::install(&hash, image.base()) };
    // RT Ultra (sister v0.6.3): always-on Q3 ray-tracing guards plus the opt-in
    // `WOOL_RT_ULTRA`/`WOOL_RT_EXPERIMENTAL` tuning. It writes retail-build globals, so only the
    // known build gets it; there is no per-frame settings hook here, so a 250 ms thread re-applies it.
    if known_build {
        wool_hle::rtultra::install(image.base());
        let started = std::thread::Builder::new().name("wool-rt-ultra".to_owned()).spawn(|| loop {
            wool_hle::rtultra::frame();
            crate::jobpool::say_waits();
            std::thread::sleep(std::time::Duration::from_millis(250));
        });
        if let Err(error) = started {
            tracing::warn!("RT Ultra: fallback thread did not start: {error}");
        }
    } else {
        tracing::warn!("RT Ultra: skipped (not the retail build)");
    }
    crate::pieces::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    crate::hooks::stream_pager(&hash, image.base(), stream_budget.map(|mb| mb << 20)).map_err(anyhow::Error::msg)?;
    crate::mips::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    crate::hooks::streamed_final(&hash, image.base());
    wool_hle::mouselook::install_for(&hash, image.base());
    wool_hle::vehicle::install_for(&hash, image.base());
    wool_hle::native_actions::install_for(&hash, image.base());
    // Task-graph join wake (`WOOL_JOIN_WAKE`, `WOOL_JOINWAKE_5DF640`): it
    // compares `Job_PoolWakeWorkers` and `Job_QueuePop` byte for byte, so it
    // goes in before the SysDependency futex detours the one and the spin
    // fixes replace the other; at run time its wakes go through the futex.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::joinwake::install(&hash, image.base(), None) };
    crate::hooks::render_phases(&hash, image.base());
    crate::hooks::render_phases_create(&hash, image.base());
    crate::hooks::reflex(&hash, image.base());
    // SysDependency worker futex (`WOOL_JOB_FUTEX`, `WOOL_PHASE_AWARE_SPIN`,
    // `WOOL_SYSDEP_EXACT_WAKE`, `WOOL_SYSDEP_LINKED_RECHECK`).
    crate::hooks::sysdep_futex(&hash, image.base());
    crate::hooks::global_tables(&hash, image.base());
    crate::hooks::descriptor_tables(&hash, image.base());
    crate::hooks::wcheap_final(&hash, image.base());
    let rr_at_start = dlss(&hash, &image)?;
    // The upscaler is optional. The GPU is required for CPU-addressed
    // textures, including the first water readback. Stop before spawn_main
    // with the original initialization error instead of aborting there.
    wool_gpu::require_gameplay_device().map_err(anyhow::Error::msg)?;
    apply_denoiser_patches(&hash, image.base(), rr_at_start);
    crate::hooks::view_pool_free(&hash, image.base());
    crate::hooks::stream_band_choice(&hash, image.base());
    // Trees above the title's own quality vanish without it (`tree_quality`).
    // SAFETY: the mapped title image of this hash; no title thread runs yet.
    if wool_hle::settings::trees_asked() && unsafe { crate::tree_quality::install(&hash, image.base()) }? {
        wool_hle::settings::trees_fixed();
    }
    crate::hooks::settings(&hash, image.base());
    // Max Ray Tracing (`beer_rr`, WOOL_RR_RAW_TITLE=beer; off by default): checks the boot and
    // writes the title's seven sites; any refusal leaves the title on its stock path.
    if known_build {
        wool_hle::rrtitle::arm_at_boot(image.base(), rr_at_start).map_err(anyhow::Error::msg)?;
    } else {
        wool_hle::rrtitle::refuse_at_boot("unknown_build");
    }
    crate::hooks::first_person(&hash, image.base());
    crate::hooks::turn_limit(&hash, image.base());
    crate::hooks::population(&hash, image.base());
    crate::hooks::aim_vignette(&hash, image.base());
    crate::hooks::rain_height_range(&hash, image.base());
    crate::save_wait::install(&hash, image.base());
    crate::weather::install(&hash, image.base());
    crate::rain::install(&hash, image.base(), image.info().size_of_image as usize, crate::weather::installed());
    crate::copyback::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    crate::hair::install(image.base(), image.info().size_of_image as usize);
    // The sun's shadow map at its full size in every frame (`WOOL_SUN_SHADOWS_FULL`).
    crate::sun_shadows::install(&hash, image.base());
    // Trees that change into their flat stand-ins over 10 metres (`WOOL_TREE_FADE`).
    crate::tree_fade::install(&hash, image.base());
    // Near geometry and props that are streamed into view fade in (`WOOL_FADE_IN`).
    crate::fade_in::install(&hash, image.base())?;
    // Streamed textures come in at the level an upscaler reads (`WOOL_TEXTURE_DISTANCE`).
    crate::texture_distance::install(&hash, image.base())?;
    // Meshes that give way to each other slowly (`WOOL_LOD_GRADIENT`): after `tree_quality`, whose
    // code compares the selector's entry that this hooks.
    crate::gradient::install(&hash, image.base())?;
    // A tree's flat stand-in stays until its mesh is there (`WOOL_TREE_CHANGE`).
    crate::tree_change::install(&hash, image.base())?;
    // Trees keep their mesh farther away in reflections (`WOOL_RT_TREE_DISTANCE`).
    crate::tree_reflections::install(&hash, image.base());
    // The ripples and foam of small waters against their turn of every frame
    // (`WOOL_WATER_DISTURBER_ORDER`): before the lock it compares is replaced.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::water_order::install(&hash, image.base(), image.info().size_of_image as usize) };
    crate::hooks::mip_counts(&hash, image.base());
    #[cfg(feature = "diagnostics")]
    crate::hooks::speech(&hash, image.base());
    crate::hooks::video_planes(&hash, image.base());
    crate::heap_events::heap_events(&hash, image.base());
    // The wooL rows in the title's pause menu (`WOOL_PAUSE_ENTRY`, on), before the title runs.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::pauseentry::install(&hash, image.base()) };
    // The native scan of the job queues (`WOOL_FAST_SCAN_4D9D9F0`, off unless asked for) compares
    // the title's with the job pop inside it: before the spin fixes replace that one, and after
    // join wake, which compares the entry this replaces.
    crate::title_opt::install_priority_scan(&hash, image.base(), image.info());
    // Other hooks check the entry bytes of the lock and
    // the job pop these replace (`WOOL_TTAS_SPINFIX`).
    crate::hooks::spin_fixes(&hash, image.base());
    // LMB v0.6.3 (GPL-3.0-or-later): after all detours, before title threads.
    if title_opt_requested(|key| std::env::var(key).ok()) {
        crate::title_opt::install(&hash, image.base(), image.info());
    }
    let late = LateDlls {
        host: resolver.host.clone(),
        title_dir: title_dir.to_owned(),
        cache_dir: images,
        policy,
        mapped: std::sync::Mutex::new(dlls.clone()),
        lock: LoaderLock::default(),
    };
    wool_hle::runtime::set_title_dll_loader(Box::new(move |file| {
        late.load(file, show).map_err(|e| format!("{e:#}"))
    }));
    // The mods that waited: the image is as it stays, every hook of ours is placed, and no title
    // thread runs yet.
    late_mods.load();
    // SAFETY: imports are bound; from here on we run title code.
    let main = unsafe { Arc::new(image).spawn_main(dlls, wool_hle::modules::placement::title_thread)? };
    let code = main
        .join()
        .map_err(|_| anyhow::anyhow!("title main thread panicked"))??;
    // A direct entry-point return bypasses the CRT exit hook. Drain before
    // the loader's atexit handler ends the other threads.
    wool_hle::modules::lifecycle::drain_saves();
    println!("title exited with {code}");
    Ok(())
}

/// What must be in place before the device is made: the settings, the
/// placement of threads, the reports of a crash inside the driver, the low
/// addresses the driver could take, and the timers.
fn before_the_device(temp: &Path) {
    wool_core::thread_policy::init();
    // Register before placement::start's legacy background callback. Priority
    // only and disabled modes preserve the existing worker placement.
    if wool_core::thread_policy::soft_background_enabled() {
        wool_gpu::on_background_thread(background_worker);
    }
    #[cfg(feature = "pgo-flush")]
    start_pgo_flusher();
    // Host device creation (including upscaler setup) can map driver caches
    // before the title has a chance to reserve its 32-bit graphics heap.
    // (Kept since the image was mapped; a second call does nothing.)
    wool_hle::modules::xmem::reserve_low4g_cushion();
    #[cfg(windows)]
    {
        // mimalloc reads its Windows page-size options before main. Supply
        // a dedicated arena after the low-address guest reservation instead.
        unsafe extern "C" {
            fn mi_manage_os_memory(
                start: *mut std::ffi::c_void,
                size: usize,
                committed: bool,
                pinned: bool,
                zero: bool,
                numa_node: i32,
            ) -> bool;
        }
        // SAFETY: the global allocator links mimalloc v3 with this exact ABI.
        unsafe { wool_core::large_pages::init(mi_manage_os_memory) };
    }
    // Which processors title threads run on, before anything starts one.
    wool_hle::modules::placement::start();
    // The settings file before the hooks that read it.
    wool_hle::settings::load(wool_hle::runtime::title().settings_file());
    wool_loader::report_crashes();
    wool_loader::log_crashes_to(temp.with_file_name("crashes.log"));
    // A folder in `reports` for a crash, a hang, a lost card, or F9.
    if let Some(title_data) = temp.parent() {
        wool_hle::reports::use_title_data(title_data.to_path_buf());
    }
    wool_loader::after_a_crash(wool_hle::reports::crashed);
    wool_hle::reports::crash_memory_with(wool_loader::crash_memory);
    wool_hle::reports::facts_with(wool_hle::report_facts);
    wool_hle::reports::key_given_away_by(wool_hle::modules::gameinput::mnk::report_key_given_away);
    wool_hle::modules::kernel::report_host_aborts();
    wool_hle::runtime::use_console_timers();
}

/// The title's calls into the console's ray-tracing structure builder
/// (`XboxBvhBuilder.dll`) go to `wool_gpu::bvh`, which answers the prebuild with the host's
/// sizes and the build, rehydrate and copy calls with host structures alone (the prebuild with
/// the DLL's own when the host has no ray tracing), and the title's structure memory is the
/// layer's buffers (`crate::hooks::bvh_memory`). Only if all four imports are there and both
/// memory functions are detoured; else no import is touched (a detour placed runs the function
/// as it was), and nothing builds the title's structures.
fn bvh_builder(image: &wool_loader::LoadedImage, hash: &str) -> Result<()> {
    use wool_hle::bvh;
    const DLL: &str = "xboxbvhbuilder";
    const PREBUILD: &str = "?GetRaytracingAccelerationStructurePrebuildInfo@XboxBvhBuilder@@";
    let imports = [
        (PREBUILD, bvh::prebuild as *const () as usize),
        ("?BuildRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@", bvh::build as *const () as usize),
        ("?RehydrateRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@", bvh::rehydrate as *const () as usize),
        ("?CopyRaytracingAccelerationStructure@XboxBvhBuilder@@", bvh::copy as *const () as usize),
    ];
    // All four first: one missing, or bound to nothing (the prebuild's is called without host
    // ray tracing), leaves every slot as it was.
    let bound = |symbol: &str| image.bound_import(DLL, symbol).is_some_and(|(_, at)| at != 0);
    if let Some((missing, _)) = imports.iter().find(|(symbol, _)| !bound(symbol)) {
        tracing::warn!("hook: none for the ray-tracing structure builder: no bound import {missing}");
        return Ok(());
    }
    if !crate::hooks::bvh_memory(hash, image.base()) {
        tracing::warn!("hook: none for the ray-tracing structure builder: its structure memory's functions are not detoured");
        return Ok(());
    }
    let mut console_prebuild = 0;
    for (symbol, entry) in imports {
        let original = image.hook_import(DLL, symbol, entry)?;
        if symbol == PREBUILD {
            console_prebuild = original.unwrap_or(0);
        }
        tracing::debug!("hook: {symbol} (host ray tracing)");
    }
    bvh::now_hooked(console_prebuild);
    Ok(())
}

/// Unless `WOOL_UPSCALER=off`: the title's FidelityFX upscaler is answered
/// by DLSS or FSR (`wool_gpu::dlss`, `wool_gpu::fsr`): the four
/// FidelityFX imports go to the layer and the title's upscaler pick is
/// detoured to the FidelityFX path. Everything is checked first (the build's
/// hooks, the imports, NGX and AMD's runtime on the host device); each of
/// the two missing is said, and with neither the title is left as it is.
fn dlss(hash: &str, image: &wool_loader::LoadedImage) -> Result<bool> {
    use wool_hle::dlss;
    let mode = wool_game::hooks::hooks(hash).and_then(|h| h.upscaler_mode);
    if !dlss::wanted() {
        if let Some(mode) = mode {
            crate::hooks::upscaler_fallback(image.base(), &mode);
        }
        return Ok(false);
    }
    let not_used = |why: &str| {
        println!("dlss           not used: {why}");
        dlss::not_used(why);
    };
    const DLL: &str = "amd_fidelityfx_loader_xbox";
    let Some(mode) = mode else {
        not_used("no hooks for this build (the upscaler's pick)");
        return Ok(false);
    };
    let imports = [
        ("ffxCreateContext", dlss::create_context as *const () as usize),
        ("ffxDestroyContext", dlss::destroy_context as *const () as usize),
        ("ffxDispatch", dlss::dispatch as *const () as usize),
        ("ffxQuery", dlss::query as *const () as usize),
    ];
    if let Some((missing, _)) = imports.iter().find(|(symbol, _)| image.bound_import(DLL, symbol).is_none()) {
        not_used(&format!("no import {missing}"));
        return Ok(false);
    }
    // Each upscaler readied by itself: one missing leaves the other.
    let mut ready = false;
    for (upscaler, name, prepared) in [
        (dlss::DLSS, "DLSS", dlss::prepare()),
        (dlss::FSR, "FSR", wool_hle::fsr::prepare()),
        (dlss::XESS, "XeSS", wool_hle::xess::prepare()),
    ] {
        match prepared {
            Ok(line) => {
                println!("dlss           {name}: {line}");
                ready = true;
            }
            Err(why) => {
                println!("dlss           {name} not there: {why}");
                dlss::missing(upscaler, &why);
            }
        }
    }
    if !ready {
        crate::hooks::upscaler_fallback(image.base(), &mode);
        not_used("none of DLSS, FSR and XeSS is there");
        return Ok(false);
    }
    // The imports first: only the FidelityFX path calls them, and it is not
    // taken until the pick is detoured. The console's FidelityFX code is
    // never called.
    for (symbol, entry) in imports {
        image.hook_import(DLL, symbol, entry)?;
        tracing::debug!("hook: {symbol} (WOOL_UPSCALER)");
    }
    let hooked = crate::hooks::upscaler_mode(image.base(), &mode);
    if hooked {
        // Frame generation goes by the upscaler dispatch's inputs.
        crate::hooks::camera_source(hash, image.base());
        // Each generator's answer: DLSS's where Streamline is set up,
        // AMD's where its runtime loads (`wool_hle::ffx::prepare`).
        for line in wool_hle::dlssfg::prepare() {
            println!("dlss           {line}");
        }
    }
    Ok(hooked && dlss::rr_at_start() && wool_hle::rr::asked())
}

fn apply_denoiser_patches(hash: &str, base: usize, _rr_active: bool) {
    let Some(build) = wool_game::identify(hash) else {
        return;
    };
    let setting = std::env::var("WOOL_TITLE_DENOISERS").unwrap_or_default();
    let setting = setting.trim();
    // Keep the title's reflection & shadow denoisers intact by default even
    // when Ray Reconstruction is active: disabling the reflection spatial
    // filters causes car-window red/salmon reflection artifacts and up to
    // 16-34% reflective-scene GPU regressions (PR #930 A/B). Explicit opt-in
    // remains available via `WOOL_TITLE_DENOISERS=0` or `=reflections`.
    let (why, lists): (&str, &[&[wool_game::CodePatch]]) = if setting == "0" {
        ("WOOL_TITLE_DENOISERS=0", &[build.denoiser_filters, build.denoiser_histories])
    } else if setting.eq_ignore_ascii_case("reflections") {
        ("WOOL_TITLE_DENOISERS=reflections", &[build.denoiser_filters])
    } else {
        ("", &[])
    };
    let mut patched = 0usize;
    for list in lists {
        for p in *list {
            // SAFETY: checked `expect` bytes inside the mapped title image before title threads start.
            match unsafe { wool_loader::patch(base + p.rva, p.expect, p.write) } {
                Ok(()) => patched += 1,
                Err(e) => tracing::warn!(patch = p.name, rva = format_args!("{:#x}", p.rva), "{why}: denoiser patch skipped: {e}"),
            }
        }
    }
    if patched > 0 {
        println!("dlss           {why}: patched {patched} title denoiser site(s)");
    }
}

/// The debugging aids (README): scheduled stack dumps.
#[cfg(feature = "diagnostics")]
fn diagnostics() {
    wool_loader::dump_stacks_on_schedule();
    wool_hle::modules::audio::timing_probe();
}

/// DLLs the host or our runtime provide are never taken from the title.
fn title_dll(host: &wool_hle::HostPolicy, dll: &str) -> bool {
    !host.allows(dll) && !wool_hle::registry().iter().any(|m| m.serves(dll))
}

/// Title DLLs the title loads itself (`LoadLibrary`) that nothing imports,
/// e.g. The title's upscaler behind its FidelityFX loader.
struct LateDlls {
    host: wool_hle::HostPolicy,
    title_dir: std::path::PathBuf,
    cache_dir: std::path::PathBuf,
    policy: wool_loader::UnimplementedPolicy,
    /// Every title DLL mapped so far, to bind new ones against.
    mapped: std::sync::Mutex<Vec<(String, wool_loader::LoadedImage)>>,
    lock: LoaderLock,
}

impl LateDlls {
    /// Every `LoadLibrary` of the title comes here first. Returns a title
    /// image called `file`, mapping it and the title DLLs it needs first,
    /// binding them and running their `DllMain` on the calling thread, as
    /// the Windows loader would; `None` if `file` is no title image.
    fn load(
        &self,
        file: &str,
        show: impl Fn(&str, wool_loader::BindReport),
    ) -> Result<Option<usize>> {
        use wool_hle::runtime::{forget_image, image_named, set_image_path};
        // Waits while another thread initialises a DLL; a `DllMain` that
        // loads another DLL re-enters.
        self.lock.hold(|| {
            if let Some(base) = image_named(file) {
                return Ok(Some(base));
            }
            let new = {
                let mut mapped = self.mapped.lock().unwrap_or_else(|e| e.into_inner());
                let wanted = |dll: &str| title_dll(&self.host, dll) && image_named(dll).is_none();
                let new = wool_loader::load_title_dll(
                    file,
                    &self.title_dir,
                    &self.cache_dir,
                    &wanted,
                )?;
                let hle = wool_hle::HleResolver::new(self.host.clone());
                let old = wool_loader::WithTitleDlls {
                    inner: &hle,
                    dlls: &mapped,
                };
                let resolver = wool_loader::WithTitleDlls {
                    inner: &old,
                    dlls: &new,
                };
                let resolver = wool_hle::modules::bink::SkipMovies { inner: &resolver };
                for (name, dll) in &new {
                    println!(
                        "title dll      {name} at {:#x} (loaded by the title)",
                        dll.base()
                    );
                    show(name, dll.bind_imports(&resolver, self.policy)?);
                    set_image_path(dll.base(), &self.title_dir.join(name));
                }
                // Visible before their `DllMain`s run, which may load more.
                mapped.extend(new.iter().cloned());
                new
            };
            let failed = new.iter().enumerate().find_map(|(i, (name, dll))| {
                // SAFETY: bound above, dependencies attached first.
                let attached = unsafe { dll.attach() };
                attached
                    .err()
                    .map(|e| (i, e.context(format!("attaching {name}"))))
            });
            let Some((i, error)) = failed else {
                return Ok(new.last().map(|(_, dll)| dll.base()));
            };
            // As `LoadLibrary` does when a `DllMain` fails: detach what this
            // load attached (the failed one too) and unmap all of it.
            let bases: Vec<_> = new.iter().map(|(_, d)| d.base()).collect();
            self.mapped
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|(_, d)| !bases.contains(&d.base()));
            for (_, done) in new[..=i].iter().rev() {
                // SAFETY: attached (or failing to) on this thread just now.
                unsafe { done.detach() };
            }
            for (_, dll) in new {
                forget_image(dll.base());
                // SAFETY: detached, and no title code holds it yet.
                unsafe { dll.unload() };
            }
            Err(error)
        })
    }
}

/// The Windows loader lock's shape: one thread at a time, re-entered by
/// the thread that holds it.
#[derive(Default)]
struct LoaderLock {
    owner: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    free: std::sync::Condvar,
}

impl LoaderLock {
    fn hold<T>(&self, f: impl FnOnce() -> T) -> T {
        let me = std::thread::current().id();
        let lock = || self.owner.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut owner = lock();
            while owner.0.is_some_and(|o| o != me) {
                owner = self.free.wait(owner).unwrap_or_else(|e| e.into_inner());
            }
            *owner = (Some(me), owner.1 + 1);
        }
        let result = f();
        let mut owner = lock();
        owner.1 -= 1;
        if owner.1 == 0 {
            owner.0 = None;
            self.free.notify_one();
        }
        result
    }
}

/// The folder compiled pipelines are kept in: `WOOL_PIPELINE_CACHE_DIR`,
/// else `pipeline_cache_dir` of the title's settings file (read here, before
/// the title starts), else the cache's `pipelines`. A folder asked for that
/// is inside the source tree or cannot be made is said once, and the
/// cache's is used.
pub(crate) fn pipelines_dir(cfg: &wool_core::Config, settings: &Path) -> Result<std::path::PathBuf> {
    use wool_core::config::{PipelinesFrom, cache_dir_at, pipelines_override};
    let setting = wool_hle::settings::layer::value(settings, "pipeline_cache_dir");
    let env = std::env::var_os("WOOL_PIPELINE_CACHE_DIR");
    if let Some((dir, from)) = pipelines_override(env.as_deref(), setting.as_deref()) {
        let by = match from {
            PipelinesFrom::Env => "WOOL_PIPELINE_CACHE_DIR".to_owned(),
            PipelinesFrom::Settings => format!("pipeline_cache_dir in {}", settings.display()),
        };
        match cache_dir_at(&dir) {
            Ok(dir) => {
                let fixed = from == PipelinesFrom::Env && pipelines_override(None, setting.as_deref()).is_some();
                println!(
                    "pipelines      kept in {} (from {by}){}",
                    dir.display(),
                    if fixed { "; fixed by the environment: pipeline_cache_dir (WOOL_PIPELINE_CACHE_DIR)" } else { "" }
                );
                return Ok(dir);
            }
            Err(e) => tracing::warn!(
                "pipeline cache: {} (from {by}) cannot be used ({e:#}); the cache's pipelines folder is used",
                dir.display()
            ),
        }
    }
    cfg.cache_subdir("pipelines")
}

/// `keep_graphics_pipelines` of the settings file, as earlier versions wrote
/// it, for the switch this engine reads. The environment wins.
fn keep_graphics_pipelines(settings: &Path) {
    const SWITCH: &str = "WOOL_KEEP_GRAPHICS_PIPELINES";
    let on = wool_hle::settings::layer::value(settings, "keep_graphics_pipelines").is_some_and(|v| v.eq_ignore_ascii_case("on"));
    if on && std::env::var_os(SWITCH).is_none() {
        println!("pipelines      kept in RAM (keep_graphics_pipelines in {})", settings.display());
        // SAFETY: before the threads that read the switch are started.
        unsafe { std::env::set_var(SWITCH, "1") };
    }
}

/// The console the title sees: the command line's, else the one chosen in
/// the settings menu (kept beside the settings file), else the Series S.
/// The others are the player's own choice.
pub(crate) fn pick_console(given: Option<Model>, chosen: Option<Model>) -> Model {
    given.or(chosen).unwrap_or(Model::SeriesS)
}

#[cfg(test)]
mod console_tests {
    use super::{Model, pick_console};

    #[test]
    fn nothing_chosen_plays_as_the_series_s() {
        assert_eq!(pick_console(None, None), Model::SeriesS);
    }

    #[test]
    fn a_choice_wins_and_the_command_line_wins_over_the_menu() {
        for c in Model::ALL {
            assert_eq!(pick_console(None, Some(c)), c);
            assert_eq!(pick_console(Some(c), None), c);
            assert_eq!(pick_console(Some(c), Some(Model::SeriesS)), c);
            assert_eq!(pick_console(Some(Model::SeriesS), Some(c)), Model::SeriesS);
        }
    }

    #[test]
    fn the_command_line_has_the_same_words_as_the_menus_file() {
        use clap::ValueEnum;
        for c in Model::ALL {
            let given = crate::Console::from_str(c.key(), false).expect("a word of --console");
            assert_eq!(Model::from(given), c);
        }
    }
}
