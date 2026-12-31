//! Windows' own pieces: the folder and file pickers, opening a file or folder, the
//! window's round corners and icon, the local time.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

pub fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

/// Gives the window the executable's own icon (`wool.ico`, put in by
/// `build.rs`), large and small: the taskbar, Alt+Tab and the window's
/// corner show it.
pub fn set_icon(window: HWND) {
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON, SM_CXSMICON, SM_CYICON,
        SM_CYSMICON, SendMessageW, WM_SETICON,
    };
    // SAFETY: plain queries; the icon (resource 1) is the executable's own,
    // kept for the window's life.
    unsafe {
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else { return };
        for (which, cx, cy) in [(ICON_BIG, SM_CXICON, SM_CYICON), (ICON_SMALL, SM_CXSMICON, SM_CYSMICON)] {
            let id = PCWSTR(std::ptr::without_provenance(1));
            if let Ok(icon) = LoadImageW(Some(HINSTANCE(module.0)), id, IMAGE_ICON, GetSystemMetrics(cx), GetSystemMetrics(cy), LR_DEFAULTCOLOR) {
                SendMessageW(window, WM_SETICON, Some(WPARAM(which as usize)), Some(LPARAM(icon.0 as isize)));
            }
        }
    }
}

/// Asks Windows to round the borderless window's corners (Windows 11).
pub fn round_corners(window: HWND) {
    let pref = DWMWCP_ROUND;
    // SAFETY: `pref` lives through the call; its size is passed.
    unsafe {
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            size_of_val(&pref) as u32,
        );
    }
}

/// Windows' folder picker, over `owner`; `None` when cancelled.
pub fn pick_folder(owner: HWND, title: &str) -> Option<PathBuf> {
    // SAFETY: COM on this (the window's) thread; every interface is released
    // on drop and the path string is freed once read.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let _ = dialog.SetTitle(&HSTRING::from(title));
        dialog.Show(Some(owner)).ok()?;
        let item = dialog.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        path.map(PathBuf::from)
    }
}

/// Windows' file picker, over `owner`, for files like `pattern` (`*.zip;*.dll`),
/// which it calls `kinds`; none when cancelled.
pub fn pick_files(owner: HWND, title: &str, kinds: &str, pattern: &str) -> Vec<PathBuf> {
    let (kinds, pattern) = (HSTRING::from(kinds), HSTRING::from(pattern));
    let types = [COMDLG_FILTERSPEC { pszName: PCWSTR(kinds.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }];
    // SAFETY: as in `pick_folder`; the filter's strings live through the call.
    let picked = || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).ok()?;
        dialog.SetFileTypes(&types).ok()?;
        let _ = dialog.SetTitle(&HSTRING::from(title));
        dialog.Show(Some(owner)).ok()?;
        let items = dialog.GetResults().ok()?;
        let mut files = Vec::new();
        for i in 0..items.GetCount().ok()? {
            let name = items.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            files.extend(name.to_string().ok().map(PathBuf::from));
            CoTaskMemFree(Some(name.0 as *const _));
        }
        Some(files)
    };
    picked().unwrap_or_default()
}

/// Opens a file or folder with its usual program.
pub fn open(path: &Path) {
    let target = HSTRING::from(path.as_os_str());
    // SAFETY: the strings live through the call.
    unsafe {
        ShellExecuteW(None, w!("open"), &target, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// Shows a file in its folder.
pub fn reveal(file: &Path) {
    let args = HSTRING::from(format!("/select,\"{}\"", file.display()));
    // SAFETY: the strings live through the call.
    unsafe {
        ShellExecuteW(None, w!("open"), w!("explorer.exe"), &args, PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// Opens an `https://` address in the player's browser.
pub fn open_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    let target = HSTRING::from(url);
    // SAFETY: the strings live through the call.
    unsafe {
        ShellExecuteW(None, w!("open"), &target, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// `YYYYMMDD-HHMMSS`, local time, for log names.
pub fn stamp() -> String {
    // SAFETY: no arguments.
    let t = unsafe { GetLocalTime() };
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
