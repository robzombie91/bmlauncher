//! Startup file checks and the file operations that take effect outside "Apply".

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::paths::{Paths, resolve};
use crate::textfile::{TextFile, set_read_only};

pub const BM_ENGINE: &str = include_str!("../assets/config/BmEngine.ini");
pub const BM_INPUT: &str = include_str!("../assets/config/BmInput.ini");
pub const USER_INPUT: &str = include_str!("../assets/config/UserInput.ini");

const OTHER_CONFIGS: [(&str, &str); 7] = [
    (
        "UserEngine.ini",
        include_str!("../assets/config/UserEngine.ini"),
    ),
    (
        "BmCamera.ini",
        include_str!("../assets/config/BmCamera.ini"),
    ),
    (
        "BmCompat.ini",
        include_str!("../assets/config/BmCompat.ini"),
    ),
    ("BmGame.ini", include_str!("../assets/config/BmGame.ini")),
    (
        "BmLightmass.ini",
        include_str!("../assets/config/BmLightmass.ini"),
    ),
    ("BmUI.ini", include_str!("../assets/config/BmUI.ini")),
    (
        "UserGame.ini",
        include_str!("../assets/config/UserGame.ini"),
    ),
];

const SHADERS: [(&str, &[u8]); 2] = [
    (
        "GlobalShaderCache-PC-D3D-SM3.bin",
        include_bytes!("../assets/shaders/GlobalShaderCache-PC-D3D-SM3.bin"),
    ),
    (
        "GlobalShaderCache-PC-D3D-SM5.bin",
        include_bytes!("../assets/shaders/GlobalShaderCache-PC-D3D-SM5.bin"),
    ),
];

const CATWOMAN: &str = "DLCBundlesInstalled=Catwoman";
const MOVIES: [&str; 2] = ["Startup.swf", "StartupNV.swf"];

/// Creates missing config files and replaces stock input files with the launcher's versions.
pub fn ensure_config_files(paths: &Paths) -> io::Result<()> {
    fs::create_dir_all(&paths.config_dir)?;
    let create_if_missing = |name: &str, contents: &str| -> io::Result<()> {
        let path = paths.config(name);
        if !path.exists() {
            eprintln!("Creating missing {name}");
            fs::write(path, contents)?;
        }
        Ok(())
    };
    create_if_missing("BmEngine.ini", BM_ENGINE)?;
    for (name, contents) in OTHER_CONFIGS {
        create_if_missing(name, contents)?;
    }

    // A file shorter than the launcher's template is the game's stock version.
    for (name, contents, minimum_lines) in [
        ("UserInput.ini", USER_INPUT, 111),
        ("BmInput.ini", BM_INPUT, 718),
    ] {
        let path = paths.config(name);
        let replace = match TextFile::read(&path) {
            Ok(file) => file.lines.len() < minimum_lines,
            Err(e) if e.kind() == io::ErrorKind::NotFound => true,
            Err(e) => return Err(e),
        };
        if replace {
            eprintln!("Installing the launcher's {name}");
            set_read_only(&path, false)?;
            fs::write(&path, contents)?;
        }
    }
    Ok(())
}

/// The `exec`-able command files that live next to the game executable.
pub fn ensure_custom_files(paths: &Paths) -> io::Result<()> {
    if paths.game_exe().is_none() {
        return Ok(());
    }
    let Some(dir) = paths.game("Custom") else {
        return Ok(());
    };
    fs::create_dir_all(&dir)?;
    for (name, contents) in [
        (
            "center_camera.txt",
            include_str!("../assets/custom/center_camera.txt"),
        ),
        (
            "custom_commands.txt",
            include_str!("../assets/custom/custom_commands.txt"),
        ),
    ] {
        let path = resolve(&dir, name);
        if !path.exists() {
            fs::write(path, contents)?;
        }
    }
    Ok(())
}

/// Replaces the shader caches that cause the DX11 lighting bug. Unlike the original, the files
/// being replaced are first copied to `*.orig`.
pub fn fix_lighting(paths: &Paths) -> io::Result<()> {
    if paths.game_exe().is_none() {
        return Ok(());
    }
    let cooked = |name: &str| paths.game(&format!("../../BmGame/CookedPCConsole/{name}"));
    let Some(sm5) = cooked(SHADERS[1].0) else {
        return Ok(());
    };
    match fs::metadata(&sm5) {
        Ok(meta) if meta.len() != SHADERS[1].1.len() as u64 => {}
        _ => return Ok(()),
    }
    for (name, contents) in SHADERS {
        let Some(path) = cooked(name) else { continue };
        let backup = path.with_file_name(format!("{name}.orig"));
        if path.exists() && !backup.exists() {
            fs::copy(&path, backup)?;
        }
        set_read_only(&path, false)?;
        fs::write(path, contents)?;
    }
    eprintln!("Replaced the shader caches that cause the DX11 lighting bug");
    Ok(())
}

fn movie_paths(paths: &Paths) -> Option<[(PathBuf, PathBuf); 2]> {
    let movie = |name: &str| paths.game(&format!("../../BmGame/Movies/{name}"));
    let pair = |name: &str| Some((movie(name)?, movie(&format!("{name}.bak"))?));
    Some([pair(MOVIES[0])?, pair(MOVIES[1])?])
}

/// Returns whether the startup movies are currently disabled.
pub fn intro_disabled(paths: &Paths) -> io::Result<bool> {
    let Some(movies) = movie_paths(paths) else {
        return Ok(false);
    };
    // Both copies present means the game files were restored: the backups are stale.
    if movies
        .iter()
        .all(|(live, bak)| live.exists() && bak.exists())
    {
        for (_, bak) in &movies {
            fs::remove_file(bak)?;
        }
        return Ok(false);
    }
    Ok(movies.iter().all(|(_, bak)| bak.exists()))
}

pub fn set_intro_disabled(paths: &Paths, disabled: bool) -> io::Result<()> {
    if paths.game_exe().is_none() || intro_disabled(paths)? == disabled {
        return Ok(());
    }
    let Some(movies) = movie_paths(paths) else {
        return Ok(());
    };
    for (live, bak) in movies {
        let (from, to) = if disabled { (live, bak) } else { (bak, live) };
        if from.exists() {
            fs::rename(from, to)?;
        }
    }
    Ok(())
}

pub fn catwoman_enabled(paths: &Paths) -> io::Result<bool> {
    let file = TextFile::read(&paths.config("BmGame.ini"))?;
    Ok(file.lines.iter().any(|l| l == CATWOMAN))
}

pub fn set_catwoman(paths: &Paths, enabled: bool) -> io::Result<()> {
    let path = paths.config("BmGame.ini");
    let mut file = TextFile::read(&path)?;
    for line in &mut file.lines {
        if line.contains(CATWOMAN) {
            // The `\\` prefix is how the original launcher comments the entry out.
            *line = if enabled {
                CATWOMAN.to_owned()
            } else {
                format!(r"\\{CATWOMAN}")
            };
        }
    }
    file.write(&path)
}

/// "Manual mode": make the configs writable so they can be edited by hand.
pub fn unlock_configs(paths: &Paths) -> io::Result<()> {
    for name in ["BmEngine.ini", "UserEngine.ini", "BmInput.ini"] {
        set_read_only(&paths.config(name), false)?;
    }
    Ok(())
}
