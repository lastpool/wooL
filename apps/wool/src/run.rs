use std::path::Path;

use anyhow::{Context, Result};

use crate::{Console, Unimplemented};

pub fn run(
    exe: &Path,
    unimplemented: Unimplemented,
    strict: bool,
    execute: bool,
    console: Option<Console>,
    stream_budget: Option<u64>,
    card_budget: Option<u64>,
    title_args: &[String],
) -> Result<()> {
    use std::sync::Arc;
    use wool_hle::{HleResolver, HostPolicy};
    use wool_loader::{BindReport, UnimplementedPolicy, WithTitleDlls};

    // A title that relaunched itself: the old process must be gone first.
    wool_hle::modules::lifecycle::wait_for_previous();
    let cfg = wool_core::Config::load()?;
    let original = std::fs::read(exe).with_context(|| format!("reading {}", exe.display()))?;
    let prepared = wool_loader::prepare(&original)?;
    let hash = prepared.original_hash.to_hex();
    let build = wool_game::identify(&hash);
    match build {
        Some(build) => println!("build          {} ({hash})", build.label),
        None => println!("build          unknown ({hash})"),
    }
    #[cfg(feature = "blackbox")]
    {
        wool_hle::blackbox::note_build(format!("{} ({hash})", build.map_or("unknown", |b| b.label)));
        wool_hle::blackbox::start();
    }

    let title_dir = exe.parent().unwrap_or(Path::new("."));
    // A missing manifest leaves id 0 and no storage quota.
    let manifest =
        std::fs::read_to_string(title_dir.join("MicrosoftGame.config")).unwrap_or_default();
    let title = wool_hle::runtime::Title::from_manifest(&manifest);
    let settings = cfg.data_dir.join(format!("{:08X}", title.id)).join("settings.ini");
    let keep = wool_hle::settings::layer_value(&settings, "keep_graphics_pipelines");
    let keep_env = std::env::var_os("WOOL_KEEP_GRAPHICS_PIPELINES");
    wool_hle::modules::d3d12x::configure_graphics_pipeline_residency(keep_graphics_pipelines(
        keep_env.as_deref(),
        keep.as_deref(),
    ));
    let images = cfg.cache_subdir("images")?;
    wool_hle::modules::d3d12x::use_shader_cache(cfg.cache_subdir("shaders")?, pipelines_dir(&cfg, &settings)?);
    // Our replacement shaders, before the title starts.
    wool_hle::modules::d3d12x::shader_replace::open().map_err(anyhow::Error::msg)?;
    // DirectStorage's decoded results, beside the translations.
    wool_hle::modules::dstorage::use_cache(cfg.cache_subdir("dstorage")?);
    let image = wool_loader::load(&prepared, &images)?;
    // The title's watchdog is fed while a draw or dispatch waits for its
    // pipeline (`wool_gpu::pipeline`, "wait for every pipeline").
    if let Some(heartbeat) = wool_loader::watchdog_heartbeat(image.base(), &prepared.original_hash) {
        wool_hle::modules::d3d12x::feed_watchdog_at(heartbeat);
    }
    quiet_title_watchdog(image.base(), &prepared.original_hash);
    // The program is mapped from the copy `load` wrote: the file's bytes
    // and their patched copy are not read again, and were held for the
    // whole run (two blocks of 114.7 MB each for the title, in
    // physical memory: one run's memory map).
    drop(prepared);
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
    let storage = cfg.data_subdir(&format!("{:08X}/storage", title.id))?;
    println!(
        "title          {:08X}, storage {} ({} MB)",
        title.id,
        storage.display(),
        title.storage_bytes >> 20
    );
    // The console's fixed drives: the package as `G:`, temporary files `T:`.
    wool_hle::modules::files::mount_at('G', title_dir);
    // Rebuilt copies of the package's archives (`WOOL_RPF_DIR`, `<wool-root>\mods\rpf`).
    let rebuilt_archives = crate::mods::redirect_archives();
    let temp = cfg.data_subdir(&format!("{:08X}/temp", title.id))?;
    wool_hle::modules::files::mount_at('T', &temp);
    wool_hle::runtime::set_title(wool_hle::runtime::Title { storage, ..title });
    let chosen = wool_hle::settings::chosen_console(&wool_hle::runtime::title().settings_file());
    wool_hle::settings::console_from_command_line(console.is_some());
    let console = pick_console(console, chosen);
    wool_hle::console::set(match console {
        Console::SeriesX => wool_hle::console::Console::SeriesX,
        Console::SeriesS => wool_hle::console::Console::SeriesS,
    });
    println!("console        {}", wool_hle::console::current().name());
    wool_hle::cardmem::ask(card_budget.map(|mb| mb << 20));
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
    // The title's Bink exports go through the movie skipper when
    // WOOL_SKIP_BINK / WOOL_SKIP_INTRO ask for it (bound as before otherwise).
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
    // Native PlayStation button prompts (Cross / Circle / Square / Triangle / L1-R2 / Touchpad)
    // and PC Keyboard key-cap prompts:
    //   WOOL_PROMPTS=auto (default), chosen once at start:
    //     WOOL_CONTROLS=mnk                      -> keyboard key caps
    //     a DualSense/DS4 pad is connected       -> PlayStation prompts
    //     WOOL_CONTROLS=pad, or an XInput pad    -> stock Xbox prompts
    //     no controller at all                   -> keyboard key caps
    //   WOOL_PROMPTS=playstation|ps|dualsense: force PlayStation prompts
    //   WOOL_PROMPTS=keys|keycaps|keyboard|kb: force PC keyboard key-cap prompts
    //   WOOL_PROMPTS=xbox: keep stock Xbox prompts
    {
        let prompts_env = std::env::var("WOOL_PROMPTS").ok();
        let env_lc = prompts_env.as_deref().map(|s| s.trim().to_ascii_lowercase());
        let style = match env_lc.as_deref() {
            Some("xbox") => None,
            Some("playstation" | "ps" | "dualsense") => Some(wool_game::prompts::Style::PlayStation),
            Some("keys" | "keycaps" | "keyboard" | "kb") => Some(wool_game::prompts::Style::KeyCaps),
            _ => auto_prompt_style(),
        };
        if let Some(style) = style {
            let label = match style {
                wool_game::prompts::Style::PlayStation => "PlayStation symbols",
                wool_game::prompts::Style::KeyCaps => "Keyboard key caps",
            };
            
            if style == wool_game::prompts::Style::KeyCaps
                && wool_hle::modules::gameinput::mouse::mnk_enabled()
            {
                wool_game::prompts::use_bound_keys(
                    wool_hle::modules::gameinput::mouse::bound_keys(),
                );
            }
            
            if let Some(b) = build {
                match unsafe { wool_game::prompts::hook::install(&image, b.key_prompts, style) } {
                    Ok(()) => println!("prompts        {label}: hook placed"),
                    Err(refused) => println!("prompts        {label}: {refused}"),
                }
            }
        }
        wool_hle::modules::gameinput::install_dualsense_triggers();
    }
    // Reserve a virtual-only cushion below 4 GiB before the host D3D12 device
    // (e.g. AMD `amdxc64.dll`) is created, so the title's 32-bit descriptor
    // heap reservation always fits.
    wool_hle::modules::xmem::reserve_low4g_cushion();
    // Release DualSense adaptive triggers and stop pad rumble if `run` returns
    // normally or unwinds after startup.
    struct PadReleaseGuard;
    impl Drop for PadReleaseGuard {
        fn drop(&mut self) {
            wool_hle::modules::gameinput::shutdown();
        }
    }
    let _pad_release = PadReleaseGuard;
    // Which processors title threads run on, before anything starts one.
    wool_hle::modules::placement::start();
    // The settings file before the hooks that read it.
    wool_hle::settings::load(wool_hle::runtime::title().settings_file());
    if let Some(res) = wool_hle::settings::requested_resolution() {
        let series_s = matches!(console, Console::SeriesS);
        if matches!(res, (3440, 1440) | (5120, 1440)) {
            let legacy = if wool_hle::modules::d3d12x::virtual_hud() {
                anyhow::ensure!(!series_s, "experimental virtual HUD requires Series X");
                let size = wool_hle::modules::d3d12x::selected_virtual_size(res)
                    .context("HUD dimensions exceed supported texture limits")?;
                crate::hud_virtual::install(image.base(), &hash, &original, res)?;
                size
            } else {
                (3840, 2160)
            };
            // SAFETY: the mapped image is live and no title thread has started.
            unsafe { crate::hooks::ultrawide_output(&hash, image.base(), series_s, res, legacy)? };
            let _ = wool_core::NATIVE_OUTPUT.set(res);
            println!("resolution     native SDR display mode {}x{}", res.0, res.1);
        } else {
            crate::hooks::ui_pool_for_resolution(&hash, image.base(), series_s, res);
        }
    } else if matches!(console, Console::SeriesS) {
        wool_hle::modules::d3d12x::set_default_present_cap(1920, 1080);
    }
    drop(original);
    wool_loader::report_crashes();
    wool_loader::log_crashes_to(temp.with_file_name("crashes.log"));
    // A report folder (`reports\`) for a crash, a hang, a GPU failure or the capture key.
    #[cfg(feature = "blackbox")]
    {
        if let Some(title_data) = temp.parent() {
            wool_hle::blackbox::use_title_data(title_data.to_path_buf());
        }
        wool_loader::pack_crashes_with(wool_hle::blackbox::pack_crash);
    }
    wool_hle::modules::kernel::report_host_aborts();
    wool_hle::runtime::use_console_timers();
    // Every thread's stack when the title stops for good (the stall observer).
    wool_hle::modules::d3d12x::stacks_at_stall(wool_loader::dump_stacks);
    // Where the title's presenting and submitting threads are in a long frame (`WOOL_HITCH_MS`).
    wool_hle::modules::d3d12x::hitch_stacks_with(wool_loader::stack_of, code_place);
    // The title's game clocks against the real one, every 5 s (`WOOL_GAME_CLOCK`).
    wool_hle::gameclock::start();
    // The threads that used the most processor time, every 5 s (`WOOL_THREAD_CPU`).
    wool_loader::thread_cpu_with(code_place);
    #[cfg(feature = "diagnostics")]
    diagnostics();
    // Before any hook: it aims the title's instructions at moved arrays, and a detour's copy of some would not follow.
    crate::subrender::recording_threads(&hash, image.base());
    bvh_builder(&image, &hash)?;
    crate::hooks::constant_uploads(&hash, image.base());
    crate::hooks::audio_mix_unlock(&hash, image.base());
    crate::hooks::capacities(&hash, image.base());
    crate::hooks::range_allocator(&hash, image.base());
    if rebuilt_archives > 0 {
        crate::hooks::archive_signatures(&image);
    }
    crate::pieces::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    crate::hooks::stream_pager(&hash, image.base(), stream_budget.map(|mb| mb << 20)).map_err(anyhow::Error::msg)?;
    crate::mips::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    crate::hooks::streamed_final(&hash, image.base());
    crate::hooks::render_phases(&hash, image.base());
    crate::hooks::render_phases_create(&hash, image.base());
    crate::hooks::reflex(&hash, image.base());
    crate::hooks::global_tables(&hash, image.base());
    crate::hooks::descriptor_tables(&hash, image.base());
    crate::hooks::wcheap_final(&hash, image.base());
    dlss(&hash, &image)?;
    if wool_hle::modules::d3d12x::virtual_hud()
        && let Some(mode) = wool_game::hooks::hooks(&hash).and_then(|hooks| hooks.upscaler_mode)
        && let Some(&output) = wool_core::NATIVE_OUTPUT.get()
        && crate::hooks::frame_reset_for_hud(image.base(), &mode)
    {
        crate::hud_virtual::configure_live(image.base(), image.base() + mode.reset_request, output);
    }
    crate::hooks::view_pool_free(&hash, image.base());
    crate::hooks::stream_band_choice(&hash, image.base());
    crate::hooks::settings(&hash, image.base());
    crate::hooks::first_person(&hash, image.base());
    crate::hooks::rain_height_range(&hash, image.base());
    // The mouse on the world map (build 1.0.2.1 only), before the title runs.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::mapmouse::install(image.base()) };
    crate::copyback::install(&hash, image.base()).map_err(anyhow::Error::msg)?;
    #[cfg(feature = "diagnostics")]
    crate::hooks::mip_counts(&hash, image.base());
    #[cfg(feature = "diagnostics")]
    crate::hooks::speech(&hash, image.base());
    crate::hooks::video_planes(&hash, image.base());
    crate::heap_events::heap_events(&hash, image.base());
    // Direct 1:1 mouse camera (`WOOL_MOUSE_CAMERA=direct`), before the title runs.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::mousehook::install(image.base()) };
    // Keyboard driving and the vehicle camera auto-center switch (both opt-in).
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::vehicle::install(&hash, image.base()) };
    // The wooL row in the title's pause menu (`WOOL_PAUSE_ENTRY`, on), before the title runs.
    // SAFETY: the mapped title image; no title thread runs yet.
    unsafe { wool_hle::pauseentry::install(&hash, image.base()) };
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
    // SAFETY: imports are bound; from here on we run title code.
    let main = unsafe { Arc::new(image).spawn_main(dlls, wool_hle::modules::placement::title_thread)? };
    let code = main
        .join()
        .map_err(|_| anyhow::anyhow!("title main thread panicked"))??;
    println!("title exited with {code}");
    Ok(())
}

/// Makes the blobs of the pipelines earlier runs listed, ahead of a run
/// (`wool_gpu::pipeline::prepare`), in the folders a run of `exe` keeps
/// them in, with the same translations (and replacement shaders). Says
/// `prepare <done> <of>` on stdout about four times a second, and at the end
/// `prepared <done> <of> <compiled> <ready> <skipped> <failed>`.
pub fn prepare(exe: &Path, threads: Option<usize>) -> Result<()> {
    use std::io::Write;
    let cfg = wool_core::Config::load()?;
    let title_dir = exe.parent().unwrap_or(Path::new("."));
    let manifest = std::fs::read_to_string(title_dir.join("MicrosoftGame.config")).unwrap_or_default();
    let title = wool_hle::runtime::Title::from_manifest(&manifest);
    let settings = cfg.data_dir.join(format!("{:08X}", title.id)).join("settings.ini");
    wool_hle::modules::d3d12x::use_shader_cache(cfg.cache_subdir("shaders")?, pipelines_dir(&cfg, &settings)?);
    wool_hle::modules::d3d12x::shader_replace::open().map_err(anyhow::Error::msg)?;
    // One core left for the rest of the PC.
    let threads = threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(1).max(1));
    // The first start: the list shipped beside `wool.exe` stands in for the
    // runs' (which it then grows into), so every pipeline the title creates
    // is made now.
    if let Some(shipped) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(FIRST_START))) {
        match wool_hle::modules::d3d12x::seed_list(&shipped) {
            Ok(Some(what)) => tracing::info!("prepare: the first start's list put in place from {}: {what}", shipped.display()),
            Ok(None) => {}
            Err(e) => tracing::warn!("prepare: the first start's list in {} is not used ({e})", shipped.display()),
        }
    }
    // The title's own shaders, read from its files when the store lacks what
    // the list names (a first start), or there is no list at all.
    let also = shaders_from_files(title_dir).unwrap_or_else(|e| {
        tracing::warn!("prepare: the title's shaders could not be read from its files ({e:#}); its first start makes them");
        Vec::new()
    });
    let done = wool_hle::modules::d3d12x::prepare(threads, &also, |p| {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "prepare {} {}", p.done, p.of);
        let _ = out.flush();
    })
    .context("no D3D12 device to make pipelines with")?;
    println!(
        "prepared {} {} {} {} {} {}",
        done.done, done.of, done.compiled, done.ready, done.skipped, done.failed
    );
    Ok(())
}

/// The folder beside `wool.exe` with the list of the title's pipeline
/// creations shipped for the first start (keys and plain D3D12 states only:
/// `wool first-start-list` writes it from a run's cache).
pub(crate) const FIRST_START: &str = "first-start";

/// The title's archives are read for shader files up to this size: the
/// larger ones hold its world's data (and no shaders).
const MOST_ARCHIVE: u64 = 2 << 30;

/// The file in the pipelines' folder that says which of the title's
/// archives were read for shaders (size, time, path a line), so a start
/// after them reads none again until they change (an update of the title).
const SHADERS_READ: &str = "shaders-read.txt";

/// The title's shader containers from its own files (its archives' SGD5
/// records: `wool_game::sgd5`), for the first start, before the title runs.
///
/// - With a list of the title's creations (earlier runs', or the one shipped
///   for the first start) whose shaders the store lacks: those are read
///   and stored, so `prepare` makes every listed pipeline now. Returns none.
/// - With no list: every container found is returned, for `prepare` to
///   translate into the shader cache (the pipelines need the title's states,
///   which only its run gives; the driver's part is left to it).
/// - Nothing is read when the list's shaders are all stored, or when the
///   archives are those read before (the shaders still lacking are not in
///   them: a title update; its run gives them).
fn shaders_from_files(title_dir: &Path) -> Result<Vec<Vec<u8>>> {
    use wool_hle::modules::d3d12x as gpu;
    let Some(dir) = gpu::pipeline_dir() else { return Ok(Vec::new()) };
    let (listed, missing) = gpu::listed_shaders()?;
    if !listed.is_empty() && missing.is_empty() {
        return Ok(Vec::new());
    }
    let archives = wool_game::sgd5::archives(title_dir, MOST_ARCHIVE);
    let stamp: String = archives
        .iter()
        .map(|(path, size)| {
            let time = std::fs::metadata(path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            format!("{size}\t{time}\t{}\n", path.display())
        })
        .collect();
    let marker = dir.join(SHADERS_READ);
    if archives.is_empty() || std::fs::read_to_string(&marker).is_ok_and(|read| read == stamp) {
        return Ok(Vec::new());
    }
    let began = std::time::Instant::now();
    let (mut records, mut read) = (0u64, 0usize);
    let mut seen = std::collections::HashSet::new();
    let (mut wanted, mut all) = (Vec::new(), Vec::new());
    let mut left = missing.len();
    for (path, _) in &archives {
        // With a list, the rest are read only while some of its shaders are
        // still not found.
        if !listed.is_empty() && left == 0 {
            break;
        }
        read += 1;
        wool_game::sgd5::scan_file(path, |record| {
            records += 1;
            if let Some(container) = record.unpack() {
                let key = gpu::shader_key(&container);
                if seen.insert(key.clone()) {
                    if missing.contains(&key) {
                        left -= 1;
                        wanted.push(container);
                    } else if listed.is_empty() {
                        all.push(container);
                    }
                }
            }
            true
        })
        .with_context(|| format!("reading {}", path.display()))?;
    }
    let stored = gpu::store_shaders(&wanted)?;
    std::fs::write(&marker, stamp).with_context(|| format!("writing {}", marker.display()))?;
    tracing::info!(
        archives = read,
        of = archives.len(),
        records,
        distinct = seen.len(),
        listed = listed.len(),
        lacking = missing.len(),
        stored,
        still_lacking = left,
        to_translate = all.len(),
        ms = began.elapsed().as_millis() as u64,
        "prepare: the title's shaders read from its own files"
    );
    Ok(all)
}

/// The folder compiled pipelines are kept in: `WOOL_PIPELINE_CACHE_DIR`,
/// else `pipeline_cache_dir` of the title's settings file (read here, before
/// the title starts), else the cache's `pipelines`. A folder asked for that
/// is inside the source tree or cannot be made is said once, and the
/// cache's is used.
fn pipelines_dir(cfg: &wool_core::Config, settings: &Path) -> Result<std::path::PathBuf> {
    use wool_core::config::{PipelinesFrom, cache_dir_at, pipelines_override};
    let setting = wool_hle::settings::layer_value(settings, "pipeline_cache_dir");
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

/// The console the title sees: the command line's, else the one chosen in
/// the settings menu (kept beside the settings file, `Some(true)` for the
/// Series S), else the Series S. The Series X is the player's own choice.
fn pick_console(given: Option<Console>, chosen: Option<bool>) -> Console {
    given.unwrap_or(match chosen {
        Some(false) => Console::SeriesX,
        _ => Console::SeriesS,
    })
}

#[cfg(test)]
mod console_tests {
    use super::{Console, pick_console};

    #[test]
    fn nothing_chosen_plays_as_the_series_s() {
        assert!(pick_console(None, None) == Console::SeriesS);
    }

    #[test]
    fn a_choice_wins_and_the_command_line_wins_over_the_menu() {
        assert!(pick_console(None, Some(false)) == Console::SeriesX);
        assert!(pick_console(None, Some(true)) == Console::SeriesS);
        assert!(pick_console(Some(Console::SeriesX), None) == Console::SeriesX);
        assert!(pick_console(Some(Console::SeriesX), Some(true)) == Console::SeriesX);
        assert!(pick_console(Some(Console::SeriesS), Some(false)) == Console::SeriesS);
    }
}

fn keep_graphics_pipelines(env: Option<&std::ffi::OsStr>, setting: Option<&str>) -> bool {
    env.map_or(setting == Some("on"), |value| value == "1")
}

#[cfg(test)]
mod pipeline_residency_tests {
    use super::keep_graphics_pipelines;
    use std::ffi::OsStr;

    #[test]
    fn residency_is_opt_in_and_environment_overrides_the_settings_file() {
        assert!(!keep_graphics_pipelines(None, None));
        assert!(!keep_graphics_pipelines(None, Some("default")));
        assert!(!keep_graphics_pipelines(None, Some("off")));
        assert!(keep_graphics_pipelines(None, Some("on")));
        assert!(keep_graphics_pipelines(Some(OsStr::new("1")), Some("off")));
        assert!(!keep_graphics_pipelines(Some(OsStr::new("0")), Some("on")));
        assert!(!keep_graphics_pipelines(Some(OsStr::new("invalid")), Some("on")));
    }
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

/// Unless `WOOL_UPSCALER=off` (or `0`): the title's FidelityFX upscaler is answered
/// by DLSS, FSR or DittoSR (`wool_gpu::dlss`, `wool_gpu::fsr`): the four
/// FidelityFX imports go to the layer and the title's upscaler pick is
/// detoured to the FidelityFX path. Everything is checked first (the build's
/// hooks, the imports, NGX, AMD's runtime and DittoSR's on the host device);
/// each one missing is said, and with none the title is left as it is.
fn dlss(hash: &str, image: &wool_loader::LoadedImage) -> Result<()> {
    use wool_hle::dlss;
    const DLL: &str = "amd_fidelityfx_loader_xbox";
    let mode = wool_game::hooks::hooks(hash).and_then(|h| h.upscaler_mode);
    if !dlss::wanted() {
        if let Some(mode) = mode {
            crate::hooks::upscaler_mode_pick_only(image.base(), &mode);
        }
        return Ok(());
    }
    let not_used = |why: &str| {
        println!("dlss           not used: {why}");
        dlss::not_used(why);
        if let Some(mode) = mode {
            crate::hooks::upscaler_mode_pick_only(image.base(), &mode);
        }
    };
    let Some(mode) = mode else {
        println!("dlss           not used: no hooks for this build (the upscaler's pick)");
        dlss::not_used("no hooks for this build (the upscaler's pick)");
        return Ok(());
    };
    let imports = [
        ("ffxCreateContext", dlss::create_context as *const () as usize),
        ("ffxDestroyContext", dlss::destroy_context as *const () as usize),
        ("ffxDispatch", dlss::dispatch as *const () as usize),
        ("ffxQuery", dlss::query as *const () as usize),
    ];
    if let Some((missing, _)) = imports.iter().find(|(symbol, _)| image.bound_import(DLL, symbol).is_none()) {
        not_used(&format!("no import {missing}"));
        return Ok(());
    }
    // Each upscaler readied by itself: one missing leaves the other.
    let mut ready = false;
    let (amd, ditto) = (wool_hle::ffx::Library::Amd, wool_hle::ffx::Library::Ditto);
    for (upscaler, name, prepared) in [
        (dlss::DLSS, "DLSS", dlss::prepare()),
        (dlss::FSR, "FSR", wool_hle::fsr::prepare(amd)),
        (dlss::DITTO, "DittoSR", wool_hle::fsr::prepare(ditto)),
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
        not_used("neither DLSS, FSR nor DittoSR is there");
        return Ok(());
    }
    // The imports first: only the FidelityFX path calls them, and it is not
    // taken until the pick is detoured. The console's FidelityFX code is
    // never called.
    for (symbol, entry) in imports {
        image.hook_import(DLL, symbol, entry)?;
        tracing::debug!("hook: {symbol} (WOOL_UPSCALER)");
    }
    if crate::hooks::upscaler_mode(image.base(), &mode) {
        // Frame generation goes by the upscaler dispatch's inputs.
        crate::hooks::camera_source(hash, image.base());
        // Each generator's answer: NGX's where DLSS's prepare made it
        // ready, AMD's where its runtime loads (`wool_hle::ffx::prepare`).
        for line in wool_hle::dlssfg::prepare() {
            println!("dlss           {line}");
        }
    }
    Ok(())
}

/// The debugging aids (README): scheduled stack dumps.
#[cfg(feature = "diagnostics")]
fn diagnostics() {
    wool_loader::dump_stacks_on_schedule();
    wool_hle::modules::audio::timing_probe();
}

/// A code address as `title+rva` within the title's image, else as
/// `module+rva` or bare (`wool_loader::locate`): the title's image is mapped
/// by us, so the system does not name it.
fn code_place(address: usize) -> String {
    if let Some(base) = wool_hle::runtime::main_image()
        && let Some(rva) = address.checked_sub(base)
        && rva < wool_hle::runtime::image_size(base)
    {
        return format!("title+{rva:#x}");
    }
    wool_loader::locate(address)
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
                // As at startup: Bink imports of DLLs loaded later too.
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

/// The prompt style `WOOL_PROMPTS=auto` picks, once at start: key caps when
/// mouse & keyboard is asked for (`WOOL_CONTROLS=mnk`) or no controller is
/// connected, PlayStation symbols for a DualSense/DS4, else the stock Xbox
/// prompts (`None`).
fn auto_prompt_style() -> Option<wool_game::prompts::Style> {
    use wool_hle::modules::gameinput::{self, mouse::ControlsMode};
    let mode = gameinput::mouse::controls_mode();
    let style = pick_prompt_style(
        mode,
        gameinput::playstation_pad_present,
        gameinput::xinput_pad_present,
    );
    tracing::info!(
        controls = match mode {
            ControlsMode::Mnk => "mnk",
            ControlsMode::Pad => "pad",
            ControlsMode::Auto => "auto",
        },
        style = match style {
            Some(wool_game::prompts::Style::KeyCaps) => "key caps",
            Some(wool_game::prompts::Style::PlayStation) => "PlayStation",
            None => "Xbox",
        },
        "prompts: WOOL_PROMPTS=auto picked the button style"
    );
    style
}

/// [`auto_prompt_style`]'s choice; the pad checks are asked only when needed
/// (an empty XInput slot is slow to answer).
fn pick_prompt_style(
    mode: wool_hle::modules::gameinput::mouse::ControlsMode,
    playstation_pad: impl FnOnce() -> bool,
    xinput_pad: impl FnOnce() -> bool,
) -> Option<wool_game::prompts::Style> {
    use wool_game::prompts::Style;
    use wool_hle::modules::gameinput::mouse::ControlsMode;
    if mode == ControlsMode::Mnk {
        Some(Style::KeyCaps)
    } else if playstation_pad() {
        Some(Style::PlayStation)
    } else if mode == ControlsMode::Pad || xinput_pad() {
        None
    } else {
        Some(Style::KeyCaps)
    }
}

#[cfg(test)]
mod prompt_style_tests {
    use super::pick_prompt_style;
    use wool_game::prompts::Style;
    use wool_hle::modules::gameinput::mouse::ControlsMode;

    #[test]
    fn mouse_and_keyboard_asked_for_shows_key_caps_even_with_pads() {
        assert_eq!(pick_prompt_style(ControlsMode::Mnk, || true, || true), Some(Style::KeyCaps));
    }

    #[test]
    fn playstation_pad_shows_playstation_symbols() {
        assert_eq!(pick_prompt_style(ControlsMode::Auto, || true, || false), Some(Style::PlayStation));
        assert_eq!(pick_prompt_style(ControlsMode::Pad, || true, || false), Some(Style::PlayStation));
    }

    #[test]
    fn xbox_pad_or_pad_mode_keeps_xbox_prompts() {
        assert_eq!(pick_prompt_style(ControlsMode::Auto, || false, || true), None);
        assert_eq!(pick_prompt_style(ControlsMode::Pad, || false, || false), None);
    }

    #[test]
    fn no_controller_shows_key_caps() {
        assert_eq!(pick_prompt_style(ControlsMode::Auto, || false, || false), Some(Style::KeyCaps));
    }

    #[test]
    fn mnk_never_asks_about_pads() {
        let style = pick_prompt_style(
            ControlsMode::Mnk,
            || panic!("PlayStation check asked"),
            || panic!("XInput check asked"),
        );
        assert_eq!(style, Some(Style::KeyCaps));
    }
}

/// The start options chosen in the settings menu (its own file beside the
/// title's settings file, `wool_hle::settings`): each variable the
/// environment does not set is set from it, each budget the command line
/// does not give is taken from it. Also reads NVIDIA's shader heap for the
/// menu. Run before anything reads them (the advisor, the mods, the title).
pub fn menu_choices(exe: &Path, stream: Option<u64>, card: Option<u64>) -> (Option<u64>, Option<u64>) {
    #[cfg(windows)]
    wool_hle::settings::shader_heap_is(crate::nvprofile::query_heap_mb("wool.exe"));
    let Ok(cfg) = wool_core::Config::load() else { return (stream, card) };
    let title_dir = exe.parent().unwrap_or(Path::new("."));
    let manifest = std::fs::read_to_string(title_dir.join("MicrosoftGame.config")).unwrap_or_default();
    let title = wool_hle::runtime::Title::from_manifest(&manifest);
    let Ok(storage) = cfg.data_subdir(&format!("{:08X}/storage", title.id)) else { return (stream, card) };
    let settings = storage.with_file_name("settings.ini");
    let value = |key: &str| wool_hle::settings::menu_value(&settings, key);
    let vars: [(&str, &'static str, fn(&str) -> Option<&'static str>); 14] = [
        ("controls", "WOOL_CONTROLS", |v| match v {
            "mnk" => Some("mnk"),
            "pad" => Some("pad"),
            _ => None,
        }),
        ("prompts", "WOOL_PROMPTS", |v| match v {
            "xbox" => Some("xbox"),
            "playstation" => Some("playstation"),
            "keys" => Some("keys"),
            _ => None,
        }),
        ("ds_triggers", "WOOL_DS_TRIGGERS", |v| match v {
            "0" => Some("0"),
            "1" => Some("1"),
            _ => None,
        }),
        ("mfg_unlocker", "WOOL_MFG_UNLOCKER", |v| (v == "1").then_some("1")),
        ("fg_backend", "WOOL_FG_BACKEND", |v| (v == "streamline").then_some("streamline")),
        ("perf_overlay", "WOOL_PERF_OVERLAY", |v| match v {
            "fps" => Some("fps"),
            "mini" => Some("mini"),
            "1" | "medium" => Some("medium"),
            _ => None,
        }),
        ("advisor", "WOOL_NO_ADVISOR", |v| (v == "0").then_some("1")),
        ("record_priority", "WOOL_RECORD_PRIORITY", |v| (v == "0").then_some("0")),
        ("stretch", "WOOL_STRETCH", |v| (v == "1").then_some("1")),
        ("panel_corner", "WOOL_PANEL_CORNER", |v| match v {
            "top-right" => Some("top-right"),
            "bottom-left" => Some("bottom-left"),
            "bottom-right" => Some("bottom-right"),
            _ => None,
        }),
        ("panel_opacity", "WOOL_PANEL_OPACITY", |v| match v {
            "0" => Some("0"),
            "25" => Some("25"),
            "75" => Some("75"),
            "100" => Some("100"),
            _ => None,
        }),
        ("panel_small_detail", "WOOL_PANEL_SMALL_DETAIL", |v| (v == "0").then_some("0")),
        ("panel_scale", "WOOL_PANEL_SCALE", |v| match v {
            "50" => Some("50"),
            "60" => Some("60"),
            "70" => Some("70"),
            "80" => Some("80"),
            "90" => Some("90"),
            "110" => Some("110"),
            "120" => Some("120"),
            "130" => Some("130"),
            "140" => Some("140"),
            "150" => Some("150"),
            _ => None,
        }),
        ("panel_color", "WOOL_PANEL_COLOR", |v| match v {
            "plum" => Some("plum"),
            "graphite" => Some("graphite"),
            "navy" => Some("navy"),
            "petrol" => Some("petrol"),
            "forest" => Some("forest"),
            "wine" => Some("wine"),
            "violet" => Some("violet"),
            "brown" => Some("brown"),
            "midnight" => Some("midnight"),
            _ => None,
        }),
    ];
    for (key, var, to) in vars {
        if std::env::var_os(var).is_some() {
            continue;
        }
        if let Some(to) = value(key).as_deref().and_then(to) {
            // SAFETY: at the start, before any thread of ours reads the environment.
            unsafe { std::env::set_var(var, to) };
            wool_hle::settings::set_by_menu(var);
            println!("settings       menu: {var}={to}");
        }
    }
    // The window opens borderless unless the menu's file keeps it windowed
    // (the menu's row and Alt+Enter write it).
    if std::env::var_os("WOOL_DISPLAY_MODE").is_none() && std::env::var_os("DARNER_DISPLAY_MODE").is_none() {
        let to = if value("display_mode").as_deref() == Some("windowed") { "windowed" } else { "borderless" };
        // SAFETY: at the start, before any thread of ours reads the environment.
        unsafe { std::env::set_var("WOOL_DISPLAY_MODE", to) };
        wool_hle::settings::set_by_menu("WOOL_DISPLAY_MODE");
        println!("settings       menu: WOOL_DISPLAY_MODE={to}");
    }
    let budget = |key: &str| value(key).and_then(|v| crate::parse_budget_mb(&v).ok());
    (stream.or_else(|| budget("stream_budget")), card.or_else(|| budget("card_budget")))
}
/// `WOOL_TITLE_WATCHDOG=0`: the title's watchdog is told to quit. It ends
/// the process when its heartbeat has not changed for 30 one-second ticks,
/// by writing to address 0 (`+0x23cf683`, which reads as a crash); wool
/// feeds the heartbeat while a draw waits for its pipeline, but a stall
/// elsewhere (stream-in, a long driver call) still trips it. In
/// VIctory-NVIDIA every run on an RTX 5060 Laptop that ended at
/// `+0x23cf683` had stood 30 s with its frames stopped first. The flag is
/// set again every half second, as the title may clear it while it starts.
/// Off by default: with it a real hang stays a hang instead of ending.
fn quiet_title_watchdog(base: usize, hash: &blake3::Hash) {
    if !std::env::var("WOOL_TITLE_WATCHDOG").is_ok_and(|v| v.trim() == "0") {
        return;
    }
    let Some(flag) = wool_loader::watchdog_quit_flag(base, hash) else {
        eprintln!("WOOL_TITLE_WATCHDOG=0: the title's watchdog is not where it is in 1.0.2.1; left alone");
        return;
    };
    eprintln!("WOOL_TITLE_WATCHDOG=0: the title's 30 s watchdog is told to quit");
    let started = std::thread::Builder::new().name("wool-watchdog-off".to_owned()).spawn(move || loop {
        // SAFETY: a byte of the image's writable data (the flag the
        // watchdog reads), found by `watchdog_quit_flag`.
        let byte = unsafe { &*(flag as *const std::sync::atomic::AtomicU8) };
        byte.fetch_or(1, std::sync::atomic::Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(500));
    });
    if let Err(error) = started {
        eprintln!("WOOL_TITLE_WATCHDOG=0: the title's watchdog could not be told to quit: {error}");
    }
}

#[cfg(test)]
mod first_start_tests {
    use super::*;

    /// The process's pipelines folder, set once for the tests that need it
    /// (`wool_gpu`'s is one per process).
    fn cache() -> &'static Path {
        static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
        DIR.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("wool-first-start-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("pipelines")).unwrap();
            wool_hle::modules::d3d12x::use_shader_cache(dir.join("shaders"), dir.join("pipelines"));
            dir.join("pipelines")
        })
    }

    /// With no list, every container of the title's archives is handed to
    /// `prepare` to translate; a second start with the same archives reads
    /// none, and a changed archive is read again.
    #[test]
    fn with_no_list_the_archives_shaders_are_translated_once() {
        let pipelines = cache();
        let title = pipelines.parent().unwrap().join("title");
        std::fs::create_dir_all(&title).unwrap();
        // Two records as the title packs them: name, kind, sizes, raw deflate.
        let record = |name: &str, container: &[u8]| {
            let mut packed = vec![0u8; container.len() * 2 + 64];
            let config = zlib_rs::DeflateConfig { window_bits: -15, ..Default::default() };
            let (packed, _) = zlib_rs::compress_slice(&mut packed, container, config);
            let n = (packed.len() + 12) as u32;
            let mut out = vec![(name.len() + 1) as u8];
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&[0, 0x32]);
            out.extend_from_slice(&n.to_le_bytes());
            out.extend_from_slice(&0x000D_DCE7u32.to_le_bytes());
            out.extend_from_slice(&n.to_le_bytes());
            out.extend_from_slice(&(container.len() as u32).to_le_bytes());
            out.extend_from_slice(packed);
            out
        };
        let mut archive = b"RPF?........".to_vec();
        for (i, c) in [b"DXBC one".as_slice(), b"DXBC two", b"DXBC one"].iter().enumerate() {
            archive.extend(record(&format!("PS_t{i}_Wrapped"), c));
        }
        std::fs::write(title.join("Shaders.rpf"), &archive).unwrap();
        let found = shaders_from_files(&title).unwrap();
        assert_eq!(found, [b"DXBC one".to_vec(), b"DXBC two".to_vec()], "each distinct container once");
        assert!(shaders_from_files(&title).unwrap().is_empty(), "the same archives are not read again");
        archive.extend(record("PS_t3_Wrapped", b"DXBC three"));
        std::fs::write(title.join("Shaders.rpf"), &archive).unwrap();
        assert_eq!(shaders_from_files(&title).unwrap().len(), 3, "a changed archive is read again");
    }

    /// Writes the first start's list from a run's pipelines folder
    /// (`WOOL_SHIP_FROM`, read only) into `WOOL_SHIP_TO`, as
    /// `wool first-start-list` does, and says what it holds.
    #[test]
    #[ignore = "writes the shipped list from a run's cache: WOOL_SHIP_FROM, WOOL_SHIP_TO"]
    fn the_first_start_list_is_written_from_a_runs_cache() {
        let (Some(from), Some(to)) = (std::env::var_os("WOOL_SHIP_FROM"), std::env::var_os("WOOL_SHIP_TO")) else { return };
        let what = wool_hle::modules::d3d12x::ship_list(Path::new(&from), Path::new(&to)).unwrap();
        eprintln!("{what}");
    }

    /// The real thing, read only: a copy of a run's list (`WOOL_FIRST_START_LIST`,
    /// a `created-pipelines.bin`) in an empty cache, and the title's folder
    /// (`WOOL_FIRST_START_TITLE`): the shaders the list names are found in the
    /// title's archives and stored, and a second start reads nothing.
    #[test]
    #[ignore = "needs a run's list and the title's files; run alone"]
    fn the_titles_files_fill_the_store_for_its_list() {
        let (Some(list), Some(title)) =
            (std::env::var_os("WOOL_FIRST_START_LIST"), std::env::var_os("WOOL_FIRST_START_TITLE"))
        else {
            return;
        };
        let pipelines = cache();
        std::fs::copy(&list, pipelines.join("created-pipelines.bin")).unwrap();
        let (listed, missing) = wool_hle::modules::d3d12x::listed_shaders().unwrap();
        eprintln!("listed {} shaders, the store lacks {}", listed.len(), missing.len());
        let began = std::time::Instant::now();
        assert!(shaders_from_files(Path::new(&title)).unwrap().is_empty(), "with a list nothing is left to translate alone");
        let (_, still) = wool_hle::modules::d3d12x::listed_shaders().unwrap();
        eprintln!("read in {} ms; the store still lacks {}", began.elapsed().as_millis(), still.len());
        assert!(still.len() * 100 < listed.len(), "nearly all found");
        let again = std::time::Instant::now();
        assert!(shaders_from_files(Path::new(&title)).unwrap().is_empty());
        eprintln!("a second start: {} ms", again.elapsed().as_millis());
        let _ = std::fs::remove_dir_all(pipelines.parent().unwrap());
    }
}
