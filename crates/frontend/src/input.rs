//! Keyboard and desktop gamepad (`gilrs`) input polling and mapping.

use macroquad::prelude::*;
use superluna_core::Buttons;

pub(crate) fn read_buttons() -> Buttons {
    let any = |ks: &[KeyCode]| ks.iter().any(|k| is_key_down(*k));
    let mut b = Buttons::NONE;
    if any(&[KeyCode::Left, KeyCode::A]) {
        b = b.with(Buttons::LEFT);
    }
    if any(&[KeyCode::Right, KeyCode::D]) {
        b = b.with(Buttons::RIGHT);
    }
    if any(&[KeyCode::Up, KeyCode::W]) {
        b = b.with(Buttons::UP);
    }
    if any(&[KeyCode::Down, KeyCode::S]) {
        b = b.with(Buttons::DOWN);
    }
    if any(&[KeyCode::Z, KeyCode::Space, KeyCode::K]) {
        b = b.with(Buttons::JUMP);
    }
    if any(&[
        KeyCode::X,
        KeyCode::LeftShift,
        KeyCode::RightShift,
        KeyCode::J,
    ]) {
        b = b.with(Buttons::RUN);
    }
    b
}

pub(crate) const STICK_DEADZONE: f32 = 0.35;
pub(crate) const TRIGGER_THRESHOLD: f32 = 0.35;

#[derive(Default)]
pub(crate) struct PadAxes {
    pub(crate) dpad_left: bool,
    pub(crate) dpad_right: bool,
    pub(crate) dpad_up: bool,
    pub(crate) dpad_down: bool,
    pub(crate) stick_x: f32,
    pub(crate) stick_y: f32,
    pub(crate) south: bool,
    pub(crate) east: bool,
    pub(crate) west: bool,
    pub(crate) north: bool,
    pub(crate) shoulder_run: bool,
}

pub(crate) fn map_gamepad_buttons(p: &PadAxes) -> Buttons {
    let mut b = Buttons::NONE;
    if p.dpad_left || p.stick_x <= -STICK_DEADZONE {
        b = b.with(Buttons::LEFT);
    }
    if p.dpad_right || p.stick_x >= STICK_DEADZONE {
        b = b.with(Buttons::RIGHT);
    }
    if p.dpad_up || p.stick_y >= STICK_DEADZONE {
        b = b.with(Buttons::UP);
    }
    if p.dpad_down || p.stick_y <= -STICK_DEADZONE {
        b = b.with(Buttons::DOWN);
    }
    if p.south || p.east {
        b = b.with(Buttons::JUMP);
    }
    if p.west || p.north || p.shoulder_run {
        b = b.with(Buttons::RUN);
    }
    b
}

#[derive(Default)]
pub(crate) struct GamepadFrame {
    pub(crate) buttons: Buttons,
    pub(crate) confirm_pressed: bool,
    pub(crate) select_pressed: bool,
    pub(crate) start_pressed: bool,
    pub(crate) notice: Option<String>,
}

pub(crate) struct GamepadInput {
    gilrs: Option<gilrs::Gilrs>,
}

impl GamepadInput {
    pub(crate) fn new() -> Self {
        Self {
            gilrs: gilrs::Gilrs::new().ok(),
        }
    }

    pub(crate) fn has_connected(&self) -> bool {
        self.gilrs
            .as_ref()
            .is_some_and(|g| g.gamepads().any(|(_, pad)| pad.is_connected()))
    }

    pub(crate) fn poll(&mut self) -> GamepadFrame {
        use gilrs::{Axis, Button, EventType};

        let Some(gilrs) = &mut self.gilrs else {
            return GamepadFrame::default();
        };
        let mut frame = GamepadFrame::default();
        while let Some(ev) = gilrs.next_event() {
            match ev.event {
                EventType::Connected => {
                    let name = gilrs.gamepad(ev.id).name().to_string();
                    frame.notice = Some(format!("gamepad: {name}"));
                }
                EventType::Disconnected => {
                    frame.notice = Some("gamepad disconnected".into());
                }
                EventType::ButtonPressed(Button::Select, _) => {
                    frame.select_pressed = true;
                }
                EventType::ButtonPressed(Button::Start, _) => {
                    frame.start_pressed = true;
                }
                EventType::ButtonPressed(Button::South | Button::East, _) => {
                    frame.confirm_pressed = true;
                }
                _ => {}
            }
        }
        for (_, pad) in gilrs.gamepads() {
            if !pad.is_connected() {
                continue;
            }
            let axis = |a: Axis| pad.axis_data(a).map(|d| d.value()).unwrap_or(0.0);
            let trig = |btn: Button| {
                pad.is_pressed(btn)
                    || pad
                        .button_data(btn)
                        .is_some_and(|d| d.value() >= TRIGGER_THRESHOLD)
            };
            let axes = PadAxes {
                dpad_left: pad.is_pressed(Button::DPadLeft) || axis(Axis::DPadX) <= -0.5,
                dpad_right: pad.is_pressed(Button::DPadRight) || axis(Axis::DPadX) >= 0.5,
                dpad_up: pad.is_pressed(Button::DPadUp) || axis(Axis::DPadY) >= 0.5,
                dpad_down: pad.is_pressed(Button::DPadDown) || axis(Axis::DPadY) <= -0.5,
                stick_x: axis(Axis::LeftStickX),
                stick_y: axis(Axis::LeftStickY),
                south: pad.is_pressed(Button::South),
                east: pad.is_pressed(Button::East),
                west: pad.is_pressed(Button::West),
                north: pad.is_pressed(Button::North),
                shoulder_run: trig(Button::LeftTrigger)
                    || trig(Button::RightTrigger)
                    || trig(Button::LeftTrigger2)
                    || trig(Button::RightTrigger2),
            };
            frame.buttons = frame.buttons.with(map_gamepad_buttons(&axes));
        }
        frame
    }
}

/// Outcome of pressing gamepad `Select` inside a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectAction {
    RestartLevel,
    ReturnToMap,
}

/// Tracks gamepad `Select` taps inside a level: a single press restarts the level immediately,
/// and a second press within [`Self::DOUBLE_TAP_WINDOW_TICKS`] returns to the world map.
pub(crate) struct SelectTapTracker {
    window_ticks: u8,
}

impl SelectTapTracker {
    /// 60 Hz ticks allowed between two `Select` presses to return to the world map (0.75 s).
    pub(crate) const DOUBLE_TAP_WINDOW_TICKS: u8 = 45;

    pub(crate) fn new() -> Self {
        Self { window_ticks: 0 }
    }

    pub(crate) fn reset(&mut self) {
        self.window_ticks = 0;
    }

    pub(crate) fn tick(&mut self) {
        self.window_ticks = self.window_ticks.saturating_sub(1);
    }

    pub(crate) fn on_press(&mut self) -> SelectAction {
        if self.window_ticks > 0 {
            self.window_ticks = 0;
            SelectAction::ReturnToMap
        } else {
            self.window_ticks = Self::DOUBLE_TAP_WINDOW_TICKS;
            SelectAction::RestartLevel
        }
    }
}

pub(crate) fn pad_confirm_edge(
    pad_buttons: Buttons,
    prev_pad_buttons: Buttons,
    pad_confirm_event: bool,
    pad_start: bool,
) -> bool {
    let pad_jump_edge = pad_buttons.has(Buttons::JUMP) && !prev_pad_buttons.has(Buttons::JUMP);
    pad_jump_edge || pad_confirm_event || pad_start
}

pub(crate) fn confirm_key_pressed(
    pad_buttons: Buttons,
    prev_pad_buttons: Buttons,
    pad_confirm_event: bool,
    pad_start: bool,
) -> bool {
    let kb = is_key_pressed(KeyCode::Z)
        || is_key_pressed(KeyCode::Space)
        || is_key_pressed(KeyCode::Enter)
        || is_key_pressed(KeyCode::KpEnter)
        || is_key_pressed(KeyCode::K);
    kb || pad_confirm_edge(pad_buttons, prev_pad_buttons, pad_confirm_event, pad_start)
}
