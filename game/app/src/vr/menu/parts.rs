//! The panel's own controls, from the same pieces of the game's art as the launcher's
//! (`sb4_look::ui::widgets`). They differ where a laser needs it: every control fills the same
//! plate, with its arrows in the same places, and acts at the press.

use egui::{Align2, Color32, Id, Painter, Rect, Response, Sense, Ui, pos2, vec2};
use sb4_look::ui::theme::{Face, Ink, Pic};
use sb4_look::ui::{Cx, Sfx, color, fade, mix};
use std::cell::RefCell;

/// Lettering in a row, and in a tab or the panel's button.
pub const TEXT: f32 = 26.0;
pub const TAB_TEXT: f32 = 32.0;
pub const TITLE_TEXT: f32 = 36.0;
pub const TIP_TEXT: f32 = 22.0;
/// The font's capitals and figures are this far below the middle of a line, in line heights.
const LOW: f32 = 0.034;
/// Held on an arrow: again after the first, then every so many seconds.
const REPEAT_AFTER: f64 = 0.45;
const REPEAT_EVERY: f64 = 0.13;
/// The room a slider keeps for its value.
const VALUE_WIDTH: f32 = 100.0;
const KNOB: f32 = 16.0;

/// What the parts share: the look, and where each part went (for scripted aims and measuring).
pub struct Kit<'a> {
    pub cx: &'a Cx<'a>,
    pub placed: &'a RefCell<Vec<(String, Rect)>>,
}

impl Kit<'_> {
    pub fn note(&self, name: impl Into<String>, rect: Rect) {
        self.placed.borrow_mut().push((name.into(), rect));
    }

    /// A line of text with its capitals in the middle of `rect`, from its left edge or centred.
    pub fn text(&self, painter: &Painter, rect: Rect, align: Align2, face: Face, text: &str, size: f32, ink: Ink) -> Rect {
        let at = align.pos_in_rect(&rect) - vec2(0.0, size * LOW);
        self.cx.theme.text_ink(painter, face, at, align, text, size, ink)
    }

    fn centred(&self, painter: &Painter, rect: Rect, text: &str, size: f32, colour: Color32) {
        self.text(painter, rect, Align2::CENTER_CENTER, Face::Body, text, size, Ink::plain(colour));
    }

    /// The game's white button, its label in the middle; with the cyan round it while `lit`.
    pub fn button(&self, painter: &Painter, rect: Rect, label: &str, size: f32, lit: f32) {
        if lit > 0.0 {
            let around = rect.expand(4.0);
            self.cx.theme.game_box(painter, around, self.cx.glow_style(around.height(), 0.85 * lit));
        }
        self.cx.theme.game_box(painter, rect, self.cx.menu_button_style(rect.height()));
        self.centred(painter, rect, label, size, if lit > 0.0 { color::TEXT } else { color::BUTTON_TEXT });
    }

    /// The plate every control is on.
    fn plate(&self, painter: &Painter, rect: Rect) {
        let corner = rect.height() * 0.5;
        // A dimmed plate would show its shadow through.
        if painter.opacity() == 1.0 {
            painter.rect_filled(rect.translate(vec2(0.0, 2.0)), corner, Color32::from_black_alpha(28));
        }
        painter.rect_filled(rect, corner, color::FIELD);
    }

    /// One of the choices on a plate: the chosen one is the game's white button, lit.
    fn choice(&self, painter: &Painter, cell: Rect, label: &str, on: bool, hot: bool) {
        if on {
            // A dimmed one would show its glow through.
            self.button(painter, cell.shrink(3.0), label, TEXT, if painter.opacity() == 1.0 { 1.0 } else { 0.0 });
        } else {
            self.centred(painter, cell, label, TEXT, if hot { color::TEXT } else { color::DIM });
        }
    }

    /// Choices side by side, over the whole plate in equal parts. Returns the one pressed.
    /// `row` as well as its part turns a switch.
    pub fn choices(&self, ui: &Ui, name: &str, rect: Rect, id: Id, labels: &[&str], chosen: usize, row: Option<Rect>) -> Option<usize> {
        self.plate(ui.painter(), rect);
        self.note(format!("{name} plate"), rect);
        let width = rect.width() / labels.len() as f32;
        let mut picked = None;
        let whole = row.map(|row| ui.interact(row, id, Sense::click()));
        if let Some(whole) = &whole {
            if whole.hovered() {
                self.cx.hover(id);
            }
            if pressed(ui, whole) {
                picked = Some((chosen + 1) % labels.len());
            }
            self.note(name, rect);
        }
        for (i, label) in labels.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(rect.left() + width * i as f32, rect.top()), vec2(width, rect.height()));
            let on = i == chosen;
            let mut hot = whole.as_ref().is_some_and(|w| w.hovered());
            if whole.is_none() {
                let response = ui.interact(cell, id.with(i), Sense::click());
                hot = response.hovered();
                if hot {
                    self.cx.hover(id.with(i));
                }
                if pressed(ui, &response) && !on {
                    picked = Some(i);
                }
            }
            self.note(format!("{name} {i}"), cell);
            self.choice(ui.painter(), cell, label, on, hot);
        }
        if picked.is_some() {
            self.cx.sfx(Sfx::Select);
        }
        picked
    }

    /// The plate with an arrow at each end: the steps they ask for, and the room between them.
    fn arrows(&self, ui: &Ui, name: &str, rect: Rect, id: Id, at: f32) -> (i32, Rect) {
        self.plate(ui.painter(), rect);
        self.note(format!("{name} plate"), rect);
        let side = vec2(rect.height(), rect.height());
        let minus = Rect::from_min_size(rect.min, side);
        let plus = Rect::from_min_size(pos2(rect.right() - side.x, rect.top()), side);
        self.note(format!("{name} -"), minus);
        self.note(format!("{name} +"), plus);
        let steps = self.arrow(ui, minus, id, -1, at > 0.0) + self.arrow(ui, plus, id, 1, at < 1.0);
        (steps, Rect::from_min_max(minus.right_top(), plus.left_bottom()))
    }

    fn arrow(&self, ui: &Ui, cell: Rect, id: Id, sign: i32, more: bool) -> i32 {
        let id = id.with(sign);
        let response = ui.interact(cell, id, Sense::click());
        let hot = more && response.hovered();
        if hot {
            self.cx.hover(id);
        }
        let down = response.is_pointer_button_down_on();
        let grow = if down { 0.88 } else if hot { 1.12 } else { 1.0 };
        let colour = if hot { color::SHINE } else { color::CHOSEN };
        let place = Rect::from_center_size(cell.center(), vec2(cell.width(), cell.height() * 0.58) * grow);
        self.cx.theme.pic(ui.painter(), Pic::Arrow, place, fade(colour, if more { 1.0 } else { 0.3 }), sign > 0);
        if !more {
            return 0;
        }
        if pressed(ui, &response) {
            ui.data_mut(|d| d.insert_temp(id, self.cx.time + REPEAT_AFTER));
            self.cx.sfx(Sfx::Select);
            return sign;
        }
        if down && hot && self.cx.time >= ui.data(|d| d.get_temp(id)).unwrap_or(f64::MAX) {
            ui.data_mut(|d| d.insert_temp(id, self.cx.time + REPEAT_EVERY));
            return sign;
        }
        0
    }

    /// - and + with the value between them. `at` is where it is in its range, 0 to 1.
    pub fn stepper(&self, ui: &Ui, name: &str, rect: Rect, id: Id, at: f32, text: &str) -> i32 {
        let (steps, _) = self.arrows(ui, name, rect, id, at);
        self.centred(ui.painter(), rect, text, TEXT, color::TEXT);
        steps
    }

    /// The same with a track and the game's star on it, the value at its right. Also returns
    /// where the star is dragged to, 0 to 1.
    pub fn slider(&self, ui: &Ui, name: &str, rect: Rect, id: Id, at: f32, text: &str) -> (i32, Option<f32>) {
        let (steps, room) = self.arrows(ui, name, rect, id, at);
        let value = Rect::from_min_max(pos2(room.right() - VALUE_WIDTH, room.top()), room.max);
        let track = Rect::from_min_max(room.min, pos2(value.left(), room.bottom()));
        let (x0, x1, y) = (track.left() + KNOB, track.right() - KNOB, track.center().y);
        self.note(format!("{name} track"), Rect::from_min_max(pos2(x0, y - 4.0), pos2(x1, y + 4.0)));
        self.note(format!("{name} value"), value);
        let response = ui.interact(track, id, Sense::click_and_drag());
        let dragged = response.is_pointer_button_down_on().then(|| response.interact_pointer_pos()).flatten();
        let hot = response.hovered() || dragged.is_some();
        if hot {
            self.cx.hover(id);
        }
        if response.drag_stopped() || response.clicked() {
            self.cx.sfx(Sfx::Select);
        }
        let bar = |to: f32, colour: Color32| {
            ui.painter().rect_filled(Rect::from_min_max(pos2(x0 - 4.0, y - 4.0), pos2(to + 4.0, y + 4.0)), 4.0, colour);
        };
        let x = x0 + (x1 - x0) * at.clamp(0.0, 1.0);
        bar(x1, color::FIELD_EDGE);
        bar(x, color::CHOSEN);
        let star = KNOB * if hot { 2.5 } else { 2.2 };
        self.cx.theme.pic(ui.painter(), Pic::PowerStar, Rect::from_center_size(pos2(x, y), vec2(star, star)), Color32::WHITE, false);
        self.centred(ui.painter(), value, text, TEXT, color::TEXT);
        (steps, dragged.map(|p| ((p.x - x0) / (x1 - x0)).clamp(0.0, 1.0)))
    }

    /// The light band under the row the laser is on.
    pub fn band(&self, painter: &Painter, rect: Rect) {
        painter.rect_filled(rect, rect.height() * 0.5, mix(color::PANEL_TOP, color::FIELD_HOT, 0.7));
    }

    /// One sentence, in the middle of `strip`.
    pub fn tooltip(&self, ui: &Ui, strip: Rect, text: &str) {
        let width = self.cx.theme.measure(Face::Body, text, TIP_TEXT) + 48.0;
        let rect = Rect::from_center_size(strip.center(), vec2(width, 40.0));
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("panel_tip")));
        // The night blue of the tabs: a white one is lost on the white sheet.
        painter.rect_filled(rect, 20.0, color::NIGHT_TOP);
        self.note("tooltip", rect);
        self.centred(&painter, rect, text, TIP_TEXT, Color32::WHITE);
    }
}

/// The press that began on this control this frame.
pub fn pressed(ui: &Ui, response: &Response) -> bool {
    response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed())
}
