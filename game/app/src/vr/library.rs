//! The VR library as each system finds, loads and leaves it: `libgalaxyvr.so`, `galaxyvr.dll`
//! on Windows. All of `vr.rs` that differs between systems is here.

use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};

/// The library's file name.
const NAME: &str = if cfg!(windows) { "galaxyvr.dll" } else { "libgalaxyvr.so" };

/// Where the library is: `SB4_VR_LIB`, else beside the game's program.
pub fn path() -> PathBuf {
    if let Some(path) = std::env::var_os("SB4_VR_LIB") {
        return path.into();
    }
    std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(NAME))).unwrap_or_else(|| NAME.into())
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::ffi::CString;

    fn error() -> String {
        let e = unsafe { libc::dlerror() };
        if e.is_null() { "unknown error".into() } else { unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned() }
    }

    pub fn open(path: &Path) -> Result<usize, String> {
        let name = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
        let library = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if library.is_null() { Err(error()) } else { Ok(library as usize) }
    }

    pub fn symbol(library: usize, name: &CStr) -> *mut c_void {
        unsafe { libc::dlsym(library as *mut c_void, name.as_ptr()) }
    }

    pub fn end_process(code: i32) -> ! {
        unsafe { libc::_exit(code) }
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn GetProcAddress(library: *mut c_void, name: *const std::ffi::c_char) -> *mut c_void;
        fn GetCurrentProcess() -> *mut c_void;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
    }
    /// The library finds the ones it needs (`openxr_loader.dll`) in its own folder. For a whole
    /// path only.
    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 8;

    pub fn open(path: &Path) -> Result<usize, String> {
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let library = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
        if library.is_null() { Err(std::io::Error::last_os_error().to_string()) } else { Ok(library as usize) }
    }

    pub fn symbol(library: usize, name: &CStr) -> *mut c_void {
        unsafe { GetProcAddress(library as *mut c_void, name.as_ptr()) }
    }

    /// Without the libraries' own endings, which `ExitProcess` runs with the other threads
    /// already killed.
    pub fn end_process(code: i32) -> ! {
        unsafe { TerminateProcess(GetCurrentProcess(), code as u32) };
        std::process::abort()
    }
}

pub use system::{end_process, open, symbol};
