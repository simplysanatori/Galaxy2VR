//! Setup.exe: Galaxy 2 VR on a Windows PC, from the download this is in and the player's own disc
//! image. The steps are those of `steam-frame/setup.sh`. Nothing is installed besides the game:
//! the compilers are in the download and are gone at the end, and no administrator is asked.
//!
//!   Setup.exe [disc image] [--untested-region] [--jobs N] [--keep] [--yes]
//!
//! Without a disc image it asks for one, or uses the game files that are there. `--keep` leaves
//! the build folder, `--yes` doesn't wait for Enter at the end.

#[cfg(windows)]
mod setup {
    use galaxy2vr_setup::*;
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::Instant;

    type Result<T> = std::result::Result<T, String>;

    /// MB each step needs on the drive, and MB of memory for one compiler (with some room).
    const MB_GAME: u64 = 1400;
    const MB_DISC: u64 = 1700;
    const MB_TOOLS: u64 = 1000;
    const MB_BUILD: u64 = 1400;
    const MB_JOB: u64 = 900;
    const MB_MIN: u64 = 2000;
    const TARGET: &str = "x86_64-pc-windows-gnu";

    struct Setup {
        here: PathBuf,
        data: PathBuf,
        work: PathBuf,
        /// `kit.txt`: `name=value` lines.
        kit: String,
        fingerprint: String,
        untested: bool,
        jobs: Option<u64>,
        keep: bool,
    }

    /// The build folder. GNU's linker can't open a path with letters like é in it, so for a user
    /// with such a name it's in the folder Windows has for all users. The game's own can have them.
    fn work() -> PathBuf {
        match std::env::var_os("ProgramData") {
            Some(shared) if !data().to_string_lossy().is_ascii() => PathBuf::from(shared).join("Galaxy2VR-setup"),
            _ => data().join("setup"),
        }
    }

    fn text(path: &Path, e: impl std::fmt::Display) -> String {
        format!("{}: {e}", path.display())
    }

    fn sum(path: &Path) -> Result<String> {
        let mut file = fs::File::open(path).map_err(|e| text(path, e))?;
        let mut hash = Sha256::new();
        std::io::copy(&mut file, &mut hash).map_err(|e| text(path, e))?;
        Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
    }

    fn remove(path: &Path) -> Result<()> {
        match fs::remove_dir_all(path) {
            Err(e) if path.exists() => Err(text(path, e)),
            _ => Ok(()),
        }
    }

    /// A `.tar.xz` into a folder, without the first `strip` parts of each name.
    fn unpack(archive: &Path, to: &Path, strip: usize) -> Result<()> {
        let file = fs::File::open(archive).map_err(|e| text(archive, e))?;
        let mut tar = tar::Archive::new(liblzma::read::XzDecoder::new_multi_decoder(BufReader::new(file)));
        for entry in tar.entries().map_err(|e| text(archive, e))? {
            let mut entry = entry.map_err(|e| text(archive, e))?;
            let name: PathBuf = entry.path().map_err(|e| text(archive, e))?.components().skip(strip).collect();
            // Names that would leave the folder aren't in these archives, which are checked by their sum.
            if name.as_os_str().is_empty() || name.starts_with("share/doc") || !name.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
                continue;
            }
            let at = to.join(name);
            if entry.header().entry_type().is_dir() {
                fs::create_dir_all(&at).map_err(|e| text(&at, e))?;
            } else if entry.header().entry_type().is_file() {
                fs::create_dir_all(at.parent().unwrap_or(to)).map_err(|e| text(&at, e))?;
                let mut out = fs::File::create(&at).map_err(|e| text(&at, e))?;
                std::io::copy(&mut entry, &mut out).map_err(|e| format!("{} (is the drive full?)", text(&at, e)))?;
            }
        }
        Ok(())
    }

    impl Setup {
        fn log(&self, line: &str) {
            if let Ok(mut log) = fs::OpenOptions::new().append(true).open(self.data.join("setup.log")) {
                let _ = writeln!(log, "{line}");
            }
        }
        fn say(&self, line: &str) {
            println!("{line}");
            self.log(line);
        }
        fn kit(&self, name: &str) -> &str {
            self.kit.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('=')).unwrap_or_default()
        }
        fn game(&self) -> PathBuf {
            self.data.join("game")
        }
        fn game_id(&self) -> Option<String> {
            Some(first_line(&self.game().join(".complete"))?.strip_prefix("game=")?.to_string())
        }
        fn sb4(&self) -> PathBuf {
            self.here.join("kit/bin/sb4.exe")
        }

        /// Runs a program with its words in the log. What it says comes back, or its last line.
        fn run(&self, command: &mut Command) -> Result<String> {
            let out = command.stdin(Stdio::null()).output().map_err(|e| format!("{} doesn't start: {e}", command.get_program().to_string_lossy()))?;
            let said = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            self.log(said.trim_end());
            if out.status.success() { Ok(said) } else { Err(said.trim_end().lines().last().unwrap_or("it said nothing").to_string()) }
        }

        // ---- step 1: the checks, before anything is written

        fn check_kit(&mut self) -> Result<()> {
            let damaged = |_| "the download is damaged or was changed. Download it and extract all of it again.".to_string();
            let kit = self.here.join("kit");
            let list = fs::read_to_string(kit.join("kit.sha256")).map_err(|_| damaged(String::new()))?;
            self.fingerprint = first_line(&kit.join("fingerprint")).unwrap_or_default();
            if sum(&kit.join("kit.sha256")).map_err(damaged)? != self.fingerprint {
                return Err(damaged(String::new()));
            }
            for line in list.lines() {
                let (want, name) = line.split_once("  ").ok_or_else(|| damaged(String::new()))?;
                if sum(&kit.join(name)).map_err(damaged)? != want {
                    return Err(damaged(String::new()));
                }
            }
            self.kit = fs::read_to_string(kit.join("kit.txt")).map_err(|_| damaged(String::new()))?;
            Ok(())
        }

        fn check_pc(&self) -> Result<()> {
            if !(std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("bmi2") && std::is_x86_feature_detected!("fma") && std::is_x86_feature_detected!("movbe")) {
                return Err("this PC's processor is too old. It needs AVX2 (Intel from 2013, AMD from 2017).".into());
            }
            // Windows lets nobody write to a program that runs.
            let game = app().join("sb4-game.exe");
            if game.exists() && fs::OpenOptions::new().write(true).open(&game).is_err() {
                return Err("the game is running. Quit it and run this again.".into());
            }
            Ok(())
        }

        fn region_ok(&self, id: &str, what: &str) -> Result<()> {
            match id {
                "SB4E01" => Ok(()),
                "SB4P01" | "SB4J01" | "SB4W01" if self.untested => {
                    self.say(&format!("{what} is {id}, a version I haven't tried. It may not work."));
                    Ok(())
                }
                "SB4P01" | "SB4J01" | "SB4W01" => Err(format!(
                    "{what} is {id}. I've only played the American version (SB4E01) in VR.\nThe others may build and may not work. To try anyway, start Setup.exe in a terminal with --untested-region."
                )),
                _ if id.starts_with("SB4") => Err(format!("{what} is {id}, a version this can't build. It needs the American one (SB4E01).")),
                _ => Err(format!("{what} is another game ({}), not Super Mario Galaxy 2.", if id.is_empty() { "no game ID" } else { id })),
            }
        }

        /// The version of the game on a disc image, and whether the image is encrypted.
        fn check_disc(&self, disc: &Path) -> Result<(String, bool)> {
            let info = self.run(Command::new(self.sb4()).arg("info").arg(disc)).map_err(|e| format!("that isn't a disc image I can read:\n{e}"))?;
            let id = info.lines().find_map(|line| line.strip_prefix("Game ID:")).unwrap_or_default().trim().to_string();
            self.region_ok(&id, "that disc")?;
            let readable = info.lines().any(|line| line.contains(" files in ") && line.contains(" folders"));
            self.say(&format!("    disc: {id}{}", if readable { "" } else { ", encrypted" }));
            Ok((id, !readable))
        }

        fn same_program(&self, game: &Path, id: &str) -> bool {
            let want = self.kit(&format!("dol.{id}"));
            !want.is_empty() && sum(&game.join("sys/main.dol")).is_ok_and(|have| have == want)
        }

        fn check_room(&self, disc: Option<bool>, build: bool) -> Result<u64> {
            let mut need = 300;
            if let Some(encrypted) = disc {
                need += MB_GAME + if encrypted { MB_DISC } else { 0 };
            }
            if build {
                need += if self.work.join("rust/.done").exists() { 0 } else { MB_TOOLS };
                need += if self.work.join("target").exists() { 0 } else { MB_BUILD };
            }
            let have = system::free_disk_mb(&self.data);
            if have < need {
                return Err(format!("not enough room on the drive of {}: this needs {need} MB free, and there's {have} MB.\nMost of it is free again at the end. The game files stay (1.3 GB).", self.data.display()));
            }
            let memory = system::free_memory_mb();
            if build && memory < MB_MIN {
                return Err(format!("not enough free memory: {memory} MB, and I need {MB_MIN} MB. Close other apps and run this again."));
            }
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
            Ok(self.jobs.unwrap_or(cores.min(memory / MB_JOB)).max(1))
        }

        // ---- step 2: the game files

        fn extract(&self, disc: &Path, id: &str, encrypted: bool) -> Result<()> {
            self.say("2/6 reading the game files from your disc image");
            let (out, converted) = (self.data.join("game.new"), self.work.join("disc.rvz"));
            remove(&out)?;
            let mut disc = disc.to_path_buf();
            if encrypted {
                self.say("    that image is encrypted, converting it first");
                let _ = fs::remove_file(&converted);
                self.run(Command::new(self.here.join("kit/bin/nodtool.exe")).args(["--no-color", "-L", "warn", "convert", "-c", "zstd:1"]).arg(&disc).arg(&converted))
                    .map_err(|e| format!("the disc image couldn't be converted. It may be damaged.\n{e}"))?;
                disc = converted.clone();
            }
            self.run(Command::new(self.sb4()).arg("extract").arg(&disc).arg("--out").arg(&out)).map_err(|e| format!("the disc image couldn't be read to the end. It may be damaged.\n{e}"))?;
            let _ = fs::remove_file(&converted);
            if !self.same_program(&out, id) {
                remove(&out)?;
                return Err("the game's program on that disc isn't the one that was sold (a mod, or another revision).\nI need an unchanged disc.".into());
            }
            fs::write(out.join(".complete"), format!("game={id}\n")).map_err(|e| text(&out, e))?;
            fs::rename(&out, self.game()).map_err(|e| text(&self.game(), e))
        }

        // ---- step 3: the compilers

        fn tools(&self) -> Result<()> {
            let (rust, done) = (self.work.join("rust"), self.work.join("rust/.done"));
            let list = fs::read_to_string(self.here.join("kit/downloads.txt")).map_err(|e| e.to_string())?;
            if fs::read_to_string(&done).is_ok_and(|have| have == list) {
                self.say("3/6 compilers: already there");
                return Ok(());
            }
            self.say("3/6 unpacking the compilers");
            remove(&rust)?;
            for line in list.lines() {
                let words: Vec<&str> = line.split_whitespace().collect();
                let [name, want, _, address] = words[..] else { continue };
                let archive = self.here.join("downloads").join(address.rsplit('/').next().unwrap_or_default());
                if !sum(&archive).is_ok_and(|have| have == want) {
                    return Err(format!("{name} in the download is missing or damaged. Download it and extract all of it again."));
                }
                // <package>/<component>/... : the components' folders make up one Rust.
                unpack(&archive, &rust, 2)?;
            }
            self.run(Command::new(rust.join("bin/rustc.exe")).arg("--version")).map_err(|e| format!("the compiler doesn't start here: {e}"))?;
            fs::write(&done, list).map_err(|e| text(&done, e))
        }

        // ---- step 4: the game's code, from its program

        fn generate(&self) -> Result<()> {
            self.say("4/6 turning the game's program into code");
            let (src, mark) = (self.work.join("src"), self.work.join("src.fingerprint"));
            if first_line(&mark).as_deref() != Some(&self.fingerprint) {
                remove(&src)?;
                remove(&self.work.join("target"))?;
                unpack(&self.here.join("kit/src.tar.xz"), &src, 1)?;
                // Two C libraries come ready-made, so that no C compiler is needed. Cargo wants the whole path.
                let config = src.join("game/.cargo/config.toml");
                let libs = src.join("libs").display().to_string().replace('\\', "/");
                let filled = fs::read_to_string(&config).map_err(|e| text(&config, e))?.replace("@LIBS@", &libs);
                fs::write(&config, filled).map_err(|e| text(&config, e))?;
                fs::write(&mark, &self.fingerprint).map_err(|e| text(&mark, e))?;
            }
            // Files that come out the same aren't written again, so a stopped build goes on.
            let mut sb4 = Command::new(self.sb4());
            self.run(sb4.current_dir(&src).arg("recompile").arg(self.game()).args(["--out", "game/code", "--config", "game/sb4.cfg"])).map_err(|e| format!("that didn't work: {e}"))?;
            Ok(())
        }

        // ---- step 5: compile and link

        fn build(&self, jobs: u64) -> Result<()> {
            self.say(&format!("5/6 building the game ({jobs} at once). This is the long one."));
            let rust = self.work.join("rust");
            let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
            let path = std::env::join_paths([self.here.join("kit/bin"), rust.join("bin"), rust.join("lib/rustlib").join(TARGET).join("bin/self-contained"), windows.join("System32")]).map_err(|e| e.to_string())?;
            let tmp = self.work.join("tmp");
            fs::create_dir_all(&tmp).map_err(|e| text(&tmp, e))?;
            // Nothing of this account's own Rust settings gets in.
            let mut cargo = Command::new(rust.join("bin/cargo.exe"));
            cargo.env_clear().env("SystemRoot", &windows).env("PATH", path).env("TEMP", &tmp).env("TMP", &tmp).env("USERPROFILE", &self.work);
            cargo.env("CARGO_HOME", self.work.join("cargo")).env("CARGO_TARGET_DIR", self.work.join("target")).env("CARGO_TERM_COLOR", "never");
            cargo.env("SB4_COMMIT", format!("kit {}", &self.fingerprint[..12.min(self.fingerprint.len())]));
            cargo.args(["build", "--release", "--locked", "--offline", "-j", &jobs.to_string(), "-p", "sb4-game"]);
            let mut child = cargo.current_dir(self.work.join("src/game")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("cargo doesn't start: {e}"))?;
            let (all, mut done, mut error) = (self.kit("crates").parse().unwrap_or(1).max(1), 0u64, None);
            print!("    0%");
            for line in BufReader::new(child.stderr.take().ok_or("cargo has no output")?).split(b'\n').map_while(std::result::Result::ok) {
                let line = String::from_utf8_lossy(&line);
                self.log(line.trim_end());
                if line.trim_start().starts_with("Compiling") {
                    done += 1;
                    print!("\r    {}%", (done * 100 / all).min(99));
                    let _ = std::io::stdout().flush();
                } else if line.starts_with("error") && error.is_none() {
                    error = Some(line.trim_end().to_string());
                }
            }
            let ended = child.wait().map_err(|e| e.to_string())?;
            println!();
            if !ended.success() {
                if system::free_disk_mb(&self.work) < 50 {
                    return Err("the drive is full. Make some room and run this again, it goes on from here.".into());
                }
                return Err(format!("the build stopped: {}\nThe whole story is in {}. Running this again goes on from here. If the PC ran out of memory, close other apps first.", error.unwrap_or_default(), self.data.join("setup.log").display()));
            }
            Ok(())
        }

        /// What the installed game was built from and with, checked against its program.
        fn record(&self, program: &Path, id: &str) -> Result<String> {
            Ok(format!("{}\n{id}\n{}\n", self.fingerprint, sum(program)?))
        }
        fn built(&self, id: &str) -> bool {
            let app = app();
            fs::read_to_string(app.join(GAME_RECORD)).is_ok_and(|have| self.record(&app.join("sb4-game.exe"), id).is_ok_and(|want| want == have))
        }

        // ---- step 6: put it in place

        fn install(&self, id: &str, new: bool) -> Result<String> {
            self.say("6/6 installing");
            let app = app();
            fs::create_dir_all(&app).map_err(|e| text(&app, e))?;
            // The game's record goes first and comes back last: a half-done install doesn't start.
            let record = app.join(GAME_RECORD);
            let _ = fs::remove_file(&record);
            for folder in ["kit/lib", "app"] {
                for file in fs::read_dir(self.here.join(folder)).map_err(|e| e.to_string())?.flatten() {
                    let to = app.join(file.file_name());
                    fs::copy(file.path(), &to).map_err(|e| text(&to, e))?;
                }
            }
            let game = app.join("sb4-game.exe");
            if new {
                fs::copy(self.work.join("target/release/sb4-game.exe"), &game).map_err(|e| text(&game, e))?;
            }
            let shaders = self.data.join("vr/spirv.bin");
            if !shaders.exists() && app.join("spirv.bin").exists() {
                let _ = fs::create_dir_all(self.data.join("vr"));
                let _ = fs::copy(app.join("spirv.bin"), &shaders);
            }
            let _ = fs::remove_file(app.join("spirv.bin"));
            fs::write(app.join(KIT_RECORD), &self.fingerprint).map_err(|e| e.to_string())?;
            fs::write(&record, self.record(&game, id)?).map_err(|e| text(&record, e))?;
            let (program, icon) = (app.join("Galaxy2VR.exe"), app.join("icon.ico"));
            let place = match system::add_shortcuts(&program, &icon) {
                Ok(()) => format!("{NAME} is on your desktop and in the Start menu."),
                Err(e) => format!("The shortcuts couldn't be made ({e}). Start {}", program.display()),
            };
            if let Err(e) = system::list_app(&program, &icon, self.kit("version")) {
                self.say(&format!("    Windows' list of apps couldn't be changed ({e})."));
            }
            Ok(place)
        }

        fn all(&mut self, disc: Option<PathBuf>) -> Result<()> {
            let started = Instant::now();
            println!("1/6 checking the download, this PC and the disc");
            self.check_kit()?;
            self.check_pc()?;
            fs::create_dir_all(&self.data).map_err(|e| text(&self.data, e))?;
            fs::create_dir_all(&self.work).map_err(|e| text(&self.work, e))?;
            // One setup at a time: Windows keeps the file from a second one.
            let lock = fs::File::create(self.work.join("lock")).map_err(|e| e.to_string())?;
            lock.try_lock().map_err(|_| "setup is already running.".to_string())?;
            let _ = fs::write(self.data.join("setup.log"), "");
            self.log(&format!("{NAME} {}, kit {}", self.kit("version"), self.fingerprint));

            let have = if self.game().exists() { Some(self.game_id().filter(|id| self.same_program(&self.game(), id)).ok_or(format!("the game files in {} aren't complete, or have changed.\nMove that folder somewhere else and run this again with your disc image.", self.game().display()))?) } else { None };
            let disc = if disc.is_none() && have.is_none() {
                println!("    choose your disc image in the window that opened");
                Some(system::choose_disc().ok_or("no disc image was chosen.")?)
            } else {
                disc
            };
            let (id, encrypted) = match (&disc, &have) {
                (Some(disc), _) => self.check_disc(disc)?,
                (None, Some(id)) => (id.clone(), false),
                (None, None) => unreachable!(),
            };
            self.region_ok(&id, "that version")?;
            if have.as_ref().is_some_and(|have| *have != id) {
                return Err(format!("the game files in {} are another version. Move that folder somewhere else to change versions.", self.game().display()));
            }
            let new = !self.built(&id);
            let jobs = self.check_room(have.is_none().then_some(encrypted), new)?;

            match (&disc, &have) {
                (Some(disc), None) => self.extract(disc, &id, encrypted)?,
                _ => self.say("2/6 game files: already there"),
            }
            if new {
                self.tools()?;
                self.generate()?;
                self.build(jobs)?;
            } else {
                self.say("the game is already built with this download");
            }
            let place = self.install(&id, new)?;
            drop(lock);
            if !self.keep {
                remove(&self.work)?;
            }
            let took = started.elapsed().as_secs();
            self.say(&format!("done in {} min {} s. {place}", took / 60, took % 60));
            println!("You can delete this folder and the download.");
            Ok(())
        }
    }

    pub fn main() -> i32 {
        let mut setup = Setup {
            here: std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf())).unwrap_or_default(),
            data: data(),
            work: work(),
            kit: String::new(),
            fingerprint: String::new(),
            untested: false,
            jobs: None,
            keep: false,
        };
        let (mut disc, mut wait, mut wrong) = (None, true, None);
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--untested-region") => setup.untested = true,
                Some("--keep") => setup.keep = true,
                Some("--yes") => wait = false,
                Some("--jobs") => match args.next().and_then(|n| n.to_str()?.parse().ok()) {
                    Some(n) => setup.jobs = Some(n),
                    None => wrong = Some("--jobs needs a number".to_string()),
                },
                Some(other) if other.starts_with("--") => wrong = Some(format!("I don't know the option {other}.")),
                _ => disc = std::path::absolute(&arg).ok(),
            }
        }
        println!("{NAME} setup\n");
        let result = wrong.map_or_else(|| setup.all(disc), Err);
        if let Err(e) = &result {
            setup.say(&format!("\nstopped: {e}"));
        }
        if wait {
            println!("\nPress Enter to close this window.");
            let _ = std::io::stdin().read(&mut [0]);
        }
        result.is_err() as i32
    }
}

fn main() {
    #[cfg(windows)]
    std::process::exit(setup::main());
}
