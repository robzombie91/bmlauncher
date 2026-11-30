//! Locating the game folder and the Proton prefix.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const STEAM_APP_ID: &str = "200260";
const GAME_FOLDER: &str = "Batman Arkham City GOTY";

/// Joins `relative` (using `/`) onto `base`, matching existing entries case-insensitively the way
/// Windows would. Components that do not exist yet are used as written.
pub fn resolve(base: &Path, relative: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    for part in relative.split('/') {
        if part == ".." {
            path.pop();
            continue;
        }
        let exact = path.join(part);
        if exact.exists() {
            path = exact;
            continue;
        }
        let found = fs::read_dir(&path).ok().and_then(|entries| {
            entries
                .flatten()
                .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))
        });
        path = found.map_or(exact, |e| e.path());
    }
    path
}

#[derive(Clone, Debug)]
pub struct Paths {
    /// `<game>/Binaries/Win32`, when the game could be found.
    pub game_dir: Option<PathBuf>,
    /// `.../Documents/WB Games/Batman Arkham City GOTY/BmGame/Config`
    pub config_dir: PathBuf,
}

impl Paths {
    pub fn config(&self, name: &str) -> PathBuf {
        resolve(&self.config_dir, name)
    }

    /// A path relative to `Binaries/Win32`.
    pub fn game(&self, relative: &str) -> Option<PathBuf> {
        self.game_dir.as_deref().map(|dir| resolve(dir, relative))
    }

    pub fn game_exe(&self) -> Option<PathBuf> {
        self.game("BatmanAC.exe").filter(|p| p.is_file())
    }
}

#[derive(Default)]
pub struct Overrides {
    pub game_dir: Option<PathBuf>,
    pub prefix: Option<PathBuf>,
    pub config_dir: Option<PathBuf>,
}

pub fn discover(overrides: Overrides, command: &[String]) -> Result<Paths, String> {
    let libraries = steam_libraries();

    let game_dir = match overrides.game_dir {
        Some(dir) => Some(
            normalise_game_dir(&dir)
                .ok_or_else(|| format!("BatmanAC.exe was not found under {}", dir.display()))?,
        ),
        None => command
            .iter()
            .map(Path::new)
            .filter(|p| {
                p.file_name().is_some_and(|n| {
                    let n = n.to_string_lossy();
                    ["BmLauncher.exe", "BatmanAC.exe", "RunLauncher.bat"]
                        .iter()
                        .any(|known| n.eq_ignore_ascii_case(known))
                })
            })
            .find_map(|p| p.parent().and_then(normalise_game_dir))
            .or_else(|| {
                libraries.iter().find_map(|lib| {
                    normalise_game_dir(&lib.join("steamapps/common").join(GAME_FOLDER))
                })
            }),
    };

    if let Some(config_dir) = overrides.config_dir {
        return Ok(Paths {
            game_dir,
            config_dir,
        });
    }

    let prefix = overrides
        .prefix
        .or_else(|| env::var_os("STEAM_COMPAT_DATA_PATH").map(|p| PathBuf::from(p).join("pfx")))
        .or_else(|| {
            libraries
                .iter()
                .map(|lib| {
                    lib.join("steamapps/compatdata")
                        .join(STEAM_APP_ID)
                        .join("pfx")
                })
                .find(|p| p.join("drive_c").is_dir())
        })
        .ok_or("No Proton prefix found. Run the game through Steam once, or pass --prefix.")?;

    let users = prefix.join("drive_c/users");
    if !users.is_dir() {
        return Err(format!(
            "{} is not an initialised Wine/Proton prefix. Run the game once first.",
            prefix.display()
        ));
    }
    let user = wine_user(&users).ok_or("The prefix contains no user profile.")?;
    let config_dir = resolve(
        &user,
        &format!("Documents/WB Games/{GAME_FOLDER}/BmGame/Config"),
    );
    Ok(Paths {
        game_dir,
        config_dir,
    })
}

/// Accepts either the game's root folder or `Binaries/Win32`.
fn normalise_game_dir(dir: &Path) -> Option<PathBuf> {
    [dir.to_path_buf(), resolve(dir, "Binaries/Win32")]
        .into_iter()
        .find(|d| resolve(d, "BatmanAC.exe").is_file())
}

/// Proton always uses `steamuser`; other Wine prefixes use the host user name.
fn wine_user(users: &Path) -> Option<PathBuf> {
    let proton = users.join("steamuser");
    if proton.is_dir() {
        return Some(proton);
    }
    if let Some(name) = env::var_os("USER") {
        let own = users.join(name);
        if own.is_dir() {
            return Some(own);
        }
    }
    fs::read_dir(users)
        .ok()?
        .flatten()
        .find(|e| e.path().is_dir() && e.file_name() != "Public")
        .map(|e| e.path())
}

fn steam_libraries() -> Vec<PathBuf> {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let mut libraries: Vec<PathBuf> = Vec::new();
    for root in [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ] {
        let root = home.join(root);
        let Ok(vdf) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) else {
            continue;
        };
        libraries.push(root);
        // Lines look like:   "path"    "/mnt/games/SteamLibrary"
        libraries.extend(vdf.lines().filter_map(|line| {
            let fields: Vec<&str> = line.split('"').collect();
            (fields.get(1) == Some(&"path"))
                .then(|| fields.get(3).map(PathBuf::from))
                .flatten()
        }));
    }
    libraries.dedup();
    libraries
}
