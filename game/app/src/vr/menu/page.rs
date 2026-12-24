//! The panel's page: the tabs under the logo, and the open tab's rows in the game's window,
//! made as its "Select an icon." one: a white sheet between two teal bands, the title in the
//! upper one and the button in the lower one.

use super::parts::{Kit, TAB_TEXT, TEXT, TITLE_TEXT, pressed};
use super::rows::{Get, Kind, Row, TABS, Tab};
use egui::{Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};
use sb4_look::ui::theme::{Face, Ink, Theme};
use sb4_look::ui::{Cx, NavInput, Sfx, Sounds, color};
use std::cell::{Cell, RefCell};

/// The page in points, drawn at twice that.
pub const SIZE: [f32; 2] = [1280.0, 720.0];

const fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect { min: pos2(left, top), max: pos2(right, bottom) }
}

// Everything at the left has the logo's middle as its own, and everything at the right the
// window's.
const PLATE: Rect = rect(4.0, 4.0, 1276.0, 716.0);
const LOGO: Rect = rect(49.0, 30.0, 349.0, 184.0);
const TABS_BOTTOM: f32 = 696.0;
const TAB_HEIGHT: f32 = 55.0;
const WINDOW: Rect = rect(394.0, 24.0, 1252.0, 696.0);
/// The window's white ring, and its two teal bands.
const RING: f32 = 8.0;
const BAND: f32 = 66.0;
const DEFAULTS: [f32; 2] = [200.0, 46.0];
const ROW: f32 = 44.0;
const ROW_STEP: f32 = 51.0;
const ROW_MARGIN: f32 = 40.0;
/// Under nine rows there is room for the tooltip, which covers none of them there.
const TIP_STRIP: f32 = 56.0;
const CONTROL_WIDTH: f32 = 420.0;
/// The laser rests on a row this long before its tooltip shows.
const TIP_AFTER: f64 = 0.4;
/// How strong a row is that does nothing as things are set.
const DIMMED: f32 = 0.45;

/// Where the settings are.
pub trait Store {
    fn get(&self, key: &str) -> f32;
    fn default(&self, key: &str) -> f32;
    fn set(&self, key: &str, value: f32);
}

pub struct Page {
    pub tab: usize,
    /// Rows still waiting for something are shown too.
    pub all: bool,
    /// There is a pack of HD textures.
    pub hd: bool,
    last_hovered: Option<Id>,
    /// The row the laser is on, and since when.
    on_row: Option<(&'static str, f64)>,
    /// Where each part is, in points.
    pub placed: RefCell<Vec<(String, Rect)>>,
}

impl Page {
    pub fn new(all: bool) -> Page {
        Page { tab: 0, all, hd: false, last_hovered: None, on_row: None, placed: RefCell::default() }
    }

    fn shows(&self, row: &Row) -> bool {
        self.all || (row.waits.is_none() && (self.hd || row.key != "hd_textures"))
    }

    pub fn tabs(&self) -> Vec<usize> {
        (0..TABS.len()).filter(|&t| TABS[t].rows.iter().any(|r| self.shows(r))).collect()
    }

    /// The tab called `name`, or the first there is.
    pub fn open(&mut self, name: &str) {
        let tabs = self.tabs();
        self.tab = tabs.iter().copied().find(|&t| TABS[t].name == name).unwrap_or(tabs[0]);
    }

    /// One frame. `scroll` is how far the stick moves the rows, in points. True when the laser
    /// came onto another control.
    pub fn draw(&mut self, ctx: &egui::Context, theme: &Theme, sounds: &dyn Sounds, time: f64, scroll: f32, store: &dyn Store) -> bool {
        // The look's own sizes are for a monitor at arm's length.
        let cx = Cx { theme, sounds, s: 1.2, time, nav: NavInput::default(), last_hovered: self.last_hovered, hovered: Cell::new(None) };
        let placed = std::mem::take(&mut self.placed);
        placed.borrow_mut().clear();
        let kit = Kit { cx: &cx, placed: &placed };
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            // The game's night blue behind it all: there is no picture under this panel.
            ui.painter().rect_filled(PLATE, 40.0, color::NIGHT_BOTTOM);
            theme.paint_logo_plain(ui.painter(), LOGO);
            kit.note("logo", LOGO);
            self.menu(ui, &kit);
            self.window(ui, &kit, scroll, store);
        });
        self.placed = placed;
        let hovered = cx.hovered.get();
        let entered = hovered.is_some() && hovered != self.last_hovered;
        self.last_hovered = hovered;
        entered
    }

    fn menu(&mut self, ui: &Ui, kit: &Kit) {
        // The gaps are those of all the tabs, so none moves when another comes.
        let gap = (TABS_BOTTOM - LOGO.bottom() - TAB_HEIGHT * TABS.len() as f32) / (TABS.len() + 1) as f32;
        for (i, t) in self.tabs().into_iter().enumerate() {
            let top = LOGO.bottom() + gap + (TAB_HEIGHT + gap) * i as f32;
            let place = Rect::from_min_size(pos2(LOGO.left(), top), vec2(LOGO.width(), TAB_HEIGHT));
            let name = TABS[t].name;
            kit.note(format!("tab {name}"), place);
            let id = Id::new(("panel_tab", t));
            let response = ui.interact(place, id, Sense::click());
            if response.hovered() {
                kit.cx.hover(id);
            }
            if pressed(ui, &response) && self.tab != t {
                self.tab = t;
                kit.cx.sfx(Sfx::Select);
            }
            if self.tab == t {
                kit.button(ui.painter(), place, name, TAB_TEXT, 1.0);
            } else {
                if response.hovered() {
                    ui.painter().rect_filled(place, place.height() * 0.5, color::NIGHT_TOP);
                }
                kit.text(ui.painter(), place, Align2::CENTER_CENTER, Face::Body, name, TAB_TEXT, Ink::plain(Color32::WHITE));
            }
        }
    }

    fn window(&mut self, ui: &mut Ui, kit: &Kit, scroll: f32, store: &dyn Store) {
        let tab = &TABS[self.tab];
        kit.cx.theme.game_box(ui.painter(), WINDOW, kit.cx.panel_style());
        let inside = WINDOW.shrink(RING);
        let sheet = Rect::from_min_max(inside.min + vec2(0.0, BAND), inside.max - vec2(0.0, BAND));
        kit.cx.theme.fill_v(ui.painter(), sheet, color::PANEL_TOP, color::PANEL);
        let (upper, lower) = (Rect::from_min_max(inside.min, sheet.right_top()), Rect::from_min_max(sheet.left_bottom(), inside.max));
        for (name, rect) in [("window", WINDOW), ("sheet", sheet), ("upper band", upper), ("lower band", lower)] {
            kit.note(name, rect);
        }
        kit.text(ui.painter(), upper, Align2::CENTER_CENTER, Face::Title, tab.name, TITLE_TEXT, Ink::plain(Color32::WHITE));

        let place = Rect::from_center_size(lower.center(), DEFAULTS.into());
        kit.note("Defaults", place);
        let id = Id::new("panel_defaults");
        let response = ui.interact(place, id, Sense::click());
        if response.hovered() {
            kit.cx.hover(id);
        }
        if pressed(ui, &response) {
            self.reset(tab, store);
            kit.cx.sfx(Sfx::Select);
        }
        kit.button(ui.painter(), place, "Defaults", TEXT, if response.hovered() { 1.0 } else { 0.0 });
        self.rows(ui, kit, sheet, tab, scroll, store);
    }

    fn reset(&self, tab: &Tab, store: &dyn Store) {
        for row in tab.rows.iter().filter(|r| self.shows(r)) {
            for key in [Some(row.key), row.also].into_iter().flatten() {
                put(store, key, store.default(key));
            }
        }
    }

    fn rows(&mut self, ui: &mut Ui, kit: &Kit, sheet: Rect, tab: &'static Tab, scroll: f32, store: &dyn Store) {
        let get: &Get = &|key| store.get(key);
        let shown: Vec<&'static Row> = tab.rows.iter().filter(|r| self.shows(r)).collect();
        let mut tip = None;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(sheet), |ui| {
            let out = egui::ScrollArea::vertical()
                .id_salt(tab.name)
                .auto_shrink([false, false])
                .drag_to_scroll(false)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    let corner = ui.cursor().min;
                    let margin = ROW_STEP - ROW + 4.0;
                    for (i, row) in shown.iter().enumerate() {
                        let place = Rect::from_min_size(
                            pos2(sheet.left() + ROW_MARGIN, corner.y + margin + ROW_STEP * i as f32),
                            vec2(sheet.width() - 2.0 * ROW_MARGIN, ROW),
                        );
                        let used = row.used.is_none_or(|(used, _)| used(get));
                        let band = place.expand2(vec2(20.0, 3.5));
                        if ui.rect_contains_pointer(band) {
                            kit.band(ui.painter(), band);
                            tip = Some((*row, used));
                        }
                        ui.scope(|ui| {
                            if !used {
                                ui.multiply_opacity(DIMMED);
                            }
                            control(ui, kit, place, row, store);
                        });
                    }
                    let height = 2.0 * margin + ROW_STEP * shown.len() as f32 - (ROW_STEP - ROW);
                    ui.allocate_rect(Rect::from_min_size(corner, vec2(sheet.width(), height)), Sense::hover());
                });
            let most = (out.content_size.y - out.inner_rect.height()).max(0.0);
            if scroll != 0.0 && most > 0.0 {
                let mut state = out.state;
                state.offset.y = (state.offset.y - scroll).clamp(0.0, most);
                state.store(ui.ctx(), out.id);
            }
        });

        let time = kit.cx.time;
        let since = match (self.on_row, &tip) {
            (Some((key, since)), Some((row, ..))) if key == row.key => since,
            _ => time,
        };
        self.on_row = tip.as_ref().map(|(row, ..)| (row.key, since));
        // Not over a control being dragged or held.
        if let Some((row, used)) = tip
            && time - since >= TIP_AFTER
            && !ui.input(|i| i.pointer.any_down())
        {
            let text = match row.used {
                Some((_, why)) if !used => why.to_string(),
                _ => (row.tip)(get),
            };
            let strip = Rect::from_min_max(pos2(sheet.left(), sheet.bottom() - TIP_STRIP), sheet.max);
            kit.tooltip(ui, strip, &text);
        }
    }
}

fn control(ui: &Ui, kit: &Kit, place: Rect, row: &'static Row, store: &dyn Store) {
    let id = Id::new(row.key);
    let value = store.get(row.key);
    let plate = Rect::from_min_max(pos2(place.right() - CONTROL_WIDTH, place.top()), place.max);
    kit.note(format!("{} label", row.key), Rect::from_min_max(place.min, plate.left_bottom()));
    kit.text(ui.painter(), place, Align2::LEFT_CENTER, Face::Body, row.label, TEXT, Ink::plain(color::TEXT));
    let set = |value: f32| {
        for key in [Some(row.key), row.also].into_iter().flatten() {
            put(store, key, value);
        }
    };
    match row.kind {
        Kind::Switch => {
            if let Some(i) = kit.choices(ui, row.key, plate, id, &["Off", "On"], (value != 0.0) as usize, Some(place)) {
                set(i as f32);
            }
        }
        Kind::Choice(names) => {
            if let Some(i) = kit.choices(ui, row.key, plate, id, names, value.round() as usize, None) {
                set(i as f32);
            }
        }
        Kind::Stepper(min, max, step) => {
            let steps = kit.stepper(ui, row.key, plate, id, (value - min) / (max - min), &(row.text)(value));
            if steps != 0 {
                set(snapped(value + steps as f32 * step, min, max, step));
            }
        }
        Kind::Slider(min, max, step) => {
            let (steps, to) = kit.slider(ui, row.key, plate, id, (value - min) / (max - min), &(row.text)(value));
            if steps != 0 {
                set(snapped(value + steps as f32 * step, min, max, step));
            } else if let Some(t) = to {
                set(snapped(min + t * (max - min), min, max, step));
            }
        }
    }
}

fn put(store: &dyn Store, key: &str, value: f32) {
    if (store.get(key) - value).abs() > 1e-4 {
        store.set(key, value);
    }
}

fn snapped(value: f32, min: f32, max: f32, step: f32) -> f32 {
    ((value / step).round() * step).clamp(min, max)
}
