//! The folders of NVIDIA's and AMD's files, where the player's package has
//! them: `dlss` and `fsr` beside `wool.exe`. The engine reads them from
//! `WOOL_DLSS_PATH`, `WOOL_STREAMLINE_DIR` and `WOOL_FSR_PATH`, which the
//! launcher or the player may set; those not set are set here, before
//! anything reads one, where the folder holds the file.

use std::path::{Path, PathBuf};

/// Streamline's own files, without which the engine has no DLSS frame
/// generation, and its model.
const STREAMLINE: [&str; 6] =
    ["sl.interposer.dll", "sl.common.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll", "nvngx_dlssg.dll"];

/// Sets the folders not named, and returns what to say of them in the log.
pub fn find() -> Vec<String> {
    let Some(bin) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_owned)) else {
        return Vec::new();
    };
    let named = |key: &str| std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    let found = folders(&bin, named, |file| file.is_file());
    for (key, dir) in &found {
        // SAFETY: at the start of `main`, before any other thread runs.
        unsafe { std::env::set_var(key, dir) };
    }
    let mut lines: Vec<String> = found.iter().map(|(key, dir)| format!("{key}: {} (found beside wool.exe)", dir.display())).collect();
    let streamline = named("WOOL_STREAMLINE_DIR").unwrap_or_else(|| bin.join("streamline"));
    let dlss = named("WOOL_DLSS_PATH");
    let missing: Vec<&str> = STREAMLINE
        .into_iter()
        .filter(|file| !streamline.join(file).is_file())
        .filter(|file| *file != "nvngx_dlssg.dll" || !dlss.as_ref().is_some_and(|dir| dir.join(file).is_file()))
        .collect();
    lines.push(if missing.is_empty() {
        format!("DLSS frame generation: its files are in {}", streamline.display())
    } else {
        format!("DLSS frame generation: not there, {} lacks {}", streamline.display(), missing.join(", "))
    });
    lines
}

/// The folders to set, of those not `named`.
fn folders(
    bin: &Path,
    named: impl Fn(&str) -> Option<PathBuf>,
    has: impl Fn(&Path) -> bool,
) -> Vec<(&'static str, PathBuf)> {
    let (dlss, fsr) = (bin.join("dlss"), bin.join("fsr"));
    let mut out = Vec::new();
    let mut set = |key, dir: &Path, file: &str| {
        if named(key).is_none() && has(&dir.join(file)) {
            out.push((key, dir.to_owned()));
        }
    };
    set("WOOL_DLSS_PATH", &dlss, "nvngx_dlss.dll");
    // `streamline` beside the program is the engine's own place, first.
    if !has(&bin.join("streamline").join(STREAMLINE[0])) {
        set("WOOL_STREAMLINE_DIR", &dlss, STREAMLINE[0]);
    }
    for dir in [&fsr, &dlss] {
        if !has(&fsr.join(FSR)) || dir == &fsr {
            set("WOOL_FSR_PATH", dir, FSR);
        }
    }
    out
}

/// AMD's loader, which finds the effect libraries beside it.
const FSR: &str = "amd_fidelityfx_loader_dx12.dll";

#[cfg(test)]
mod tests {
    use super::*;

    fn found(files: &[&str], named: &[&str]) -> Vec<(&'static str, String)> {
        let bin = Path::new("bin");
        folders(
            bin,
            |key| named.contains(&key).then(|| PathBuf::from("named")),
            |file| files.iter().any(|f| file == bin.join(f)),
        )
        .into_iter()
        .map(|(key, dir)| (key, dir.file_name().unwrap().to_string_lossy().into_owned()))
        .collect()
    }

    #[test]
    fn the_packages_folders_are_found_and_named_ones_kept() {
        assert_eq!(found(&[], &[]), []);
        assert_eq!(found(&["dlss/nvngx_dlss.dll"], &[]), [("WOOL_DLSS_PATH", "dlss".to_owned())]);
        assert_eq!(found(&["dlss/nvngx_dlss.dll"], &["WOOL_DLSS_PATH"]), []);
        let all = ["dlss/nvngx_dlss.dll", "dlss/sl.interposer.dll", "fsr/amd_fidelityfx_loader_dx12.dll"];
        assert_eq!(
            found(&all, &[]),
            [
                ("WOOL_DLSS_PATH", "dlss".to_owned()),
                ("WOOL_STREAMLINE_DIR", "dlss".to_owned()),
                ("WOOL_FSR_PATH", "fsr".to_owned()),
            ]
        );
    }

    #[test]
    fn the_engines_own_streamline_folder_and_fsrs_own_come_first() {
        assert_eq!(found(&["dlss/sl.interposer.dll", "streamline/sl.interposer.dll"], &[]), []);
        let both = ["dlss/amd_fidelityfx_loader_dx12.dll", "fsr/amd_fidelityfx_loader_dx12.dll"];
        assert_eq!(found(&both, &[]), [("WOOL_FSR_PATH", "fsr".to_owned())]);
        assert_eq!(found(&both[..1], &[]), [("WOOL_FSR_PATH", "dlss".to_owned())]);
    }
}
