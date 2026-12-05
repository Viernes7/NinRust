
<div align="center">
    
# NinRust
    
![NinRust](NinRust.png)

Emulator for NES, SNES, GB (Game Boy), GBC (Game Boy Color), GBA (Game Boy Advance), Mega Drive (Genesis), local multiplayer for 2 players and up to 4 players via LAN (depending on the game). Developed in Rust.

[Download](https://github.com/Viernes7/NinRust/releases/tag/Rar)

    
</div>



An educational, offline multi-system emulator written in Rust (2024 edition) for Windows 10/11 x64.



## Systems

| System | Extensions | Notes |
|---|---|---|
| Game Boy | `.gb` | MBC1, MBC2, MBC3, MBC5, MBC7 and HuC1 controllers. |
| Game Boy Color | `.gbc` | Includes tilt for MBC7 cartridges. |
| NES | `.nes` | NTSC and PAL. Mappers 0, 1, 2, 3, 4, 5, 7, 50, 66, 69 and 71. |
| Game Boy Advance | `.gba` | Emulated BIOS: no BIOS file needed. |
| Mega Drive / Genesis | `.md`, `.gen`, `.bin` | NTSC and PAL. Konami Justifier light gun with the mouse. |
| SNES | `.smc`, `.sfc` | LoROM, HiROM, ExHiROM and the DSP-1 coprocessor. |

ROMs can also be loaded from a `.zip` file.

This is not a fully accurate emulator and not every game works. See the [known limitations](#known-limitations).

## Features

- Start screen with recent games and their thumbnails.
- Save states in 10 slots (0 to 9).
- Automatic saving of battery-backed memory to `.sav` files.
- Gameplay recording and playback (`.rpl`).
- Keyboard and gamepad, with keys configurable per system.
- Two players on the same computer on NES, SNES and Mega Drive.
- Local network (LAN) play on NES, SNES and Mega Drive, for games with more than one player, with an optional password.
- Integer scaling from 1× to 8×, smoothing filter and full screen.
- Windowless mode (`--headless`) for automated testing.

## Requirements

- 64-bit Windows 10 or 11.

To build from source, you also need:

- Rust 1.85 or later, with the `stable-x86_64-pc-windows-msvc` toolchain.
- Visual Studio Build Tools (MSVC v143 and Windows SDK).

The executable links the Microsoft C runtime statically, so you don't need to install the Visual C++ Redistributable.

## Building and running

Run in development mode:

```powershell
cargo run -p ninrust_app
```

Build the optimized version:

```powershell
cargo build --release
```

The executable is placed at `target\release\ninrust.exe` (or inside the folder given by the `CARGO_TARGET_DIR` variable, if set).

To open a game directly:

```powershell
cargo run --release -p ninrust_app -- "C:\path\to\game.nes"
```

The executable is not signed, so Windows SmartScreen may show a warning when you open it on another computer.

## Usage

Open a game with **File → Open ROM…**, by dragging the file onto the window, or from the list of recent games.

### Shortcuts

| Key | Action |
|---|---|
| `Ctrl+O` | Open ROM |
| `P` | Pause or resume |
| `Ctrl+R` | Reset |
| `F11` | Full screen (`Esc` to exit) |
| `Ctrl+M` | Mute |
| `F5` / `F8` | Save / load state |
| `F6` / `F7` | Previous / next slot |
| `F2` | Start or stop a recording |

### Default game controls (player 1)

On all systems, the arrow keys control direction and `Enter` is Start.

| System | Buttons |
|---|---|
| Game Boy, NES | A = `X`, B = `Z`, Select = `Backspace` |
| Game Boy Color | Same as Game Boy. Tilt = `I` `K` `J` `L` (up, down, left, right); tilt jump = `U` |
| Game Boy Advance | Same as Game Boy, plus L = `A` and R = `S` |
| SNES | B = `Z`, A = `X`, Y = `C`, X = `D`, L = `A`, R = `S`, Select = `Backspace` |
| Mega Drive | A = `Z`, B = `X`, C = `C`, X = `A`, Y = `S`, Z = `D`, Mode = `Backspace` |

You can change them in **Options → Configure keys…**. Player 2 has no keys assigned by default. The first two connected gamepads control players 1 and 2.

With the Mega Drive light gun: left button = shoot, right button = Start, middle button (or clicking the black margins) = off-screen shot, which is used to reload.

### Local network play

In the **Multiplayer** menu, one player uses **Host game…** and the others use **Join game…**, either picking the game from the list or typing the IP address. Each computer contributes one player and needs the same game. The default ports are UDP 47160 and TCP 47161. Windows may ask for firewall permission; allow access on private networks only.

Network play has only been tested with automated tests on a single computer (127.0.0.1), not between two real computers.

### Command line

```text
ninrust [OPTIONS] [ROM]
```

| Option | Description |
|---|---|
| `-h`, `--help` | Shows the help |
| `-V`, `--version` | Shows the version |
| `--inspect <folder>` | Lists the ROMs in a folder (used on its own) |
| `--headless` | Runs without a window |
| `--rom <path>` | ROM to load |

The following options only work with `--headless`:

| Option | Description |
|---|---|
| `--frames <n>` | Number of frames to run (60 by default) |
| `--input <file>` | Plays back a recording |
| `--print-hash` | Prints the run report |
| `--dump-frame <file>` | Saves the last frame as PPM |
| `--dump-at <list>` and `--dump-dir <folder>` | Save the specified frames (used together) |
| `--press-start <n>` | Presses Start every `n` frames (cannot be combined with `--input`) |
| `--load-state <file>` | Loads a state before starting (cannot be combined with `--input`) |
| `--save-state <file>` | Saves the state on exit |
| `--serial-out <file>` | Saves the serial port output |
| `--region <auto\|ntsc\|pal>` | NES region |

The optimized version does not open a console, so PowerShell neither waits for it to finish nor shows its output. For command-line use, `cargo run` in development mode is more convenient:

```powershell
cargo run -p ninrust_app -- --headless --rom "C:\path\to\game.gb" --frames 600 --print-hash
```

## Data files

Everything is stored in `%APPDATA%\NinRust\`:

| Path | Contents |
|---|---|
| `config.toml` | Settings (created on first launch) |
| `saves\` | Battery-backed memory (`.sav`) |
| `states\` | Save states |
| `replays\` | Recordings |
| `recent.toml`, `thumbs\` | Recent games and thumbnails |
| `logs\ninrust.log` | Log |

The configuration options are documented in the comments of [config.example.toml](config.example.toml).

## Known limitations

- **SNES:** SuperFX, SA-1, CX4, S-DD1, OBC1, ST010/011/018 and Super Game Boy are not supported. There is no multitap. Some games stay on a black screen.
- **NES:** mappers not listed in the table are rejected. Expansion audio is not emulated.
- **Game Boy:** MBC1M, MMM01, HuC3, MBC6 and the camera are not supported. The MBC3 clock does not advance while the program is closed.
- **Mega Drive:** Sega CD, 32X and the SVP chip are not emulated.
- **Game Boy Advance:** the BIOS sound driver does not work (games that use it are silent), and neither does MultiBoot.
- Mid-scanline effects are not emulated on Game Boy, Game Boy Color and Mega Drive.
- Several window features (menus, full screen, gamepad, network play) have barely been tested by hand.

## Project structure

```text
NinRust/
├── Cargo.toml            Workspace and build profiles
├── config.example.toml   Example configuration
├── .cargo/config.toml    Static linking of the C runtime
└── crates/
    ├── ninrust_core/     Shared types and contracts (System trait, states, recordings)
    ├── ninrust_gb/       Game Boy and Game Boy Color
    ├── ninrust_nes/      NES
    ├── ninrust_gba/      Game Boy Advance
    ├── ninrust_md/       Mega Drive / Genesis
    ├── ninrust_snes/     SNES
    └── ninrust_app/      Desktop application (ninrust binary)
```

Each core depends only on `ninrust_core`. The application uses `eframe`/`egui` (window), `cpal` (audio), `gilrs` (gamepads) and `rfd` (dialogs).

## Development

```powershell
cargo fmt --all -- --check
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

Some tests are marked as ignored because they need ROMs that are not included. Freely distributable test ROMs go in `test_roms\` (ignored by Git); tests that use your own ROMs read the `NINRUST_USER_ROMS` variable.

## ROMs

NinRust does not include any ROMs. Use legally obtained copies or freely distributable ROMs.

## License

MIT. See [LICENSE](LICENSE).
