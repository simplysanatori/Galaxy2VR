//! The settings panel beside the pause menu, in the launcher's look. The library says when it is
//! shown and what the laser does on it (`galaxy_vr_panel_wait`); egui draws it here, without a
//! window, and the triangles go back (`galaxy_vr_panel_mesh`). The settings are the library's,
//! by name; the changed ones are kept in the `headset` section of `settings.toml`.

mod page;
mod parts;
mod rows;

use page::{Page, SIZE, Store};
use sb4_audio::oneshot::OneShot;
use sb4_code::at;
use sb4_look::assets::{THEME_FILE_NAME, ThemeOverrides, load_menu};
use sb4_look::gamefiles::GameDir;
use sb4_look::ui::theme::{Theme, show_hd};
use sb4_runtime::Cpu;
use sb4_settings::{Region, Settings};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::ffi::{CStr, CString, c_char, c_int};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::Instant;

const HIDE_COUNTERS: &CStr = c"port_vr_hide_counters";
static HIDES_COUNTERS: LazyLock<Option<unsafe extern "C" fn() -> c_int>> = LazyLock::new(|| unsafe { super::function(HIDE_COUNTERS) });

/// The function tables of what "Counters" turns off: CoinCounter, MeterLayout, PlayerLeft,
/// StarCounter, SuddenDeathMeter, and Galaxy 2's CometMedalCounter.
const COUNTERS: [u32; 6] = [at(0x806f2038), at(0x806f5728), at(0x806f6320), at(0x806f7e50), at(0x806f8c80), at(0x806f20f8)];
const STAR_BIT_COUNTER: u32 = at(0x806f8270);

/// Whether `LayoutActor::draw(this)` is to draw nothing: a counter, while "Counters" is off.
pub fn hides_layout(c: &Cpu) -> bool {
    let this = c.r[3];
    let class = c.mem.r32(this);
    // The Star Bit counter stays beside a hungry Luma: it shows how many it still wants.
    let counter = COUNTERS.contains(&class) || class == STAR_BIT_COUNTER && c.mem.r32(this + 76) == 0;
    counter && super::playing() && HIDES_COUNTERS.is_some_and(|hides| unsafe { hides() } != 0)
}

/// Pixels to a point: the picture is 2560x1440.
const PIXELS: f32 = 2.0;
/// The panel is drawn at most this often, and this often while nothing happens on it.
const FRAME_MS: u64 = 15;
const IDLE_MS: c_int = 33;
/// A change is written this long after the last one, or when the panel goes.
const SAVE_AFTER: f64 = 3.0;
/// Points the rows move in a second with the stick held fully.
const SCROLL_SPEED: f32 = 900.0;

/// `GalaxyVrPanelInput` in `galaxy_vr.h`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Input {
    serial: u32,
    shown: c_int,
    pointer: c_int,
    x: f32,
    y: f32,
    click: c_int,
    clicks: u32,
    scroll: f32,
}

/// `GalaxyVrSetting`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Setting {
    value: f32,
    default: f32,
    min: f32,
    max: f32,
}

/// `GalaxyVrPanelVertex`.
#[repr(C)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    rgba: [u8; 4],
}

/// `GalaxyVrPanelBatch`.
#[repr(C)]
struct Batch {
    first: u32,
    count: u32,
    texture: u32,
    clip: [f32; 4],
}

/// `GalaxyVrPanelTexture`.
#[repr(C)]
struct Texture {
    texture: u32,
    whole: c_int,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    nearest: c_int,
    wrap: c_int,
    rgba: *const u8,
}

#[derive(Clone, Copy)]
struct Library {
    set_saved: unsafe extern "C" fn(*const c_char),
    get: unsafe extern "C" fn(*const c_char, *mut Setting) -> c_int,
    set: unsafe extern "C" fn(*const c_char, f32),
    take_changed: unsafe extern "C" fn(*mut c_char, usize) -> c_int,
    wait: unsafe extern "C" fn(u32, c_int, *mut Input),
    tick: unsafe extern "C" fn(),
    mesh: unsafe extern "C" fn(*const Vertex, usize, *const u32, usize, *const Batch, usize, *const Texture, usize),
}

impl Library {
    /// Each function has the type its declaration in `galaxy_vr.h` has.
    fn find() -> Option<Library> {
        unsafe {
            Some(Library {
                set_saved: super::function(c"galaxy_vr_settings_set_saved")?,
                get: super::function(c"galaxy_vr_setting_get")?,
                set: super::function(c"galaxy_vr_setting_set")?,
                take_changed: super::function(c"galaxy_vr_setting_take_changed")?,
                wait: super::function(c"galaxy_vr_panel_wait")?,
                tick: super::function(c"galaxy_vr_panel_tick")?,
                mesh: super::function(c"galaxy_vr_panel_mesh")?,
            })
        }
    }

    fn setting(&self, key: &str) -> Setting {
        let mut out = Setting::default();
        let name = CString::new(key).unwrap_or_default();
        if unsafe { (self.get)(name.as_ptr(), &mut out) } == 0 {
            eprintln!("[vr] the library has no setting {key}");
        }
        out
    }
}

/// The game's language is the launcher's setting, not the library's: its place in [`LANGUAGES`].
const LANGUAGE: &str = "language";

/// The languages of the version this is built from, in the order of [`Region::languages`].
const LANGUAGES: &[&str] = match sb4_code::GAME_ID.as_bytes()[3] {
    b'E' => &["English", "Français", "Español"],
    b'P' => &["English", "Français", "Deutsch", "Italiano", "Español"],
    b'J' => &["日本語"],
    _ => &["繁體中文"],
};

/// The settings as the page has them: the library's, and which were changed since the last save.
#[derive(Clone)]
struct Live {
    library: Library,
    language: Rc<Cell<f32>>,
    changed: Rc<RefCell<BTreeSet<String>>>,
    /// One was set since this was last looked at.
    set: Rc<Cell<bool>>,
}

impl Live {
    fn setting(&self, key: &str) -> Setting {
        if key == LANGUAGE {
            return Setting { value: self.language.get(), default: 0.0, min: 0.0, max: LANGUAGES.len() as f32 - 1.0 };
        }
        self.library.setting(key)
    }
}

impl Store for Live {
    fn get(&self, key: &str) -> f32 {
        self.setting(key).value
    }
    fn default(&self, key: &str) -> f32 {
        self.setting(key).default
    }
    fn set(&self, key: &str, value: f32) {
        if key == LANGUAGE {
            self.language.set(value);
        } else {
            let name = CString::new(key).unwrap_or_default();
            unsafe { (self.library.set)(name.as_ptr(), value) };
        }
        self.changed.borrow_mut().insert(key.to_string());
        self.set.set(true);
    }
}

/// The game's own menu sounds, over the game's.
struct GameSounds;

impl sb4_look::ui::Sounds for GameSounds {
    fn play(&self, sound: &sb4_look::assets::Sound, level: f32) {
        if let Some(out) = crate::SOUND.get() {
            out.play(OneShot { samples: sound.samples.clone(), rate: sound.rate, level });
        }
    }
}

/// Gives the library the saved settings and starts the panel's thread. Before [`super::run`].
pub fn start(file: &Path, files: PathBuf, hd_pack: Option<PathBuf>) {
    let Some(library) = Library::find() else { return };
    let saved = Settings::load_from(file).unwrap_or_default();
    unsafe { (library.set_saved)(CString::new(lines(&saved.headset)).unwrap_or_default().as_ptr()) };
    // Automatic shows as the language it stands for.
    let played = Region::from_game_id(sb4_code::GAME_ID).map_or("", |region| region.language(saved.play.language).label);
    let language = LANGUAGES.iter().position(|&l| l == played).unwrap_or(0) as f32;
    let file = file.to_path_buf();
    let made = std::thread::Builder::new().name("vr-settings-panel".into()).spawn(move || Panel::run(library, language, file, files, hd_pack));
    if let Err(e) = made {
        eprintln!("[vr] no settings panel: {e}");
    }
}

/// The saved settings as the library's loader reads them. The last two say that the pairs they
/// belong to are in today's meaning, not an old GalaxyFrame's.
fn lines(saved: &std::collections::BTreeMap<String, f64>) -> String {
    let mut text: String = saved.iter().map(|(key, value)| format!("{key} = {value}\n")).collect();
    text.push_str("vignette_scale = 2\nresolution_range = 1\n");
    text
}

/// Puts `changed` into the file's `headset` section, the language where the launcher has it; the rest of the file stays as it is. One
/// back at its default is taken out.
fn save(file: &Path, changed: &[(String, Setting)]) -> Result<(), String> {
    let mut settings = match Settings::load_from(file) {
        Ok(settings) => settings,
        Err(_) if !file.exists() => Settings::default(),
        Err(e) => return Err(e.to_string()),
    };
    for (key, setting) in changed {
        if key == LANGUAGE {
            let languages = Region::from_game_id(sb4_code::GAME_ID).map_or(&[][..], Region::languages);
            if let Some(&language) = languages.get(setting.value as usize) {
                settings.play.language = language;
            }
        } else if (setting.value - setting.default).abs() < 1e-4 {
            settings.headset.remove(key);
        } else {
            settings.headset.insert(key.clone(), (setting.value as f64 * 1e4).round() / 1e4);
        }
    }
    settings.save_to(file).map_err(|e| e.to_string())
}

struct Panel {
    live: Live,
    file: PathBuf,
    ctx: egui::Context,
    textures: egui::TexturesDelta,
    started: Instant,
    changed_at: f64,
}

impl Panel {
    fn run(library: Library, language: f32, file: PathBuf, files: PathBuf, hd_pack: Option<PathBuf>) {
        let mut panel = Panel {
            live: Live { library, language: Rc::new(Cell::new(language)), changed: Rc::default(), set: Rc::default() },
            ctx: egui::Context::default(),
            textures: egui::TexturesDelta::default(),
            started: Instant::now(),
            changed_at: 0.0,
            file,
        };
        // A laser is never still: a press that wanders on a control, or a long one, is a click.
        panel.ctx.options_mut(|o| {
            o.input_options.max_click_dist = 200.0;
            o.input_options.max_click_duration = 60.0;
        });
        // A first frame tells egui how big a picture may be, which the look asks.
        panel.frame(Vec::new(), |_| {});
        show_hd(hd_pack.is_some());
        let overrides = ThemeOverrides::load(&panel.file.with_file_name(THEME_FILE_NAME));
        let game = GameDir { sys: files.parent().map(|p| p.join("sys")), files };
        let assets = sb4_formats::hd::with_pack(hd_pack.as_deref(), || load_menu(&game, &overrides));
        let Some(theme) = Theme::from_assets(&panel.ctx, assets) else {
            eprintln!("[vr] no settings panel: its look could not be read from the game's files");
            return;
        };
        eprintln!("[vr] the settings panel's look is read ({:.1} s)", panel.started.elapsed().as_secs_f32());
        panel.work(&theme);
    }

    fn work(&mut self, theme: &Theme) {
        // Development aids: every row, a tab to start on, and where the controls are.
        let on = |name: &str| std::env::var_os(name).is_some_and(|v| v == "1");
        let mut page = Page::new(on("SB4_VR_PANEL_ALL"));
        page.hd = super::hd::found();
        let log = on("SB4_VR_PANEL_LOG");
        let mut logged = String::new();
        if log {
            for row in rows::TABS.iter().flat_map(|tab| tab.rows) {
                let of = self.live.setting(row.key);
                eprintln!("[vr] panel row {} = {}, default {}, {} to {}", row.key, of.value, of.default, of.min, of.max);
            }
        }
        let mut opened = false;
        let mut last = Input::default();
        let mut drawn_at = 0.0;
        loop {
            let mut input = Input::default();
            unsafe { (self.live.library.wait)(last.serial, if last.shown != 0 { IDLE_MS } else { 1000 }, &mut input) };
            let now = self.started.elapsed().as_secs_f64();
            self.take_changed(now);
            let closing = last.shown != 0 && input.shown == 0;
            if !self.live.changed.borrow().is_empty() && (closing || now - self.changed_at > SAVE_AFTER) {
                self.save();
            }
            if input.shown == 0 {
                last = input;
                continue;
            }
            if !opened {
                // On the tab of the way the game is shown.
                opened = true;
                let giant = self.live.get("giant_screen") != 0.0;
                page.open(&std::env::var("SB4_VR_PANEL_TAB").unwrap_or_else(|_| if giant { "Screen" } else { "Diorama" }.into()));
            }
            let events = events(&last, &input);
            let scroll = input.scroll * SCROLL_SPEED * (now - drawn_at).min(0.05) as f32;
            let mut entered = false;
            let live = self.live.clone();
            let shapes = self.frame(events, |ctx| entered = page.draw(ctx, theme, &GameSounds, now, scroll, &live));
            if self.live.set.take() {
                self.changed_at = now;
            }
            if entered {
                unsafe { (self.live.library.tick)() };
            }
            self.hand_over(shapes);
            drawn_at = now;
            last = seen(&last, &input);
            if log {
                let spots: String = page.placed.borrow().iter().map(|(what, r)| format!("[vr] panel part {what} | {:.2} {:.2} {:.2} {:.2}\n", r.left(), r.top(), r.right(), r.bottom())).collect();
                if spots != logged {
                    eprint!("{spots}");
                    logged = spots;
                }
            }
            let spent = (self.started.elapsed().as_secs_f64() - now) * 1000.0;
            std::thread::sleep(std::time::Duration::from_millis(FRAME_MS.saturating_sub(spent as u64)));
        }
    }

    /// The settings the library changed by itself (the diorama's height and size by the D-pad).
    fn take_changed(&mut self, now: f64) {
        let mut key = [0 as c_char; 64];
        while unsafe { (self.live.library.take_changed)(key.as_mut_ptr(), key.len()) } != 0 {
            let key = unsafe { CStr::from_ptr(key.as_ptr()) }.to_string_lossy().into_owned();
            self.live.changed.borrow_mut().insert(key);
            self.changed_at = now;
        }
    }

    fn save(&mut self) {
        let changed: Vec<(String, Setting)> = self.live.changed.borrow_mut().iter().map(|key| (key.clone(), self.live.setting(key))).collect();
        match save(&self.file, &changed) {
            Ok(()) => {
                let text: Vec<String> = changed.iter().map(|(key, s)| format!("{key} = {}", s.value)).collect();
                eprintln!("[vr] settings saved: {}", text.join(", "));
            }
            Err(e) => eprintln!("[vr] the settings were not saved: {e}"),
        }
        self.live.changed.borrow_mut().clear();
    }

    /// Runs egui once, keeping what it changed of its pictures.
    fn frame(&mut self, events: Vec<egui::Event>, ui: impl FnMut(&egui::Context)) -> Vec<egui::epaint::ClippedShape> {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SIZE[0], SIZE[1]))),
            max_texture_side: Some(4096),
            time: Some(self.started.elapsed().as_secs_f64()),
            focused: true,
            events,
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(PIXELS);
        let mut output = self.ctx.run(input, ui);
        self.textures.append(std::mem::take(&mut output.textures_delta));
        output.shapes
    }

    fn hand_over(&mut self, shapes: Vec<egui::epaint::ClippedShape>) {
        let (mut vertices, mut indices, mut batches) = (Vec::new(), Vec::<u32>::new(), Vec::new());
        for part in self.ctx.tessellate(shapes, PIXELS) {
            let egui::epaint::Primitive::Mesh(mesh) = part.primitive else { continue };
            let base = vertices.len() as u32;
            batches.push(Batch {
                first: indices.len() as u32,
                count: mesh.indices.len() as u32,
                texture: number(mesh.texture_id),
                clip: [part.clip_rect.left(), part.clip_rect.top(), part.clip_rect.right(), part.clip_rect.bottom()].map(|v| v * PIXELS),
            });
            indices.extend(mesh.indices.iter().map(|i| i + base));
            vertices.extend(mesh.vertices.iter().map(|v| Vertex { pos: [v.pos.x * PIXELS, v.pos.y * PIXELS], uv: [v.uv.x, v.uv.y], rgba: v.color.to_array() }));
        }
        let delta = std::mem::take(&mut self.textures);
        let bytes: Vec<Vec<u8>> = delta.set.iter().map(|(_, d)| pixels(&d.image)).collect();
        let mut textures: Vec<Texture> = delta
            .set
            .iter()
            .zip(&bytes)
            .map(|((id, d), bytes)| {
                let [x, y] = d.pos.unwrap_or([0, 0]).map(|v| v as c_int);
                let [width, height] = d.image.size().map(|v| v as c_int);
                Texture {
                    texture: number(*id),
                    whole: d.pos.is_none() as c_int,
                    x,
                    y,
                    width,
                    height,
                    nearest: (d.options.magnification == egui::TextureFilter::Nearest) as c_int,
                    wrap: match d.options.wrap_mode {
                        egui::TextureWrapMode::ClampToEdge => 0,
                        egui::TextureWrapMode::Repeat => 1,
                        egui::TextureWrapMode::MirroredRepeat => 2,
                    },
                    rgba: bytes.as_ptr(),
                }
            })
            .collect();
        textures.extend(delta.free.iter().map(|id| Texture { texture: number(*id), whole: 0, x: 0, y: 0, width: 0, height: 0, nearest: 0, wrap: 0, rgba: std::ptr::null() }));
        unsafe {
            (self.live.library.mesh)(vertices.as_ptr(), vertices.len(), indices.as_ptr(), indices.len(), batches.as_ptr(), batches.len(), textures.as_ptr(), textures.len());
        }
    }
}

fn number(id: egui::TextureId) -> u32 {
    match id {
        egui::TextureId::Managed(n) => n as u32,
        egui::TextureId::User(n) => n as u32 | 1 << 31,
    }
}

fn pixels(image: &egui::ImageData) -> Vec<u8> {
    match image {
        egui::ImageData::Color(image) => image.pixels.iter().flat_map(|p| p.to_array()).collect(),
        egui::ImageData::Font(font) => font.srgba_pixels(None).flat_map(|p| p.to_array()).collect(),
    }
}

/// What the panel has been told of `now`, for the next [`events`].
fn seen(last: &Input, now: &Input) -> Input {
    Input { click: (now.click != 0 || now.clicks != last.clicks) as c_int, ..*now }
}

/// What the laser did since `last`, as a mouse. A press already over is still a press: its
/// release comes with the next frame (see [`seen`]).
fn events(last: &Input, now: &Input) -> Vec<egui::Event> {
    let at = egui::pos2(now.x * SIZE[0], now.y * SIZE[1]);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
    let mut events = Vec::new();
    if now.pointer != 0 {
        events.push(egui::Event::PointerMoved(at));
    }
    if now.clicks != last.clicks {
        if last.click != 0 {
            events.push(button(false));
        }
        events.push(button(true));
    } else if last.click != 0 && now.click == 0 {
        events.push(button(false));
    }
    if now.pointer == 0 && last.pointer != 0 {
        events.push(egui::Event::PointerGone);
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb4_settings::Language;

    #[test]
    fn the_language_row_has_the_languages_of_the_version() {
        let region = Region::from_game_id(sb4_code::GAME_ID).unwrap();
        let labels: Vec<_> = region.languages().iter().map(|l| l.label()).collect();
        assert_eq!(LANGUAGES, if labels.is_empty() { vec![region.language(Language::English).label] } else { labels });
    }

    #[test]
    fn only_the_changed_settings_are_written_and_the_rest_stays() {
        let file = std::env::temp_dir().join(format!("sb4-vr-panel-{}.toml", std::process::id()));
        std::fs::write(&file, "[audio]\nmusic_volume = 0.25\n\n[headset]\nscreen_distance = 6.0\nshake_spin = 0.0\n").unwrap();
        let set = |value, default| Setting { value, default, min: 0.0, max: 10.0 };
        save(&file, &[("stereo_depth".into(), set(0.8, 1.75)), ("shake_spin".into(), set(1.0, 1.0)), (LANGUAGE.into(), set(2.0, 0.0)), ("refresh_rate".into(), set(90.0, 120.0))]).unwrap();
        // launch.sh reads this line itself, before the game runs.
        assert!(std::fs::read_to_string(&file).unwrap().split("[headset]").nth(1).unwrap().lines().any(|l| l == "refresh_rate = 90.0"));
        let read = Settings::load_from(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!((read.audio.music_volume, read.play.language), (0.25, Language::Spanish));
        assert_eq!(read.headset.into_iter().collect::<Vec<_>>(), [("refresh_rate".into(), 90.0), ("screen_distance".into(), 6.0), ("stereo_depth".into(), 0.8)]);
    }

    #[test]
    fn a_short_press_between_two_frames_is_still_a_press() {
        let last = Input { pointer: 1, x: 0.5, y: 0.5, ..Input::default() };
        let now = Input { clicks: 1, ..last };
        let presses = |last: &Input, now: &Input| -> Vec<bool> {
            let pressed = |e: egui::Event| if let egui::Event::PointerButton { pressed, .. } = e { Some(pressed) } else { None };
            events(last, now).into_iter().filter_map(pressed).collect()
        };
        assert_eq!(presses(&last, &now), [true]);
        let last = seen(&last, &now);
        assert_eq!(presses(&last, &now), [false]);
        assert_eq!(presses(&seen(&last, &now), &now), [false; 0]);
    }
}
