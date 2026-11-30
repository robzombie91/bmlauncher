# bmlauncher

A native Linux port, in Rust, of the modded *Batman: Arkham City GOTY* launcher
(City Launcher by [Neato](https://neatodev.github.io/CityLauncher/)).

This is an unofficial port of [CityLauncher](https://github.com/neatodev/CityLauncher),
not made or endorsed by its author. See [License](#license).

## Install

```sh
cargo install --path .
```

In Steam, open the game's *Properties → Launch Options* and enter (with your own home path):

```
/home/YOU/.cargo/bin/bmlauncher %command%
```

Pressing **Play** (either launch choice) opens this launcher. **Start Game** runs
`BatmanAC.exe` under the Proton version Steam selected. Add `-nolauncher` after `%command%` to skip the window.

If the game has never been run, there is no Proton prefix to configure yet: press
**Start Game** once, quit, and open the launcher again.

Outside Steam, point it at the files directly (settings only; it cannot start the game):

```sh
bmlauncher --game-dir /path/to/game --prefix /path/to/wineprefix
```

## What it changes

- Config files in the prefix, under `Documents/WB Games/Batman Arkham City GOTY/BmGame/Config`.
  Missing files are created, stock `BmInput.ini` / `UserInput.ini` are replaced with the
  launcher's versions, and files are left read-only after saving.
- `Binaries/Win32/Custom/` command files.
- On start, the DX11 lighting fix replaces two shader caches in `BmGame/CookedPCConsole`
  (originals are kept as `*.orig`).
- "Disable Startup Movies" renames the startup `.swf` files to `.bak`.

## Differences from the original

- Linux-native window with its own layout; no log files (messages go to stderr).
- Resolutions come from the connected displays (`/sys/class/drm`).
- Shader caches are backed up before being replaced.
- A non-numeric framerate limit resets to 60 instead of crashing.
- A Shift binding on the Speedrun key is displayed with its modifier.

## Development

`cargo test` runs against the default config files in a temporary directory.

The `assets/` folder was extracted from `BmLauncher.exe` and is needed to build. It is
excluded from git because it contains third-party and game files.

## License

This project is adapted from [CityLauncher](https://github.com/neatodev/CityLauncher) by
Neato and is shared under the same license,
[Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-nc-sa/4.0/)
(CC BY-NC-SA 4.0). The full text is in [LICENSE](LICENSE).

Changes from the original: the launcher was rewritten in Rust for native Linux, based on the
compiled application. See [Differences from the original](#differences-from-the-original).

The license does not cover the game or its files, which belong to their respective owners.
