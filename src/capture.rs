//! The "press a key" dialog logic. Input comes straight from winit because egui does not
//! distinguish left from right modifiers or the number pad from the number row.

use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::controls::UNBOUND;

#[derive(Clone, Copy)]
pub enum Input {
    Key(KeyCode),
    Mouse(&'static str),
}

pub fn from_window_event(event: &WindowEvent) -> Option<Input> {
    match event {
        WindowEvent::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } if event.state == ElementState::Pressed && !event.repeat => match event.physical_key {
            PhysicalKey::Code(code) => Some(Input::Key(code)),
            PhysicalKey::Unidentified(_) => None,
        },
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            button,
            ..
        } => Some(Input::Mouse(match button {
            MouseButton::Left => "Left Mouse",
            MouseButton::Right => "Right Mouse",
            MouseButton::Middle => "Middle Mouse",
            MouseButton::Back => "Mouse Thumb 1",
            MouseButton::Forward => "Mouse Thumb 2",
            MouseButton::Other(_) => return None,
        })),
        WindowEvent::MouseWheel { delta, .. } => {
            let y = match delta {
                MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                MouseScrollDelta::PixelDelta(p) => p.y,
            };
            (y != 0.0).then_some(Input::Mouse(if y > 0.0 {
                "Mousewheel Up"
            } else {
                "Mousewheel Down"
            }))
        }
        _ => None,
    }
}

/// Keys the game can be bound to. Anything else is ignored.
fn key_name(code: KeyCode) -> Option<&'static str> {
    use KeyCode as K;
    macro_rules! table {
        ($($key:ident => $name:literal,)*) => {
            match code { $(K::$key => Some($name),)* _ => None }
        };
    }
    table! {
        KeyA => "A", KeyB => "B", KeyC => "C", KeyD => "D", KeyE => "E", KeyF => "F",
        KeyG => "G", KeyH => "H", KeyI => "I", KeyJ => "J", KeyK => "K", KeyL => "L",
        KeyM => "M", KeyN => "N", KeyO => "O", KeyP => "P", KeyQ => "Q", KeyR => "R",
        KeyS => "S", KeyT => "T", KeyU => "U", KeyV => "V", KeyW => "W", KeyX => "X",
        KeyY => "Y", KeyZ => "Z",
        Digit0 => "0", Digit1 => "1", Digit2 => "2", Digit3 => "3", Digit4 => "4",
        Digit5 => "5", Digit6 => "6", Digit7 => "7", Digit8 => "8", Digit9 => "9",
        Numpad0 => "Num 0", Numpad1 => "Num 1", Numpad2 => "Num 2", Numpad3 => "Num 3",
        Numpad4 => "Num 4", Numpad5 => "Num 5", Numpad6 => "Num 6", Numpad7 => "Num 7",
        Numpad8 => "Num 8", Numpad9 => "Num 9",
        F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6", F7 => "F7",
        F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12",
        Space => "Space", Tab => "Tab", CapsLock => "Caps",
        Comma => ",", Period => ".", Slash => "/", BracketLeft => "[",
        Minus => "-", Equal => "=", IntlBackslash => "\\",
        PageUp => "Page Up", PageDown => "Page Down", Home => "Home", End => "End",
        Insert => "Insert", Delete => "Delete",
        ArrowUp => "Up", ArrowDown => "Down", ArrowLeft => "Left", ArrowRight => "Right",
    }
}

pub enum Outcome {
    Pending,
    Cancel,
    Assign(String),
}

#[derive(Default)]
pub struct Capture {
    modifier: Option<&'static str>,
    key: Option<&'static str>,
}

impl Capture {
    pub fn preview(&self) -> String {
        match (self.modifier, self.key) {
            (Some(m), Some(k)) => format!("{m} + {k}"),
            (Some(only), None) | (None, Some(only)) => only.to_owned(),
            (None, None) => String::new(),
        }
    }

    pub fn feed(&mut self, input: Input) -> Outcome {
        use KeyCode as K;
        match input {
            Input::Mouse(name) => self.key = Some(name),
            Input::Key(K::Escape) => return Outcome::Cancel,
            Input::Key(K::Backspace) => return Outcome::Assign(UNBOUND.to_owned()),
            Input::Key(K::Enter | K::NumpadEnter) => {
                let binding = self.preview();
                if !binding.is_empty() {
                    return Outcome::Assign(binding);
                }
            }
            Input::Key(K::ShiftLeft) => self.modifier = Some("Shift"),
            Input::Key(K::ControlLeft) => self.modifier = Some("Ctrl"),
            Input::Key(K::AltLeft) => self.modifier = Some("Alt"),
            Input::Key(K::ShiftRight) => self.key = Some("Right Shift"),
            Input::Key(K::ControlRight) => self.key = Some("Right Control"),
            Input::Key(K::AltRight) => self.key = Some("Right Alt"),
            Input::Key(code) => {
                if let Some(name) = key_name(code) {
                    self.key = Some(name);
                }
            }
        }
        Outcome::Pending
    }
}
