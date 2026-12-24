//! What Setup.exe and Galaxy2VR.exe share: the names, the folders, and what they ask of Windows.

use std::path::{Path, PathBuf};

pub const NAME: &str = "Galaxy 2 VR";
/// Made beside the game by setup: what the program was built from and with (`kit.fingerprint` is
/// the download's), so that a half-done update doesn't start.
pub const GAME_RECORD: &str = "game.fingerprint";
pub const KIT_RECORD: &str = "kit.fingerprint";

/// `%LOCALAPPDATA%\Galaxy2VR`: the program (`app`), the game files, saves, settings and logs.
pub fn data() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir());
    local.join("Galaxy2VR")
}

pub fn app() -> PathBuf {
    data().join("app")
}

/// The first line of a small text file.
pub fn first_line(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()?.lines().next().map(str::to_string)
}

/// What to say when the game ended before the headset had a picture, from what it printed.
pub fn why_not(log: &str) -> Option<&'static str> {
    if log.lines().any(|line| line.starts_with("XR session state")) {
        return None;
    }
    let missing = |line: &str| {
        line.contains("failed") && ["xrCreateInstance", "xrGetSystem", "xrEnumerateInstanceExtensionProperties"].iter().any(|call| line.contains(call))
    };
    Some(if log.lines().any(missing) {
        "No headset was found. Start SteamVR or your headset's app, then start the game again."
    } else {
        "The game stopped before it reached the headset."
    })
}

#[cfg(windows)]
pub mod system {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteTreeW, RegSetKeyValueW};
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW};
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW};
    use windows::core::{GUID, HSTRING, Interface, PCWSTR, PWSTR};

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Galaxy2VR";

    pub fn free_disk_mb(folder: &Path) -> u64 {
        let mut free = 0;
        match unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) } {
            Ok(()) => free / 1_048_576,
            Err(_) => u64::MAX,
        }
    }

    pub fn free_memory_mb() -> u64 {
        let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        match unsafe { GlobalMemoryStatusEx(&mut status) } {
            Ok(()) => status.ullAvailPhys / 1_048_576,
            Err(_) => 4096,
        }
    }

    pub fn message(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
        unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(super::NAME), style) }
    }

    pub fn error(text: &str) {
        message(text, MB_OK | MB_ICONERROR);
    }

    /// Windows' own window for choosing the disc image.
    pub fn choose_disc() -> Option<PathBuf> {
        let filter: Vec<u16> = "Disc images\0*.iso;*.wbfs;*.ciso;*.rvz;*.wia\0All files\0*.*\0\0".encode_utf16().collect();
        let title = HSTRING::from("Choose your Super Mario Galaxy 2 disc image");
        let mut name = vec![0u16; 4096];
        let mut ask = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(name.as_mut_ptr()),
            nMaxFile: name.len() as u32,
            lpstrTitle: PCWSTR(title.as_ptr()),
            Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        if !unsafe { GetOpenFileNameW(&mut ask) }.as_bool() {
            return None;
        }
        let end = name.iter().position(|&c| c == 0)?;
        Some(String::from_utf16(&name[..end]).ok()?.into())
    }

    fn known(folder: &GUID) -> Option<PathBuf> {
        unsafe {
            let path = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None).ok()?;
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            text.map(PathBuf::from)
        }
    }

    /// The shortcuts there are: on the desktop and in the Start menu.
    pub fn shortcuts() -> Vec<PathBuf> {
        [&FOLDERID_Desktop, &FOLDERID_Programs].into_iter().filter_map(known).map(|folder| folder.join(format!("{}.lnk", super::NAME))).collect()
    }

    pub fn add_shortcuts(program: &Path, icon: &Path) -> Result<(), String> {
        let make = || -> windows::core::Result<()> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.SetPath(&HSTRING::from(program))?;
                link.SetWorkingDirectory(&HSTRING::from(program.parent().unwrap_or(program)))?;
                link.SetIconLocation(&HSTRING::from(icon), 0)?;
                for at in shortcuts() {
                    link.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_path()), true)?;
                }
            }
            Ok(())
        };
        make().map_err(|e| e.to_string())
    }

    /// The entry in Windows' list of installed apps.
    pub fn list_app(program: &Path, icon: &Path, version: &str) -> Result<(), String> {
        let set = |name: &str, kind, bytes: &[u8]| {
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL), &HSTRING::from(name), kind, Some(bytes.as_ptr().cast()), bytes.len() as u32) }
                .ok()
                .map_err(|e| e.to_string())
        };
        let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        set("DisplayName", REG_SZ.0, &wide(super::NAME.as_ref()))?;
        set("DisplayVersion", REG_SZ.0, &wide(version.as_ref()))?;
        set("DisplayIcon", REG_SZ.0, &wide(icon.as_os_str()))?;
        set("UninstallString", REG_SZ.0, &wide(format!("\"{}\" --uninstall", program.display()).as_ref()))?;
        for name in ["NoModify", "NoRepair"] {
            set(name, REG_DWORD.0, &1u32.to_le_bytes())?;
        }
        Ok(())
    }

    pub fn unlist_app() {
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_the_game_stopped() {
        assert!(why_not("XR session state -> 1\nxrGetSystem failed: -35").is_none());
        assert!(why_not("fatal: xrCreateInstance(&ci, &a.instance) failed: -51").unwrap().starts_with("No headset"));
        assert!(why_not("error: no disc").unwrap().starts_with("The game stopped"));
    }
}
