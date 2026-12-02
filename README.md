# NinRust

Educational, offline, multi-system emulator written in Rust (edition 2024) for Windows 10/11 x64.

Planned systems, completed one at a time: Game Boy, Game Boy Color, NES, Game Boy Advance, Mega Drive / Genesis, SNES.

> Status: Phase 1 (project skeleton and minimal frontend). No emulation core is available yet.

## Requirements

- Rust stable, toolchain `stable-x86_64-pc-windows-msvc`
- Visual Studio Build Tools (MSVC v143 + Windows SDK)

## Build and run

```powershell
cargo run -p ninrust_app
```

Release build (`target\release\ninrust.exe`):

```powershell
cargo build --release
```

## Checks

```powershell
cargo fmt --all -- --check
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

## ROMs

NinRust does not include any ROM. Use your own legally obtained ROMs or freely distributable test ROMs.
Freely distributable test ROMs go in `test_roms\` (ignored by Git).

## License

MIT. See [LICENSE](LICENSE).
