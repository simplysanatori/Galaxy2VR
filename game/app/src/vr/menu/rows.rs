//! The panel's rows: GalaxyFrame's tabs, names, order and ranges (its `vr_settings.cpp`).

/// Reads a setting by name.
pub type Get<'a> = dyn Fn(&str) -> f32 + 'a;

#[derive(Clone, Copy)]
pub enum Kind {
    Switch,
    /// Least, most and step.
    Stepper(f32, f32, f32),
    Slider(f32, f32, f32),
    /// The values are 0, 1, 2...
    Choice(&'static [&'static str]),
}

pub struct Row {
    pub key: &'static str,
    /// Set together with `key`.
    pub also: Option<&'static str>,
    pub label: &'static str,
    pub kind: Kind,
    pub text: fn(f32) -> String,
    pub tip: fn(&Get) -> String,
    /// The row does nothing while this is false; it is dimmed, can still be set, and its tooltip
    /// says why.
    pub used: Option<(fn(&Get) -> bool, &'static str)>,
    /// Nothing in the game follows the setting yet: the row is left out.
    pub waits: Option<&'static str>,
}

pub struct Tab {
    pub name: &'static str,
    pub rows: &'static [Row],
}

/// Refresh rate is the Frame's: a PC's headset keeps the rate its own software is set to.
const PC_RATE: Option<&str> = if cfg!(target_arch = "aarch64") { None } else { Some("the headset's own software sets it") };
const GIANT_ON: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("giant_screen") != 0.0, "Used while the big screen is on."));
const GIANT_OFF: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("giant_screen") == 0.0, "Used while the big screen is off."));
const STEREO_ON: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("stereo_screen") != 0.0, "Used while Stereoscopic 3D is on."));
const STICK_TURNS: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("smooth_turn") != 0.0, "Used while Smooth turning is on."));
const STICK_STEPS: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("smooth_turn") == 0.0, "Used while Smooth turning is off."));
const SHAKE_ON: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("shake_spin") != 0.0, "Used while Shake to spin is on."));
const COMFORT_ON: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("comfort_vignette") != 0.0, "Used while Comfort vignette is on."));
const TURNS_SMOOTH: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("gravity_turns") < 0.5, "Used while Planet turns is Smooth."));
const SHARPEN_ON: Option<(fn(&Get) -> bool, &str)> = Some((|get| get("sharpening") != 0.0, "Used while Sharpening is on."));

fn none(_: f32) -> String {
    String::new()
}
fn metres1(v: f32) -> String {
    format!("{v:.1} m")
}
fn metres2(v: f32) -> String {
    format!("{v:.2} m")
}
fn seconds(v: f32) -> String {
    format!("{v:.2} s")
}
fn seconds_or_off(v: f32) -> String {
    if v <= 0.0 { "Off".into() } else { seconds(v) }
}
fn tilt(v: f32) -> String {
    if v.abs() < 0.5 { "Off".into() } else { format!("{v:.0}°") }
}
fn degrees(v: f32) -> String {
    format!("{v:.0}°")
}
fn speed(v: f32) -> String {
    format!("{v:.0}°/s")
}
fn one(v: f32) -> String {
    format!("{v:.1}")
}
fn two(v: f32) -> String {
    format!("{v:.2}")
}
fn times(v: f32) -> String {
    format!("{v:.2} x")
}
fn percent(v: f32) -> String {
    format!("{:.0} %", v * 100.0)
}
fn hertz(v: f32) -> String {
    format!("{v:.0} Hz")
}
fn margin(v: f32) -> String {
    if v < 0.005 { "Off".into() } else { format!("+{:.0}%", v * 100.0) }
}

macro_rules! row {
    ($key:literal, $label:literal, $kind:expr, $text:expr, $tip:expr $(, $field:ident: $value:expr)*) => {
        Row { $($field: $value,)* ..Row { key: $key, also: None, label: $label, kind: $kind, text: $text, tip: $tip, used: None, waits: None } }
    };
}

use Kind::{Choice, Slider, Stepper, Switch};

pub const TABS: [Tab; 6] = [
    Tab {
        name: "Diorama",
        rows: &[
            row!("diorama_distance", "Distance", Slider(0.6, 4.0, 0.1), metres1, |_| "How far in front of you Mario stands.".into(), used: GIANT_OFF),
            row!("diorama_height", "Height", Stepper(0.0, 1.6, 0.05), metres2, |_| "How far below your eyes Mario stands.".into()),
            row!("diorama_tilt", "View tilt", Stepper(-20.0, 90.0, 5.0), tilt, |_| "Lifts the whole diorama, so you look ahead instead of down.".into(), used: GIANT_OFF),
            row!("diorama_scale", "World size", Stepper(0.5, 3.0, 0.1), one, |_| "How big the world is, 1.0 being the default.".into()),
            row!("follow_smoothing", "Follow smoothing", Stepper(0.0, 0.5, 0.02), seconds, |_| "How long the world takes to follow Mario.".into()),
            row!("cutaway", "See through scenery", Switch, none, |_| "Fades what stands between you and Mario.".into()),
            row!("turn_with_camera", "Turn with the camera", Switch, none, |_| "Turns the world with the game's camera.".into()),
            row!("diorama_counters", "Counters", Switch, none, |_| "Shows the counters while Mario stands still.".into(), used: GIANT_OFF),
        ],
    },
    Tab {
        name: "Screen",
        rows: &[
            row!("giant_screen", "Big screen", Switch, none, |_| "Shows the game on a big screen instead of the diorama.".into()),
            row!("screen_distance", "Screen distance", Slider(2.5, 10.0, 0.5), metres1, |_| "How far away the big screen is.".into(), used: GIANT_ON),
            row!("screen_tilt", "View tilt", Stepper(-20.0, 90.0, 5.0), tilt, |_| "Lifts the screen and this menu, for looking up or lying back.".into(), used: GIANT_ON),
            row!("stereo_screen", "Stereoscopic 3D", Switch, none, |_| "Shows each eye its own picture, so the screen has depth.".into()),
            row!("stereo_depth", "3D depth", Stepper(0.25, 3.0, 0.25), two, |_| "How far the world comes out of the screen.".into(), used: STEREO_ON),
            row!("stereo_far", "3D far depth", Stepper(0.5, 1.0, 0.05), two, |_| "How far behind the screen the sky is.".into(), used: STEREO_ON),
            row!("stereo_resolution", "3D resolution", Stepper(0.5, 1.0, 0.05), two, |_| "The resolution of each eye's picture, 1.00 being full.".into(), used: STEREO_ON),
        ],
    },
    Tab {
        name: "Cutscenes",
        rows: &[
            row!("diorama_transitions", "Diorama in flights", Switch, none, |_| "Launch Stars, pipes and arrivals stay in the diorama.".into(), used: GIANT_OFF),
            row!("cutscene_stars", "Power Stars", Switch, none, |_| "Stars appearing and returning stay in the diorama.".into(), used: GIANT_OFF),
            row!("cutscene_bosses", "Bosses and enemies", Switch, none, |_| "Introductions, hits and defeats stay in the diorama.".into(), used: GIANT_OFF),
            row!("cutscene_observatory", "Starship Mario", Switch, none, |_| "Scenes on Starship Mario stay in the diorama.".into(), used: GIANT_OFF),
            row!("cutscene_storybook", "Story scenes", Switch, none, |_| "The ending after 120 stars stays in the diorama.".into(), used: GIANT_OFF, waits: Some("only the ending after 120 stars follows it: the castle and the other ending are always on the screen")),
            row!("cutscene_friends", "Lumas and friends", Switch, none, |_| "Meetings, chases and talks stay in the diorama.".into(), used: GIANT_OFF),
            row!("cutscene_mario", "Mario's changes", Switch, none, |_| "Transformations and power-ups stay in the diorama.".into(), used: GIANT_OFF),
            row!("cutscene_other", "Other scenes", Switch, none, |_| "Every other scene stays in the diorama.".into(), also: Some("cutscene_camera"), used: GIANT_OFF),
            row!("skip_hold", "Hold A to skip", Stepper(0.0, 3.0, 0.25), seconds_or_off, |_| "How long A is held to skip a cutscene or dialogue.".into()),
        ],
    },
    Tab {
        name: "Controls",
        rows: &[
            row!("smooth_turn", "Smooth turning", Switch, none, |_| "The right stick turns the view steadily instead of in steps.".into()),
            row!("turn_speed", "Turn speed", Slider(30.0, 240.0, 10.0), speed, |_| "How fast the view turns with the stick fully left or right.".into(), used: STICK_TURNS),
            row!("tilt_speed", "Tilt speed", Slider(15.0, 120.0, 5.0), speed, |_| "How fast the diorama tilts with the stick fully up or down.".into(), used: STICK_TURNS),
            row!("snap_turn_angle", "Snap turn angle", Stepper(15.0, 90.0, 15.0), degrees, |_| "How far one flick of the stick turns the diorama.".into(), used: STICK_STEPS),
            row!("invert_camera", "Invert camera", Switch, none, |get| if get("invert_camera") != 0.0 { "The stick to the right turns the view right." } else { "The stick to the right moves the camera right." }.into()),
            row!("star_bit_speed", "Star Bit speed", Stepper(1.0, 5.0, 0.25), times, |_| "How fast shot Star Bits fly, 1.00 x being the game's own speed.".into()),
            row!("left_handed", "Left-handed", Switch, none, |_| "The left controller points, and the sticks swap.".into()),
            row!("shake_spin", "Shake to spin", Switch, none, |_| "Flick a controller to spin.".into()),
            row!("spin_shake_strength", "Shake strength", Slider(0.2, 1.6, 0.1), percent, |_| "How hard a flick has to be to spin.".into(), used: SHAKE_ON),
        ],
    },
    Tab {
        name: "Comfort",
        rows: &[
            row!("gravity_turns", "Planet turns", Choice(&["Smooth", "Steps", "Off"]), none, |get| match get("gravity_turns").round() as i32 {
                0 => "The world turns with Mario as he walks round a planet.",
                1 => "The world holds still, then turns to Mario in one step.",
                _ => "The world never turns by itself; R3 turns it to Mario.",
            }.into()),
            row!("turn_smoothing", "Turn smoothing", Stepper(0.0, 1.5, 0.05), seconds, |_| "How long the world takes to turn with Mario.".into(), used: TURNS_SMOOTH),
            row!("comfort_vignette", "Comfort vignette", Switch, none, |_| "Darkens the edges of your view while it moves.".into()),
            row!("vignette_slow", "Vignette at slow movement", Slider(0.0, 1.0, 0.05), percent, |_| "How dark the edges get at slow movement.".into(), used: COMFORT_ON),
            row!("vignette_fast", "Vignette at fast movement", Slider(0.0, 1.0, 0.05), percent, |_| "How dark the edges get at fast movement.".into()),
        ],
    },
    Tab {
        name: "Display",
        rows: &[
            row!("min_resolution", "Lowest resolution", Stepper(0.5, 1.25, 0.05), two, resolution_now),
            row!("resolution", "Highest resolution", Stepper(0.5, 2.0, 0.05), two, |_| "The resolution while the GPU has time to spare.".into()),
            row!("view_margin", "Wider view", Stepper(0.0, 0.2, 0.05), margin, |_| "Draws past the edges, so a quick turn of your head shows no black.".into()),
            row!("sharpening", "Sharpening", Switch, none, |_| "Sharpens the picture with AMD FidelityFX CAS.".into()),
            row!("sharpening_strength", "Sharpening strength", Stepper(0.0, 1.0, 0.1), one, |_| "How strong the sharpening is.".into(), used: SHARPEN_ON),
            row!("hd_textures", "HD textures", Switch, none, |_| "Uses the textures of the HD pack, or of your own texture pack.".into()),
            row!("in_between_frames", "In-between frames", Switch, none, |_| "Moves Mario on every refresh between two frames of the game.".into(), used: GIANT_OFF),
            row!("black_frames", "Black frame insertion", Switch, none, |_| "Shows black between frames to reduce double images, and may flicker.".into(), used: GIANT_OFF),
            row!("refresh_rate", "Refresh rate", Stepper(90.0, 120.0, 30.0), hertz, |_| "The headset's refresh rate, used from the next start.".into(), waits: PC_RATE),
            row!("language", "Language", Choice(super::LANGUAGES), none, |_| "The language of the game's text, used from the next start.".into()),
        ],
    },
];

/// What the resolution is now (the GPU's load moves it).
fn resolution_now(get: &Get) -> String {
    let what = "The resolution while the GPU is busy, now";
    if get("giant_screen") != 0.0 {
        return format!("{what} {:.2}.", get("now_screen_scale"));
    }
    match get("now_eye_width") {
        base if base > 0.0 => format!("{what} {:.2} of SteamVR's {base:.0} pixels.", get("now_eye_scale")),
        _ => format!("{what} {:.2} of SteamVR's resolution.", get("now_eye_scale")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_named_once_and_step_through_their_range() {
        let mut keys = std::collections::HashSet::new();
        for row in TABS.iter().flat_map(|tab| tab.rows) {
            assert!(keys.insert(row.key), "{} twice", row.key);
            if let Stepper(min, max, step) | Slider(min, max, step) = row.kind {
                let steps = (max - min) / step;
                assert!((steps - steps.round()).abs() < 1e-3, "{}: {steps} steps", row.key);
                assert!(!(row.text)(min).is_empty(), "{}", row.key);
            }
        }
    }

    #[test]
    fn tooltips_are_one_sentence() {
        for (value, row) in [0.0, 1.0, 2.0].iter().flat_map(|v| TABS.iter().flat_map(|t| t.rows).map(move |r| (*v, r))) {
            let tip = (row.tip)(&|_| value);
            assert!(tip.ends_with('.') && !tip.contains(". "), "{}: {tip}", row.key);
        }
    }
}
