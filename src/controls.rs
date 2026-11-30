//! Key bindings: UserInput.ini and BmInput.ini.

use std::io;

use crate::files;
use crate::paths::Paths;
use crate::textfile::{TextFile, set_read_only};

pub const UNBOUND: &str = "Unbound";

/// Names as they appear in the config files, and as shown to the user.
const KEY_NAMES: [(&str, &str); 53] = [
    ("LeftMouseButton", "Left Mouse"),
    ("RightMouseButton", "Right Mouse"),
    ("MouseScrollUp", "Mousewheel Up"),
    ("MouseScrollDown", "Mousewheel Down"),
    ("LeftControl", "Ctrl"),
    ("MiddleMouseButton", "Middle Mouse"),
    ("ThumbMouseButton", "Mouse Thumb 1"),
    ("ThumbMouseButton2", "Mouse Thumb 2"),
    ("SpaceBar", "Space"),
    ("CapsLock", "Caps"),
    ("Backslash", "\\"),
    ("RightAlt", "Right Alt"),
    ("Underscore", "_"),
    ("Equals", "="),
    ("LeftBracket", "["),
    ("RightBracket", "]"),
    ("Semicolon", ";"),
    ("Comma", ","),
    ("Period", "."),
    ("Slash", "/"),
    ("PageUp", "Page Up"),
    ("PageDown", "Page Down"),
    ("Divide", "Num /"),
    ("Multiply", "Num *"),
    ("NumpadZero", "Num 0"),
    ("NumpadOne", "Num 1"),
    ("NumpadTwo", "Num 2"),
    ("NumpadThree", "Num 3"),
    ("NumpadFour", "Num 4"),
    ("NumpadFive", "Num 5"),
    ("NumpadSix", "Num 6"),
    ("NumpadSeven", "Num 7"),
    ("NumpadEight", "Num 8"),
    ("NumpadNine", "Num 9"),
    ("Add", "Num +"),
    ("Decimal", "Num ."),
    ("Zero", "0"),
    ("One", "1"),
    ("Two", "2"),
    ("Three", "3"),
    ("Four", "4"),
    ("Five", "5"),
    ("Six", "6"),
    ("Seven", "7"),
    ("Eight", "8"),
    ("Nine", "9"),
    ("Underscore", "-"),
    ("TAB", "Tab"),
    ("LeftShift", "Shift"),
    ("LeftAlt", "Alt"),
    ("RightShift", "Right Shift"),
    ("RightControl", "Right Control"),
    ("RightAlt", "Right Alt"),
];

fn to_human(config: &str) -> &str {
    KEY_NAMES
        .iter()
        .find(|(c, _)| *c == config)
        .map_or(config, |(_, h)| h)
}

fn to_config(human: &str) -> String {
    let compact = human.replace(' ', "");
    KEY_NAMES
        .iter()
        .find(|(_, h)| h.replace(' ', "") == compact)
        .map_or(compact, |(c, _)| (*c).to_owned())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Group {
    Main,
    Special,
    Extra,
}

pub struct Action {
    pub label: &'static str,
    /// Line number (0-based) in UserInput.ini.
    line: usize,
    pub group: Group,
    pub tip: &'static str,
    /// Assigning this action a key unbinds every other user of it, Speedrun-shared or not.
    claims_key: bool,
}

const fn action(label: &'static str, line: usize, group: Group) -> Action {
    Action {
        label,
        line,
        group,
        tip: "",
        claims_key: false,
    }
}

const fn extra(label: &'static str, line: usize, claims_key: bool, tip: &'static str) -> Action {
    Action {
        label,
        line,
        group: Group::Extra,
        tip,
        claims_key,
    }
}

use Group::{Main, Special};

pub const ACTIONS: [Action; 48] = [
    action("Forward", 5, Main),
    action("Backward", 6, Main),
    action("Left", 7, Main),
    action("Right", 8, Main),
    action("Run / Glide / Use", 9, Main),
    action("Crouch", 10, Main),
    action("Zoom", 11, Main),
    action("Grapple", 12, Main),
    action("Toggle Crouch", 13, Main),
    action("Detective Mode", 14, Main),
    action("Use Gadget / Strike", 15, Main),
    action("Aim Gadget / Counter / Takedown", 18, Main),
    action("Gadget Secondary / Cape Stun", 21, Main),
    action("Prev. Gadget", 24, Main),
    action("Next Gadget", 25, Main),
    action("Combo: Takedown", 26, Special),
    action("Combo: Bat Swarm", 27, Special),
    action("Combo: Multi Takedown", 28, Special),
    action("Combo: Disarm & Destroy", 29, Special),
    action("Gadget 1", 30, Special),
    action("Gadget 2", 31, Special),
    action("Gadget 3", 32, Special),
    action("Gadget 4", 33, Special),
    action("Gadget 5", 34, Special),
    action("Gadget 6", 35, Special),
    action("Gadget 7", 36, Special),
    action("Gadget 8", 37, Special),
    action("Gadget 9", 38, Special),
    action("Gadget 10", 39, Special),
    action("Gadget 11", 40, Special),
    action("Gadget 12", 41, Special),
    action("Quickfire Gadget 1", 42, Special),
    action("Quickfire Gadget 2", 43, Special),
    action("Quickfire Gadget 3", 44, Special),
    action("Quickfire Gadget 4", 45, Special),
    action("Quickfire Gadget 5", 46, Special),
    action("Cape Stun", 65, Main),
    action("Catwoman Disarm Fix", 91, Main),
    extra(
        "Speedrun",
        94,
        false,
        "Maps speedrun key based on https://www.speedrun.com/arkhamcity/guide/xiqk2.\n'Mousewheel Up' or 'Mousewheel Down' is recommended for this setting.\nRIGHT CLICK to open the guide in your browser.",
    ),
    extra(
        "Open Console",
        97,
        true,
        "Access console commands for cheats and debugging.",
    ),
    extra(
        "Toggle HUD",
        98,
        true,
        "Toggles UI elements. Re-enable HUD during forensic sections of the game to progress.",
    ),
    extra(
        "Reset FoV",
        99,
        true,
        "Reverts field of view to original value. Needed for certain actions, including the zoom function.",
    ),
    extra(
        "Custom FoV 1",
        100,
        true,
        "Choose custom field of view values using the slider.",
    ),
    extra(
        "Custom FoV 2",
        101,
        false,
        "Choose custom field of view values using the slider.",
    ),
    extra(
        "Custom Command",
        102,
        true,
        "Execute pre-written commands by editing the 'custom_commands' file.\n- The file is located in 'Batman Arkham City GOTY/Binaries/Win32/Custom'.",
    ),
    extra(
        "Center Camera",
        103,
        true,
        "Camera will centre on player character. Requires running while pressing hotkey to trigger.\n- Advanced users can repurpose 'centre_camera' file as a second Custom Command function.",
    ),
    extra("View Map", 104, false, ""),
    extra(
        "Debug Menu",
        105,
        true,
        "Enables Debugging options. Some functions may cause crashes.",
    ),
];

pub const SPEEDRUN: usize = 38;
const CONSOLE_LINE: usize = 97;
const FOV_LINES: [usize; 2] = [100, 101];
const QUICKFIRE_LINES: std::ops::RangeInclusive<usize> = 42..=46;
/// Distance from each quickfire line to its duplicate.
const QUICKFIRE_COPY_OFFSET: usize = 42;
const BINDING_PREFIX: &str = ".Bindings=(Name=\"";
const MIN_USER_LINES: usize = 106;

/// Span of the key name inside a binding line.
fn name_span(line: &str) -> Option<(usize, usize)> {
    let start = line.find("Name=\"")? + "Name=\"".len();
    let end = start + line[start..].find('"')?;
    Some((start, end))
}

/// The quoted command that follows `Command=`.
fn command_span(line: &str) -> Option<(usize, usize)> {
    let start = line.find("Command=\"")? + "Command=\"".len();
    let end = start + line[start..].find('"')?;
    Some((start, end))
}

fn replace_span(line: &mut String, span: Option<(usize, usize)>, value: &str) {
    if let Some((start, end)) = span {
        line.replace_range(start..end, value);
    }
}

fn read_binding(line: &str) -> String {
    let Some((start, end)) = name_span(line) else {
        return UNBOUND.to_owned();
    };
    let key = to_human(&line[start..end]);
    let has = |flag: &str| line.split([',', '(', ')']).any(|part| part.trim() == flag);
    let modifier = if has("Shift=true") {
        "Shift + "
    } else if has("Control=true") {
        "Ctrl + "
    } else if has("Alt=true") {
        "Alt + "
    } else {
        ""
    };
    format!("{modifier}{key}")
}

/// Rewrites the key and modifier flags of `line` to match a binding such as `Ctrl + G`.
fn write_binding(line: &str, binding: &str) -> String {
    let (modifier, key) = binding
        .split_once(" + ")
        .filter(|(m, _)| matches!(*m, "Shift" | "Ctrl" | "Alt"))
        .map_or((None, binding), |(m, k)| (Some(m), k));
    let mut out = line.to_owned();
    replace_span(&mut out, name_span(line), &to_config(key));
    for (flag, name) in [("Shift", "Shift"), ("Control", "Ctrl"), ("Alt", "Alt")] {
        let on = modifier == Some(name);
        // The leading space keeps `bIgnoreShift` and friends untouched.
        out = out.replace(&format!(" {flag}={}", !on), &format!(" {flag}={on}"));
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    /// One binding per entry of [`ACTIONS`].
    pub bindings: Vec<String>,
    pub fov: [i32; 2],
    pub sensitivity: i32,
    pub smoothing: bool,
}

impl Controls {
    pub fn load(paths: &Paths) -> io::Result<Self> {
        let user = read_user_input(paths)?;
        let bm = TextFile::read(&paths.config("BmInput.ini"))?;
        Ok(Self::from_ini(&user, &bm))
    }

    pub fn from_ini(user: &TextFile, bm: &TextFile) -> Self {
        let line = |n: usize| user.lines.get(n).map_or("", String::as_str);
        let input = |key: &str| bm.get("Engine.PlayerInput", key);
        Self {
            bindings: ACTIONS.iter().map(|a| read_binding(line(a.line))).collect(),
            fov: FOV_LINES.map(|n| {
                let text = line(n);
                command_span(text)
                    .and_then(|(s, e)| text[s..e].strip_prefix("fov "))
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(90)
                    .clamp(75, 150)
            }),
            sensitivity: input("MouseSensitivity")
                .and_then(|v| v.parse::<f32>().ok())
                .map_or(30, |v| v as i32)
                .clamp(1, 100),
            smoothing: input("bEnableMouseSmoothing")
                .is_none_or(|v| v.eq_ignore_ascii_case("true")),
        }
    }

    /// Assigns `binding` to an action, unbinding conflicting actions. While Speedrun uses the
    /// key, only gameplay actions give it up, unless the target claims it outright.
    pub fn assign(&mut self, target: usize, binding: &str) {
        if binding != UNBOUND {
            let speedrun_shares = self.bindings[SPEEDRUN].contains(binding);
            for (i, existing) in self.bindings.iter_mut().enumerate() {
                if *existing == binding
                    && (!speedrun_shares
                        || ACTIONS[target].claims_key
                        || ACTIONS[i].group != Group::Extra)
                {
                    UNBOUND.clone_into(existing);
                }
            }
        }
        binding.clone_into(&mut self.bindings[target]);
    }

    pub fn apply_to(&self, user: &mut TextFile) {
        for (action, binding) in ACTIONS.iter().zip(&self.bindings) {
            if let Some(line) = user.lines.get_mut(action.line) {
                *line = write_binding(line, binding);
            }
        }
        // The console key is also named inside its own command.
        if let Some(line) = user.lines.get_mut(CONSOLE_LINE)
            && let Some((start, end)) = name_span(line)
        {
            let command = format!("set console TypeKey {}", &line[start..end]);
            let span = command_span(line);
            replace_span(line, span, &command);
        }
        for (n, fov) in FOV_LINES.into_iter().zip(self.fov) {
            if let Some(line) = user.lines.get_mut(n) {
                let span = command_span(line);
                replace_span(line, span, &format!("fov {fov}"));
            }
        }
        // As in the original, each quickfire line is duplicated further down the file.
        for n in QUICKFIRE_LINES {
            if n + QUICKFIRE_COPY_OFFSET < user.lines.len() {
                user.lines[n + QUICKFIRE_COPY_OFFSET] = user.lines[n].clone();
            }
        }
    }

    /// Saves both input files.
    pub fn save(&self, paths: &Paths) -> io::Result<()> {
        let mut user = read_user_input(paths)?;
        self.apply_to(&mut user);
        user.write(&paths.config("UserInput.ini"))?;
        self.write_bm_input(paths, &user)
    }

    /// Regenerates BmInput.ini from the template, the mouse settings and UserInput.ini.
    pub fn write_bm_input(&self, paths: &Paths, user: &TextFile) -> io::Result<()> {
        let path = paths.config("BmInput.ini");
        self.build_bm_input(user)?.write(&path)?;
        set_read_only(&path, true)
    }

    pub fn build_bm_input(&self, user: &TextFile) -> io::Result<TextFile> {
        const SENSITIVITY_LINE: usize = 5;
        const SMOOTHING_LINE: usize = 7;
        const BINDINGS_START: usize = 224;
        const USER_START: usize = 5;
        const CUSTOM_MARKER: &str = "; Add your own custom keybinds below this line.";

        let mut out = TextFile::parse(files::BM_INPUT.as_bytes());
        out.lines[SENSITIVITY_LINE] = format!("MouseSensitivity={}.0", self.sensitivity);
        out.lines[SMOOTHING_LINE] = format!("bEnableMouseSmoothing={}", self.smoothing);
        let debug_section = out
            .lines
            .iter()
            .position(|l| l == "[Engine.DebugCameraInput]")
            .ok_or_else(|| io::Error::other("BmInput template is missing its debug section"))?;
        let tail = out.lines.split_off(debug_section - 1);
        out.lines.truncate(BINDINGS_START);

        let mut custom = false;
        for line in user.lines.iter().skip(USER_START) {
            let converted = if line.contains(CUSTOM_MARKER) {
                custom = true;
                format!(
                    "{CUSTOM_MARKER} (Automatically carried over from UserInput.ini, DO NOT MODIFY!)"
                )
            } else if line.contains(';') {
                line.clone()
            } else if custom {
                line.strip_prefix('.').unwrap_or(line).to_owned()
            } else {
                // Drop the leading '.' of `.Bindings=`.
                let mut chars = line.chars();
                chars.next();
                chars.as_str().to_owned()
            };
            out.lines.push(converted);
        }
        out.lines.extend(tail);
        Ok(out)
    }

    /// Restores both input files to the launcher's defaults.
    pub fn reset(paths: &Paths) -> io::Result<Self> {
        let user = TextFile::parse(files::USER_INPUT.as_bytes());
        user.write(&paths.config("UserInput.ini"))?;
        let bm = TextFile::parse(files::BM_INPUT.as_bytes());
        let controls = Self::from_ini(&user, &bm);
        controls.write_bm_input(paths, &user)?;
        Ok(controls)
    }
}

pub fn read_user_input(paths: &Paths) -> io::Result<TextFile> {
    let user = TextFile::read(&paths.config("UserInput.ini"))?;
    if user.lines.len() < MIN_USER_LINES || !user.lines[ACTIONS[0].line].starts_with(BINDING_PREFIX)
    {
        return Err(io::Error::other(
            "UserInput.ini does not have the expected layout. Delete it and restart the launcher.",
        ));
    }
    Ok(user)
}
