//! A native Linux port of the modded Batman: Arkham City launcher (City Launcher by Neato).

mod capture;
mod controls;
mod display;
mod files;
mod paths;
mod system;
mod textfile;
mod ui;

#[cfg(test)]
mod tests;

use std::error::Error;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;

use eframe::egui;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

const HELP: &str = "Usage: bmlauncher [OPTIONS] [COMMAND...]

As a Steam launch option:  /path/to/bmlauncher %command%

Options:
  --game-dir <DIR>    Game folder (or its Binaries/Win32)
  --prefix <DIR>      Wine/Proton prefix containing drive_c
  --config-dir <DIR>  The game's BmGame/Config folder
  -nolauncher         Start the game immediately, without the window
  -h, --help          Show this help";

#[derive(Default)]
struct Args {
    overrides: paths::Overrides,
    no_launcher: bool,
    command: Vec<String>,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<Args>, String> {
    let mut parsed = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut path = || {
            args.next()
                .map(PathBuf::from)
                .ok_or_else(|| format!("{arg} needs a folder"))
        };
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--game-dir" => parsed.overrides.game_dir = Some(path()?),
            "--prefix" => parsed.overrides.prefix = Some(path()?),
            "--config-dir" => parsed.overrides.config_dir = Some(path()?),
            "-nolauncher" => parsed.no_launcher = true,
            // Accepted for compatibility: this port only logs to stderr.
            "-nologs" => {}
            "--" => break,
            other if other.starts_with('-') => return Err(format!("Unknown option {other}")),
            _ => {
                parsed.command.push(arg);
                break;
            }
        }
    }
    parsed.command.extend(args);
    // Options written after %command% end up inside the command.
    parsed.no_launcher |= parsed.command.iter().any(|a| a == "-nolauncher");
    parsed
        .command
        .retain(|a| a != "-nolauncher" && a != "-nologs");
    Ok(Some(parsed))
}

/// Steam's two ways of starting the Windows launcher.
fn is_windows_launcher(arg: &str) -> bool {
    Path::new(arg).file_name().is_some_and(|n| {
        n.eq_ignore_ascii_case("BmLauncher.exe") || n.eq_ignore_ascii_case("RunLauncher.bat")
    })
}

/// The game executable located relative to the launcher named in Steam's command. This works
/// even before the Proton prefix exists, when the rest of the paths cannot be discovered.
fn game_beside_launcher(command: &[String]) -> Option<PathBuf> {
    command
        .iter()
        .filter(|a| is_windows_launcher(a))
        .filter_map(|a| Path::new(a).parent())
        // BmLauncher.exe sits next to the game, RunLauncher.bat in the root folder.
        .flat_map(|dir| {
            ["BatmanAC.exe", "Binaries/Win32/BatmanAC.exe"].map(|exe| paths::resolve(dir, exe))
        })
        .find(|exe| exe.is_file())
}

/// Steam's command points at the Windows launcher; point it at the game instead.
fn redirect_to_game(command: &mut [String], game_exe: &Path) -> bool {
    let mut replaced = false;
    for arg in command {
        if is_windows_launcher(arg) {
            *arg = game_exe.to_string_lossy().into_owned();
            replaced = true;
        }
    }
    replaced
}

fn launch(mut command: Vec<String>, paths: Option<&paths::Paths>) -> Result<(), String> {
    if command.is_empty() {
        return Err("There is no command to run. Use `bmlauncher %command%`.".to_owned());
    }
    let game_exe = paths
        .and_then(paths::Paths::game_exe)
        .or_else(|| game_beside_launcher(&command));
    if let Some(exe) = &game_exe {
        // Steam's default "Play" entry already names the game, and is left as it is.
        redirect_to_game(&mut command, exe);
    } else if command.iter().any(|a| is_windows_launcher(a)) {
        return Err("Could not find 'BatmanAC.exe'.".to_owned());
    }
    let mut process = Command::new(&command[0]);
    process.args(&command[1..]);
    if let Some(dir) = game_exe.as_deref().and_then(Path::parent) {
        process.current_dir(dir);
    }
    eprintln!("Launching: {}", command.join(" "));
    // Replaces this process, so Steam keeps tracking the game. Only returns on failure.
    Err(format!("Could not start the game: {}", process.exec()))
}

/// Plays the launch jingle if a PipeWire, PulseAudio or ALSA player is available.
fn play_startup_sound() {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let Some(path) = dir.map(|d| d.join("bmlauncher-startup.wav")) else {
        return;
    };
    if std::fs::write(&path, include_bytes!("../assets/startup.wav")).is_err() {
        return;
    }
    for player in ["pw-play", "paplay", "aplay"] {
        let status = Command::new(player)
            .arg(&path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if status.is_ok_and(|s| s.success()) {
            break;
        }
    }
    let _ = std::fs::remove_file(path);
}

/// Forwards everything to eframe, keeping a copy of raw key and mouse presses for key binding.
struct InputTap<'a> {
    app: eframe::EframeWinitApplication<'a>,
    shared: ui::Shared,
}

impl ApplicationHandler<eframe::UserEvent> for InputTap<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.app.resumed(event_loop);
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(input) = capture::from_window_event(&event) {
            self.shared.inputs.borrow_mut().push(input);
        }
        self.app.window_event(event_loop, id, event);
    }
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.app.new_events(event_loop, cause);
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: eframe::UserEvent) {
        self.app.user_event(event_loop, event);
    }
    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.app.device_event(event_loop, id, event);
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.app.about_to_wait(event_loop);
    }
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.app.suspended(event_loop);
    }
    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.app.exiting(event_loop);
    }
    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.app.memory_warning(event_loop);
    }
}

/// Shows the window. Returns whether the user asked to start the game.
fn run_window(
    paths: Result<paths::Paths, String>,
    can_launch: bool,
) -> Result<bool, Box<dyn Error>> {
    let icon = image::load_from_memory(include_bytes!("../assets/images/icon.ico"))?.to_rgba8();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("bmlauncher")
            .with_title("City Launcher")
            .with_inner_size([760.0, 860.0])
            .with_min_inner_size([700.0, 520.0])
            .with_icon(Arc::new(egui::IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            })),
        ..Default::default()
    };
    let event_loop = EventLoop::<eframe::UserEvent>::with_user_event().build()?;
    let shared = ui::Shared::default();
    let app_shared = shared.clone();
    let app = eframe::create_native(
        "bmlauncher",
        options,
        Box::new(move |cc| {
            Ok(Box::new(ui::Launcher::new(
                &cc.egui_ctx,
                app_shared,
                paths,
                can_launch,
            )))
        }),
        &event_loop,
    );
    let mut tap = InputTap {
        app,
        shared: shared.clone(),
    };
    event_loop.run_app(&mut tap)?;
    Ok(shared.launch.get())
}

fn run() -> Result<(), String> {
    let Some(args) = parse_args(std::env::args().skip(1))? else {
        println!("{HELP}");
        return Ok(());
    };
    let paths = paths::discover(args.overrides, &args.command);
    let found = paths.as_ref().ok().cloned();

    if args.no_launcher {
        return launch(args.command, found.as_ref());
    }
    let start = run_window(paths, !args.command.is_empty())
        .map_err(|e| format!("Could not open the window: {e}"))?;
    if start {
        play_startup_sound();
        launch(args.command, found.as_ref())?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("bmlauncher: {message}");
            ExitCode::FAILURE
        }
    }
}
