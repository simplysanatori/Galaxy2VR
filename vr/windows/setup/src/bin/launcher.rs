//! Galaxy2VR.exe, which the shortcuts start: runs the game in the headset, writes what it says to
//! `launch.log`, and puts a message on the screen when it can't start. `--uninstall` removes it.
#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    use galaxy2vr_setup::*;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let (data, app) = (data(), app());
    if std::env::args().nth(1).as_deref() == Some("--uninstall") {
        return uninstall();
    }
    let built = first_line(&app.join(GAME_RECORD));
    if built.is_none() || built != first_line(&app.join(KIT_RECORD)) {
        return system::error("The game and the installed version don't match. Run Setup.exe again.");
    }
    if !data.join("game/sys/main.dol").is_file() {
        return system::error("The game files are missing. Run Setup.exe with your disc image.");
    }
    let log = data.join("launch.log");
    let run = || -> std::io::Result<i32> {
        std::fs::create_dir_all(data.join("nand"))?;
        std::fs::create_dir_all(data.join("vr"))?;
        let settings = data.join("settings.toml");
        if !settings.exists() {
            std::fs::write(&settings, "")?;
        }
        let out = std::fs::File::create(&log)?;
        let mut game = Command::new(app.join("sb4-game.exe"));
        game.arg("--vr").arg("--disc").arg(data.join("game")).arg("--nand").arg(data.join("nand")).arg("--settings").arg(settings);
        game.args(std::env::args_os().skip(1)).current_dir(&data).creation_flags(CREATE_NO_WINDOW);
        game.stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out);
        Ok(game.status()?.code().unwrap_or(-1))
    };
    match run() {
        Ok(0) => {}
        Ok(code) => {
            let said = String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).into_owned();
            if let Some(why) = why_not(&said) {
                system::error(&format!("{why}\n\nWhat happened is in {}", log.display()));
            }
            std::process::exit(code);
        }
        Err(e) => system::error(&format!("The game can't be started: {e}")),
    }
}

/// The program goes, its shortcuts and its place in Windows' list of apps; the rest if asked.
#[cfg(windows)]
fn uninstall() {
    use galaxy2vr_setup::*;
    use std::os::windows::process::CommandExt;
    use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDYES, MB_ICONQUESTION, MB_YESNOCANCEL};
    let quiet = std::env::args().nth(2);
    let all = match quiet.as_deref() {
        Some("--all") => true,
        Some("--keep-data") => false,
        _ => match system::message("Remove Galaxy 2 VR.\n\nRemove your saves, settings and game files too?", MB_YESNOCANCEL | MB_ICONQUESTION) {
            IDCANCEL => return,
            answer => answer == IDYES,
        },
    };
    let (data, app) = (data(), app());
    // The game's program first: while it runs, it can't be removed.
    let game = app.join("sb4-game.exe");
    if game.exists() && std::fs::remove_file(&game).is_err() {
        return system::error("The game is running. Quit it and try again.");
    }
    for link in system::shortcuts() {
        let _ = std::fs::remove_file(link);
    }
    system::unlist_app();
    if all {
        for entry in std::fs::read_dir(&data).into_iter().flatten().flatten().filter(|entry| entry.path() != app) {
            let path = entry.path();
            let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        }
    }
    // This program is in the folder that goes, so Windows' own shell removes it a moment later.
    let folder = if all { data } else { app };
    let _ = std::process::Command::new("cmd")
        .raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", folder.display()))
        .current_dir(std::env::temp_dir())
        .creation_flags(0x0800_0000)
        .spawn();
}

#[cfg(not(windows))]
fn main() {}
