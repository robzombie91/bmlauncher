//! Tests that run against the launcher's real default config files in a throwaway game layout.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use crate::capture::{Capture, Input, Outcome};
use crate::controls::{self, ACTIONS, Controls, SPEEDRUN, UNBOUND};
use crate::display::{CHOICES, Display, Id};
use crate::paths::{self, Paths};
use crate::textfile::TextFile;
use crate::{files, game_beside_launcher, parse_args, redirect_to_game};

struct Sandbox {
    root: PathBuf,
    paths: Paths,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("bmlauncher-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        // Deliberately odd casing, which Windows would not care about.
        let game_dir = root.join("game/binaries/win32");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(root.join("game/bmgame/movies")).unwrap();
        fs::create_dir_all(root.join("game/bmgame/cookedpcconsole")).unwrap();
        fs::write(game_dir.join("batmanac.exe"), b"MZ").unwrap();
        let paths = Paths {
            game_dir: Some(game_dir),
            config_dir: root.join("config"),
        };
        files::ensure_config_files(&paths).unwrap();
        Self { root, paths }
    }

    fn engine(&self) -> TextFile {
        TextFile::read(&self.paths.config("BmEngine.ini")).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn writable(path: &std::path::Path) -> bool {
    fs::metadata(path).unwrap().permissions().mode() & 0o200 != 0
}

#[test]
fn text_files_round_trip() {
    for bytes in [
        b"a=1\r\nb=2\r\n".to_vec(),
        b"\xEF\xBB\xBFa=1\r\n".to_vec(),
        b"\xFF\xFEa\0\r\0\n\0".to_vec(),
        b"caf\xE9=1\r\n".to_vec(),
    ] {
        assert_eq!(TextFile::parse(&bytes).to_bytes(), bytes);
    }
}

#[test]
fn unchanged_display_settings_round_trip() {
    let sandbox = Sandbox::new("display-same");
    let mut display = Display::load(&sandbox.paths).unwrap();
    display.save(&sandbox.paths).unwrap();
    assert_eq!(Display::load(&sandbox.paths).unwrap(), display);
    assert!(!writable(&sandbox.paths.config("BmEngine.ini")));
}

#[test]
fn every_display_option_survives_a_save() {
    let sandbox = Sandbox::new("display-all");
    let mut display = Display::load(&sandbox.paths).unwrap();
    for step in 0..8 {
        for (selected, choice) in display.choices.iter_mut().zip(CHOICES) {
            *selected = step % choice.options.len();
        }
        for (i, toggle) in display.toggles.iter_mut().enumerate() {
            *toggle = (i + step) % 2 == 0;
        }
        display.resolution = (2560, 1440);
        display.language = step;
        display.frame_cap = "144".into();
        display.colors = [step as i32, 30, 115, 125];
        display.fullscreen = step % 2 == 0;
        display.vsync = step % 3 == 0;
        display.dx11 = step % 2 == 1;
        display.save(&sandbox.paths).unwrap();
        assert_eq!(Display::load(&sandbox.paths).unwrap(), display);
    }
    let engine = sandbox.engine();
    assert_eq!(
        engine.get("Engine.Engine", "MaxSmoothedFrameRate"),
        Some("146")
    );
    let user = TextFile::read(&sandbox.paths.config("UserEngine.ini")).unwrap();
    assert_eq!(user.get("Engine.Engine", "Language"), Some("Kor"));
}

#[test]
fn display_values_match_the_original_formats() {
    let sandbox = Sandbox::new("display-format");
    let mut display = Display::load(&sandbox.paths).unwrap();
    display.colors = [100, 90, 125, 0];
    display.frame_cap = "10".into();
    display.save(&sandbox.paths).unwrap();
    let engine = sandbox.engine();
    let player = |key| engine.get("Engine.Player", key).unwrap();
    assert_eq!(player("PP_DesaturationMultiplier"), "1.00");
    assert_eq!(player("PP_HighlightsMultiplier"), "1.4000000000000001");
    assert_eq!(player("PP_MidTonesMultiplier"), "0.00");
    assert_eq!(player("PP_ShadowsMultiplier"), "5.00");
    assert_eq!(display.frame_cap, "60");
}

#[test]
fn texture_pack_fix() {
    let sandbox = Sandbox::new("texture");
    let mut display = Display::load(&sandbox.paths).unwrap();
    assert!(!display.texture_fix);
    display.toggle_texture_fix();
    assert_eq!(*display.choice(Id::Detail), 2);
    assert_eq!(*display.choice(Id::PoolSize), 2);
    for plus in [false, true] {
        display.texture_plus = plus;
        display.save(&sandbox.paths).unwrap();
        let loaded = Display::load(&sandbox.paths).unwrap();
        assert_eq!((loaded.texture_fix, loaded.texture_plus), (true, plus));
    }
    display.toggle_texture_fix();
    display.save(&sandbox.paths).unwrap();
    assert!(!Display::load(&sandbox.paths).unwrap().texture_fix);
}

#[test]
fn unchanged_controls_leave_user_input_alone() {
    let sandbox = Sandbox::new("controls-same");
    let controls = Controls::load(&sandbox.paths).unwrap();
    let mut user = controls::read_user_input(&sandbox.paths).unwrap();
    let before = user.lines.clone();
    controls.apply_to(&mut user);
    for (n, (old, new)) in before.iter().zip(&user.lines).enumerate() {
        // The original overwrites the quickfire duplicates with the first copy.
        if !(84..=88).contains(&n) {
            assert_eq!(old, new, "line {n}");
        }
    }
    assert_eq!(controls.fov, [90, 100]);
    assert_eq!(controls.sensitivity, 30);
}

#[test]
fn bindings_are_saved_to_both_input_files() {
    let sandbox = Sandbox::new("controls-save");
    let mut controls = Controls::load(&sandbox.paths).unwrap();
    controls.assign(0, "Ctrl + Num 5");
    controls.assign(1, "Mouse Thumb 1");
    controls.assign(39, "F9"); // console
    controls.fov = [110, 75];
    controls.sensitivity = 55;
    controls.smoothing = false;
    controls.save(&sandbox.paths).unwrap();
    assert_eq!(Controls::load(&sandbox.paths).unwrap(), controls);

    let user = controls::read_user_input(&sandbox.paths).unwrap();
    assert!(user.lines[5].contains("Name=\"NumpadFive\""));
    assert!(user.lines[5].contains(" Control=true,"));
    assert!(user.lines[5].contains("bIgnoreCtrl=false"));
    assert!(user.lines[97].contains("set console TypeKey F9"));
    assert!(user.lines[100].contains("fov 110"));

    let path = sandbox.paths.config("BmInput.ini");
    assert!(!writable(&path));
    let bm = TextFile::read(&path).unwrap();
    assert_eq!(bm.lines[5], "MouseSensitivity=55.0");
    assert_eq!(bm.lines[7], "bEnableMouseSmoothing=false");
    assert!(bm.lines[224].starts_with("Bindings=(Name=\"NumpadFive\""));
    assert!(bm.lines.iter().any(|l| l == "[Engine.DebugCameraInput]"));
}

#[test]
fn generated_bm_input_matches_the_template_for_default_bindings() {
    let user = TextFile::parse(files::USER_INPUT.as_bytes());
    let template = TextFile::parse(files::BM_INPUT.as_bytes());
    let built = Controls::from_ini(&user, &template)
        .build_bm_input(&user)
        .unwrap();
    // Everything outside the spliced bindings is untouched.
    assert_eq!(built.lines[..224], template.lines[..224]);
    let debug = |f: &TextFile| {
        let start = f
            .lines
            .iter()
            .position(|l| l == "[Engine.DebugCameraInput]")
            .unwrap();
        f.lines[start..].to_vec()
    };
    assert_eq!(debug(&built), debug(&template));
}

#[test]
fn custom_binds_are_carried_over() {
    let mut user = TextFile::parse(files::USER_INPUT.as_bytes());
    user.lines
        .push(".Bindings=(Name=\"J\",Command=\"mine\")".into());
    let controls = Controls::from_ini(&user, &TextFile::parse(files::BM_INPUT.as_bytes()));
    let built = controls.build_bm_input(&user).unwrap();
    assert!(
        built
            .lines
            .iter()
            .any(|l| l == "Bindings=(Name=\"J\",Command=\"mine\")")
    );
}

#[test]
fn conflicting_keys_are_unbound() {
    let user = TextFile::parse(files::USER_INPUT.as_bytes());
    let mut controls = Controls::from_ini(&user, &TextFile::parse(files::BM_INPUT.as_bytes()));
    controls.assign(1, "W");
    assert_eq!(controls.bindings[0], UNBOUND);
    // Speedrun may share a key with a non-exclusive action such as View Map.
    let map = ACTIONS.iter().position(|a| a.label == "View Map").unwrap();
    controls.assign(SPEEDRUN, "Mousewheel Up");
    controls.assign(map, "Mousewheel Up");
    assert_eq!(controls.bindings[SPEEDRUN], "Mousewheel Up");
    // A gameplay action may join too, and gives the key up to the next one.
    controls.assign(0, "Mousewheel Up");
    controls.assign(1, "Mousewheel Up");
    assert_eq!(controls.bindings[0], UNBOUND);
    assert_eq!(controls.bindings[SPEEDRUN], "Mousewheel Up");
    assert_eq!(controls.bindings[map], "Mousewheel Up");
    // The console key claims it outright.
    let console = ACTIONS
        .iter()
        .position(|a| a.label == "Open Console")
        .unwrap();
    controls.assign(console, "Mousewheel Up");
    for other in [1, SPEEDRUN, map] {
        assert_eq!(controls.bindings[other], UNBOUND);
    }
}

#[test]
fn key_capture() {
    use winit::keyboard::KeyCode as K;
    let mut capture = Capture::default();
    capture.feed(Input::Key(K::ShiftLeft));
    assert_eq!(capture.preview(), "Shift");
    capture.feed(Input::Key(K::KeyG));
    assert!(matches!(capture.feed(Input::Key(K::Enter)), Outcome::Assign(b) if b == "Shift + G"));
    assert!(matches!(
        capture.feed(Input::Key(K::Escape)),
        Outcome::Cancel
    ));
}

#[test]
fn intro_movies_and_catwoman() {
    let sandbox = Sandbox::new("misc");
    let movies = sandbox.root.join("game/bmgame/movies");
    for name in ["startup.swf", "startupnv.swf"] {
        fs::write(movies.join(name), b"x").unwrap();
    }
    for disabled in [true, false] {
        files::set_intro_disabled(&sandbox.paths, disabled).unwrap();
        assert_eq!(files::intro_disabled(&sandbox.paths).unwrap(), disabled);
    }
    let before = files::catwoman_enabled(&sandbox.paths).unwrap();
    files::set_catwoman(&sandbox.paths, !before).unwrap();
    // The shipped template may not mention the DLC at all, in which case nothing changes.
    files::set_catwoman(&sandbox.paths, before).unwrap();
    assert_eq!(files::catwoman_enabled(&sandbox.paths).unwrap(), before);
}

#[test]
fn lighting_fix_backs_up_the_originals() {
    let sandbox = Sandbox::new("lighting");
    let cooked = sandbox.root.join("game/bmgame/cookedpcconsole");
    let sm5 = cooked.join("GlobalShaderCache-PC-D3D-SM5.bin");
    fs::write(&sm5, b"broken").unwrap();
    files::fix_lighting(&sandbox.paths).unwrap();
    assert_eq!(fs::metadata(&sm5).unwrap().len(), 425_942);
    assert_eq!(
        fs::read(cooked.join("GlobalShaderCache-PC-D3D-SM5.bin.orig")).unwrap(),
        b"broken"
    );
}

#[test]
fn steam_command_is_redirected_to_the_game() {
    let args = [
        "/p/proton",
        "waitforexitandrun",
        "/g/Binaries/Win32/BmLauncher.exe",
        "-nolauncher",
    ];
    let mut parsed = parse_args(args.map(String::from)).unwrap().unwrap();
    assert!(parsed.no_launcher);
    assert!(redirect_to_game(
        &mut parsed.command,
        "/g/Binaries/Win32/BatmanAC.exe".as_ref()
    ));
    assert_eq!(
        parsed.command,
        [
            "/p/proton",
            "waitforexitandrun",
            "/g/Binaries/Win32/BatmanAC.exe"
        ]
    );
}

#[test]
fn paths_resolve_without_regard_to_case() {
    let sandbox = Sandbox::new("case");
    assert_eq!(
        paths::resolve(&sandbox.root, "Game/Binaries/Win32/BatmanAC.exe"),
        sandbox.root.join("game/binaries/win32/batmanac.exe")
    );
}

#[test]
fn game_is_found_from_the_command_alone() {
    let sandbox = Sandbox::new("beside");
    let dir = sandbox.paths.game_dir.clone().unwrap();
    let command = [dir.join("BmLauncher.exe").to_string_lossy().into_owned()];
    assert_eq!(
        game_beside_launcher(&command),
        Some(dir.join("batmanac.exe"))
    );
}

#[test]
fn saved_input_files_are_kept_on_the_next_start() {
    let sandbox = Sandbox::new("restart");
    let mut controls = Controls::load(&sandbox.paths).unwrap();
    controls.assign(0, "I");
    controls.sensitivity = 70;
    controls.save(&sandbox.paths).unwrap();
    files::ensure_config_files(&sandbox.paths).unwrap();
    assert_eq!(Controls::load(&sandbox.paths).unwrap(), controls);
}

#[test]
fn run_launcher_script_is_redirected() {
    let sandbox = Sandbox::new("bat");
    let script = sandbox.root.join("game/RunLauncher.bat");
    let mut command = [script.to_string_lossy().into_owned()];
    let exe = game_beside_launcher(&command).unwrap();
    assert!(redirect_to_game(&mut command, &exe));
    assert_eq!(command[0], exe.to_string_lossy());
}
