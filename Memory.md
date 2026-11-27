# Memory.md — NinRust

Documento de estado del proyecto. Se actualiza al cierre de cada fase.

## 1. Resumen del programa

NinRust es un emulador educativo, sin conexión y multisistema, escrito en Rust para Windows 10/11 x64. Los sistemas previstos, que se completan uno por uno y en este orden, son: Game Boy (GB), Game Boy Color (GBC), NES, Game Boy Advance (GBA), Mega Drive (MD) y SNES.

Estado actual: las Fases F2 a F6 están terminadas. F6 añade el núcleo NES en `ninrust_nes` (CPU 2A03, PPU 2C02/2C07 (NTSC y PAL), APU con DMC, mandos y mapeadores 0, 1, 2, 3, 4, 5, 7, 50, 66, 69 y 71); las 53 ROM NES del usuario cargan y muestran gráficos correctos. F5 añade el modo Game Boy Color (CGB) para los cartuchos con indicador CGB 0x80 o 0xC0: paletas de color, dos bancos de VRAM, ocho bancos de WRAM, doble velocidad, HDMA y los controladores MBC3 (con reloj RTC) y MBC5; Bomberman Quest llega a su pantalla de título en color. F3 añade estados guardados en ranuras 0–9 (F5 guarda, F8 carga, F6/F7 cambian de ranura, menú "State"), archivos `.sav` automáticos de la RAM de batería y las opciones headless `--load-state`/`--save-state`. F4 añade repeticiones `.rpl` (estado inicial más la entrada de cada fotograma): grabación con F2 o el menú "Replay" de la GUI, reproducción desde ese menú y reproducción headless con `--input`, con resultado determinista. Además del esqueleto del frontend de F1 (línea de comandos, configuración, carga de ROM y ZIP, hilo de emulación, audio, entrada y GUI con eframe/egui), existe el núcleo Game Boy en `ninrust_gb` (modelos DMG y CGB), que ejecuta juegos reales: Super Mario Land y Final Fantasy Adventure (DMG) y Bomberman Quest (CGB) se verificaron hasta la pantalla de título. Los cartuchos sin indicador CGB se ejecutan en modo DMG con cuatro tonos de gris y reportan `GameBoy`; los que tienen el bit 7 del indicador activo se ejecutan en modo CGB y reportan `GameBoyColor`. `emu::factory::create_system` crea el núcleo para GB, GBC y NES; para GBA, Mega Drive y SNES devuelve `CoreUnavailable`.

## 2. Entorno del programa

### Herramientas

| Elemento | Valor |
|---|---|
| `rustc` | 1.98.1 (48a229cea 2026-09-01) |
| `cargo` | 1.98.1 (797e8a9bc 2026-08-05) |
| Toolchain | `stable-x86_64-pc-windows-msvc` |
| Edición | 2024 |
| `rust-version` | `"1.85"` (en `[workspace.package]`) |
| Resolver del workspace | `"3"` |
| Licencia | MIT |
| `rustfmt.toml` | `edition = "2024"`, `max_width = 100`, `newline_style = "Unix"`, `use_field_init_shorthand = true` |

Perfiles (`Cargo.toml` raíz):

- `[profile.dev]`: `incremental = true`, `opt-level = 1`.
- `[profile.dev.package."*"]`: `opt-level = 3` (dependencias optimizadas en depuración).
- `[profile.release]`: `codegen-units = 1`, `lto = true`, `opt-level = 3`, `strip = true`, `panic = "abort"`.

Requisito adicional de compilación: Visual Studio Build Tools (MSVC v143 + Windows SDK).

### Crates principales (versiones exactas de `Cargo.lock`)

| Crate | Versión | Rol |
|---|---|---|
| `eframe` | 0.32.3 | Ventana nativa y bucle de la aplicación (egui). |
| `cpal` | 0.18.2 | Salida de audio (stream f32 del dispositivo por defecto). |
| `gilrs` | 0.11.2 | Lectura de mandos. |
| `rfd` | 0.17.2 | Diálogo nativo de apertura de archivos. |
| `ringbuf` | 0.6.0 | Cola SPSC de audio entre el hilo de emulación y el callback de cpal. |
| `serde` | 1.0.229 | Serialización de la configuración (`derive`). |
| `toml` | 1.2.3 | Lectura y escritura de `config.toml`. |
| `zip` | 7.3.0 | Extracción de ROM desde ZIP (sin características por defecto, solo `deflate`). |
| `thiserror` | 2.0.21 | Derivación de los tipos de error (`ninrust_core` y `ninrust_app`). |

El crate `ninrust_gb` depende únicamente de `ninrust_core` (sin dependencias externas).

Las versiones mayores más recientes de `eframe` (0.37, exige Rust 1.95), `rfd` (0.18, exige 1.92) y `zip` (9.x, exige 1.89) NO se usaron deliberadamente, porque el límite `rust-version = "1.85"` del workspace no las admite.

### Variables de entorno y rutas

- `CARGO_TARGET_DIR=C:\tuyo_t` está definida en esta máquina: la salida de compilación va a `C:\tuyo_t\debug\ninrust.exe` o `C:\tuyo_t\release\ninrust.exe`, no a `target\`. No se redefine desde Bash: una ruta mal escapada crea una carpeta dentro del repositorio.
- Datos de ejecución en `%APPDATA%\NinRust\`: `config.toml`, `config.toml.bak` (copia al reparar una configuración inválida), `saves\`, `states\`, `replays\` (`<rom>-<segundos unix>.rpl`) y `logs\ninrust.log`.
- `NINRUST_USER_ROMS` apunta a la carpeta de ROM del usuario; la usan las pruebas `#[ignore]` (por ejemplo en `inspect.rs`).
- `test_roms/gb/` (ignorada por Git; ROM de libre distribución): `cpu_instrs.gb`, `instr_timing.gb`, `mem_timing.gb` (blargg, repositorio retrio/gb-test-roms), `dmg-acid2.gb` y `dmg-acid2-reference.png` (mattcurrie/dmg-acid2 v1.0), y `dmg-acid2-reference.shades` (23040 bytes, índice de tono 0–3 por píxel), generado desde el PNG con .NET System.Drawing porque el proyecto no tiene dependencia de decodificación PNG. Para F5: `cgb-acid2.gbc` (mattcurrie/cgb-acid2 v1.1, licencia MIT), `cgb-acid2-reference.png` y `cgb-acid2-reference.rgb` (69 120 bytes, RGB888 por píxel), generado del mismo modo.
- `test_roms/nes/` (ignorada por Git; ROM de libre distribución, repositorio christopherpow/nes-test-roms): `nestest.nes` y `nestest.log`, `all_instrs.nes`, `instr_timing.nes`, `ppu_vbl_nmi.nes`, `apu_test.nes`, `cpu_interrupts.nes` y `mmc3_1-clocking.nes` a `mmc3_6-MMC3_alt.nes` (blargg).

### Comandos

```powershell
cargo run -p ninrust_app
cargo build --release
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace -- --ignored
cargo test -p ninrust_gb --release -- --ignored --nocapture --test-threads=1   # blargg + acid2 + API System
cargo test -p ninrust_nes --release --test nestest --test blargg -- --ignored --test-threads=1   # nestest + blargg NES
ninrust --headless --rom test_roms\gb\cpu_instrs.gb --frames 4000 --serial-out out.txt --print-hash
```

Modos de la línea de comandos del binario `ninrust`:

```powershell
ninrust [ROM]                                  # GUI, con ROM opcional
ninrust --headless --frames N [--print-hash] [--dump-frame ruta.ppm] [--serial-out ruta]
ninrust --headless --rom juego.gb --input partida.rpl --print-hash   # reproduce la repetición completa
ninrust --inspect <carpeta>                    # inventario de cabeceras (solo lectura)
ninrust --help | --version
```

(`cargo run -p ninrust_app -- <argumentos>` pasa los argumentos al binario.)

## 3. Arquitectura actual

### Árbol del workspace

```
NinRust/
├── Cargo.toml            Workspace (resolver 3, perfiles, versión 0.1.0).
├── Cargo.lock            Versiones resueltas.
├── config.example.toml   Ejemplo documentado de configuración.
├── README.md, rustfmt.toml, .gitignore
└── crates/
    ├── ninrust_core/     Contratos puros compartidos (sin E/S ni hilos).
    ├── ninrust_gb/       Núcleo Game Boy (modelos DMG y CGB). Depende solo de ninrust_core.
    ├── ninrust_nes/      Núcleo NES (NTSC y PAL). Depende solo de ninrust_core.
    └── ninrust_app/      Frontend de escritorio (lib `ninrust_app` + binario `ninrust`).
```

### `crates/ninrust_core/src/`

| Archivo | Descripción |
|---|---|
| `lib.rs` | Declara módulos y reexporta los tipos públicos del contrato. |
| `audio.rs` | Convención de audio común: estéreo intercalado i16 y conversión a f32. |
| `crc32.rs` | CRC-32 IEEE (tabla constante), en una pasada o incremental. |
| `error.rs` | `CoreError` y `CoreResult` para núcleos y formatos compartidos. |
| `input.rs` | Botones del mando y estado de entrada por fotograma para hasta cuatro jugadores. |
| `region.rs` | Región de vídeo/mercado de un juego, con `Display`. |
| `replay.rs` | Contenedor de repetición `NRPL` v1: estado inicial completo y máscaras de botones por fotograma y jugador. |
| `rom_info.rs` | `RomImage`: ROM validada (tamaño máximo 64 MiB) con nombre, sistema y CRC-32. |
| `state_format.rs` | Contenedor versionado little-endian de estados guardados (cabecera `NRST` de 16 bytes, CRC-32 de ROM, longitud de carga) más `StateWriter` y `StateReader` para serializar campos primitivos, bloques y bytes con comprobación de límites. Es el contrato de formato en disco. |
| `system.rs` | Trait `System` que implementa cada núcleo, `SystemKind` y `SystemInfo`. |
| `test_pattern.rs` | Núcleo falso determinista (160x144, barras, cuadrado móvil, tono de 440 Hz) con estados guardables. |
| `video.rs` | `FrameBuffer` RGBA8 con acceso seguro a píxeles, CRC-32 y volcado PPM. |

### `crates/ninrust_gb/`

Modelo de tiempo: la CPU SM83 avanza con precisión de ciclo de máquina (M-cycle) a través de `CpuBus`. Cada lectura, escritura o `tick` del bus avanza primero un M-cycle, en este orden: temporizador, puerto serie, DMA de OAM, PPU y APU; después realiza el acceso. `GameBoy::run_frame` se detiene al llegar al V-blank o, con el LCD apagado, tras 17 556 M-cycles de vídeo (`Bus::video_cycles`); el límite duro es el doble. En doble velocidad CGB, CPU, temporizador, puerto serie y DMA de OAM avanzan en cada M-cycle de CPU, mientras que PPU, APU, RTC del cartucho y `video_cycles` avanzan uno de cada dos (tiempo real constante).

| Archivo | Descripción |
|---|---|
| `Cargo.toml` | Manifiesto; solo depende de `ninrust_core`. |
| `src/lib.rs` | Declara módulos y reexporta `GameBoy` y `Model`. |
| `src/model.rs` | `Model` (DMG o CGB) elegido por el indicador CGB de la cabecera. |
| `src/gameboy.rs` | `GameBoy`: implementa `System`, elige el modelo, estados guardados (versión 1 DMG, 2 CGB) y reinicio conservando la RAM de batería. |
| `src/bus.rs` | Mapa de memoria y registros de E/S de ambos modelos, avance por M-cycle con doble velocidad (PPU, APU y RTC a mitad de ritmo), KEY1 y cambio de velocidad, encaminamiento de VBK y paletas a la PPU, ejecución de bloques HDMA con su espera, implementación de `CpuBus` y estado completo (bloque CGB añadido solo en CGB). |
| `src/bus_tests.rs` | Pruebas del bus: WRAM y bancos, registros CGB, doble velocidad, HDMA y longitud del estado DMG. |
| `src/wram.rs` | `Wram`: 8 KiB en DMG, 32 KiB con banco SVBK en CGB, con eco. |
| `src/hdma.rs` | `Hdma`: registros HDMA1-HDMA5, transferencias general y por H-blank; el bus copia. |
| `src/interrupts.rs` | Bits, direcciones IF/IE, vectores y prioridad de interrupciones. |
| `src/joypad.rs` | Registro de joypad (0xFF00) y conversión desde `InputState`. |
| `src/serial.rs` | Puerto serie sin compañero; acumula bytes transmitidos. |
| `src/timer.rs` | DIV, TIMA, TMA y TAC con evento DIV para la APU. |
| `src/dma.rs` | Transferencia DMA de OAM (0xFF46). |
| `src/state.rs` | Ayuda interna de lectura de bloques de tamaño exacto. |
| `src/cpu/mod.rs` | `Cpu`: paso de instrucción, interrupciones, HALT y estado guardable. |
| `src/cpu/bus.rs` | Trait `CpuBus`: contrato CPU-bus. |
| `src/cpu/decode.rs` | Decodificación y ejecución de opcodes. |
| `src/cpu/registers.rs` | Registros, banderas y valores tras el arranque DMG y CGB (A = 0x11). |
| `src/cpu/tests_cgb.rs` | Pruebas de registros CGB y de STOP con cambio de velocidad. |
| `src/cpu/ops_alu.rs`, `ops_bit.rs`, `ops_jump.rs`, `ops_load.rs`, `ops_misc.rs` | Operaciones ALU, bits, saltos, cargas y HALT/STOP. |
| `src/cpu/test_bus.rs`, `tests_alu.rs`, `tests_cycles.rs`, `tests_flow.rs` | Bus de prueba y pruebas unitarias de la CPU. |
| `src/cartridge/mod.rs` | `Cartridge`: ROM, RAM externa, controlador y RAM de batería. |
| `src/cartridge/header.rs` | Análisis de cabecera y selección de `MbcKind`. |
| `src/cartridge/tests.rs` | Pruebas de cartuchos. |
| `src/cartridge/tests_mbc.rs` | Pruebas de MBC3, RTC y MBC5. |
| `src/mbc/mod.rs` | Enum `Mbc` que despacha a `RomOnly`, `Mbc1`, `Mbc2`, `Mbc3` y `Mbc5`, incluido el acceso al RTC. |
| `src/mbc/rom_only.rs`, `mbc1.rs`, `mbc2.rs` | Controladores de bancos. |
| `src/mbc/mbc3.rs` | MBC3: banco de ROM de 7 bits, bancos de RAM, selección y cierre del RTC. |
| `src/mbc/mbc5.rs` | MBC5: banco de ROM de 9 bits (el 0 seleccionable), 16 bancos de RAM, rumble. |
| `src/mbc/rtc.rs` | Reloj del MBC3 avanzado por tiempo emulado, sin reloj del sistema. |
| `src/ppu/mod.rs` | `Ppu` de ambos modelos: VRAM (uno o dos bancos), OAM, registros LCD, temporización por línea de 456 puntos, STAT, aviso de inicio de H-blank, renderizado de línea al inicio del modo 3 (DMG o CGB), presentación del fotograma y estado guardado con bloque CGB añadido solo en CGB. |
| `src/ppu/cgb.rs` | Renderizado de línea CGB: atributos del mapa, sprites con banco y paleta, prioridades. |
| `src/ppu/cgb_regs.rs` | Registros CGB de la PPU: VBK, BCPS/BCPD y OCPS/OCPD. |
| `src/ppu/tests_cgb.rs` | Pruebas CGB de la PPU: bancos, paletas, atributos, prioridades, estado y H-blank. |
| `src/ppu/modes.rs` | Constantes de línea, modos y línea STAT. |
| `src/ppu/registers.rs` | Registros LCDC, STAT, scroll, paletas y ventana. |
| `src/ppu/background.rs`, `sprites.rs`, `palette.rs` | Fondo y ventana DMG, sprites DMG, paleta de tonos y conversión RGB555. |
| `src/ppu/tests.rs` | Pruebas unitarias de la PPU: modos, STAT, fondo, ventana, sprites, estado guardado y renderizado. |
| `src/apu/mod.rs` | `Apu`: registros NR10–NR52, cuatro canales, mezcla y muestras a 48 000 Hz. |
| `src/apu/square.rs`, `wave.rs`, `noise.rs` | Canales de onda cuadrada (con barrido), onda y ruido. |
| `src/apu/envelope.rs`, `length.rs`, `frame_sequencer.rs`, `mixer.rs` | Envolvente, contador de longitud, secuenciador de fotogramas y mezclador. |
| `src/apu/tests.rs` | Pruebas unitarias de la APU. |
| `tests/blargg.rs` | Valida cpu_instrs, instr_timing y mem_timing por salida serie (`#[ignore]`). |
| `tests/acid2.rs` | Compara dmg-acid2 con la referencia `.shades` (`#[ignore]`). |
| `tests/cgb_acid2.rs` | Compara cgb-acid2 en modo CGB con la referencia `.rgb` (`#[ignore]`). |
| `tests/system.rs` | Pruebas de la API `System`: información, estados por modelo, reinicio y cartuchos GBC. |
| `tests/state.rs` | Ida y vuelta de estados con ROM reales (`#[ignore]`) y seguimiento de RAM de batería modificada con ROM sintética. |
| `tests/replay.rs` | Repeticiones con ROM reales (`#[ignore]`): mismo CRC y audio, rechazo de otra ROM y archivo de muestra. |

### `crates/ninrust_nes/`

Modelo de tiempo: la CPU 2A03 dirige la máquina. Cada lectura o escritura de `CpuBus` es un ciclo de CPU: el bus avanza la PPU tres puntos (dos antes del acceso y uno después, constantes `READ_PRE_DOTS` y `WRITE_PRE_DOTS`), luego la APU un ciclo y el mapeador un ciclo M2 (`cpu_cycle`). Después detecta el flanco de NMI y desplaza las líneas de interrupción: `interrupts()` devuelve las líneas anteriores al último ciclo (sondeo en el penúltimo ciclo). La línea IRQ de la APU se muestrea antes de su `tick`. El DMA de OAM (513/514 ciclos) se ejecuta dentro de la escritura a $4014; el DMA del DMC detiene la CPU cuatro ciclos al inicio de una lectura. La PPU accede a CHR y nametables mediante `PpuBus`, implementado por `Cartridge`, que posee la VRAM de nametables porque el mapeador controla el espejado. `Nes::run_frame` se detiene al aviso de fotograma (línea 241, punto 1), con un límite de 3 × 29 781 ciclos.

| Archivo | Descripción |
|---|---|
| `Cargo.toml` | Manifiesto; solo depende de `ninrust_core`. |
| `src/lib.rs` | Documenta el modelo de tiempo y propiedad, declara módulos y reexporta `Nes`. |
| `src/region.rs` | `Region` (NTSC/PAL): reloj, líneas, tasa de fotogramas y nombres. |
| `src/ppu/tests_pal.rs`, `src/apu/tests_pal.rs`, `tests/region.rs` | Pruebas PAL de PPU (312 líneas, sin salto), APU (tablas y frame counter) y máquina completa (ciclos por fotograma, estados entre regiones). |
| `src/nes.rs` | `Nes`: implementa `System`, estados (versión 1), reinicio conservando la RAM de batería y botón de reset (`soft_reset`). |
| `src/bus.rs` | `Bus`: mapa de memoria de CPU, RAM de 2 KiB, bus abierto, avance por ciclo de PPU, APU y mapeador, NMI e IRQ. |
| `src/bus/dma.rs` | DMA de OAM y DMA del DMC con sus ciclos de espera. |
| `src/bus/state.rs` | Guardado y carga del estado del bus completo. |
| `src/bus/tests.rs` | Pruebas del bus: espejos, bus abierto, DMA, flanco de NMI, retardo de IRQ y mandos. |
| `src/joypad.rs` | `Joypads`: dos mandos estándar, registro de desplazamiento por $4016/$4017 y estado guardable. |
| `src/cpu/mod.rs` | `Cpu`: paso por instrucción, sondeo de interrupciones, reset de 7 ciclos y JAM. |
| `src/cpu/bus.rs` | Trait `CpuBus` e `InterruptLines`: contrato CPU-bus, un ciclo por acceso. |
| `src/cpu/registers.rs`, `state.rs` | Registros, constantes de banderas y estado guardable. |
| `src/cpu/decode.rs`, `addressing.rs` | Tabla de 256 opcodes (oficiales y no oficiales) y modos de direccionamiento con lecturas fantasma. |
| `src/cpu/ops_alu.rs`, `ops_unofficial.rs`, `ops_flow.rs`, `ops_stack.rs` | Operaciones aritméticas, no oficiales, saltos y ramas, y pila. |
| `src/cpu/interrupts.rs` | Secuencias BRK, IRQ y NMI con secuestro de vector por NMI. |
| `src/cpu/test_bus.rs`, `tests_*.rs` | Bus plano de prueba y pruebas unitarias de la CPU. |
| `src/ppu/mod.rs` | `Ppu`: 341 × 262 puntos, VBlank y NMI, salto del punto impar y fotograma RGBA de 256 × 240. |
| `src/ppu/bus.rs` | Trait `PpuBus` y `FetchKind`: acceso de la PPU a CHR y nametables. |
| `src/ppu/registers.rs` | Registros $2000-$2007, búfer de lectura, latch de bus abierto y supresión de VBlank. |
| `src/ppu/scroll.rs`, `background.rs`, `sprites.rs` | Scroll loopy, búsquedas de fondo y evaluación y búsqueda de sprites por punto. |
| `src/ppu/render.rs`, `palette.rs` | Composición de píxel, sprite 0 y paleta 2C02 con escala de grises y énfasis. |
| `src/ppu/state.rs` | Estado guardable de la PPU. |
| `src/ppu/test_bus.rs`, `tests_*.rs` | Bus de prueba y pruebas de búsquedas, A12, registros, temporización, render y estado. |
| `src/apu/mod.rs` | `Apu`: registros, frame counter, mezcla no lineal, IRQ, petición de DMA del DMC y muestras a 48 000 Hz. |
| `src/apu/pulse.rs`, `triangle.rs`, `noise.rs`, `dmc.rs` | Canales de pulso, triángulo, ruido y DMC. |
| `src/apu/envelope.rs`, `sweep.rs`, `length.rs`, `frame_counter.rs`, `tables.rs` | Unidades comunes, secuenciador de 4/5 pasos y tablas de periodos y longitudes. |
| `src/apu/mixer.rs`, `resampler.rs` | Mezclador no lineal y remuestreo a la tasa de salida. |
| `src/apu/tests.rs`, `tests_system.rs` | Pruebas unitarias y de integración de la APU. |
| `src/cartridge/mod.rs` | `Cartridge`: cabecera, memoria y mapeador; implementa `PpuBus`, RAM de batería y estado. |
| `src/cartridge/header.rs` | Análisis de cabecera iNES y NES 2.0, trainer y tamaños de RAM. |
| `src/cartridge/test_support.rs`, `tests.rs`, `tests_header.rs` | Constructor de ROM sintéticas y pruebas de cartucho y cabecera. |
| `src/mapper/mod.rs` | Enum `Mapper` con despacho por `match` (macro `dispatch!`) y lista `SUPPORTED`. |
| `src/mapper/board.rs` | Trait `Board` y `MapperConfig`: contrato de los mapeadores. |
| `src/mapper/memory.rs`, `mirroring.rs` | `CartMemory` (PRG, CHR, PRG RAM, VRAM de nametables) y `Mirroring`. |
| `src/mapper/nrom.rs`, `uxrom.rs`, `cnrom.rs`, `axrom.rs`, `gxrom.rs`, `camerica.rs` | Mapeadores 0, 2, 3, 7, 66 y 71. |
| `src/mapper/mmc1.rs` | Mapeador 1 (MMC1). Registro serie de cinco escrituras con reinicio por bit 7, ignorando escrituras en ciclos consecutivos; modos de PRG de 16/32 KiB, CHR de 4/8 KiB, espejado y variante SUROM (bit de CHR como banco de PRG de 256 KiB) con RAM de PRG conmutable. |
| `src/mapper/mmc3.rs`, `mmc3/tests.rs` | Mapeador 4 (MMC3 Sharp): bancos, IRQ por flanco de A12 con filtro M2; en la fase de sprites el contador avanza una vez por línea. |
| `src/mapper/mmc5/` | Mapeador 5 (MMC5): PRG, CHR (con sprites 8x8 usa el último juego escrito, A o B; `uses_set_b(kind)`), nametables con ExRAM, detección de línea, IRQ, pantalla dividida y pruebas; sin audio. |
| `src/mapper/fme7.rs`, `mapper50.rs` | Mapeador 69 (Sunsoft FME-7, sin audio 5B) y 50 (multijuego con IRQ). |
| `tests/nestest.rs` | Compara la traza de nestest con `nestest.log` (`#[ignore]`). |
| `tests/blargg.rs` | ROM blargg por el protocolo $6000/$6004 (`#[ignore]`). |
| `tests/system.rs` | Pruebas de la API `System`: tipo, información, determinismo, estados, reinicio y `Send`. |

**Región PAL (2A07/2C07).** `Region { Ntsc, Pal }` (`src/region.rs`) concentra reloj de CPU (1 789 772,73 / 1 662 607,03 Hz), 262 / 312 líneas, línea de prerender (261 / 311) y tasa de fotogramas (60,0988 / 50,007 Hz). `Nes::new` es siempre NTSC; el frontend decide la región y llama a `Nes::with_region`. El bus reparte los puntos de PPU con un acumulador fraccionario (NTSC: 3 por ciclo; PAL: 16 por cada 5 ciclos, patrón 3,3,3,3,4; siempre 2 puntos antes del acceso y el resto después). PAL: sin salto de punto en fotogramas impares, énfasis rojo/verde (bits 5/6 de PPUMASK) intercambiado, tablas PAL de ruido y DMC, temporización PAL del frame counter y reloj PAL en el remuestreador. Estados: sin cambiar `STATE_VERSION`; los estados NTSC son idénticos byte a byte a los anteriores y los PAL añaden un trailer de 2 bytes (etiqueta 0x50 y fase de puntos). Un estado de otra región se carga igualmente (la máquina conserva su región; los índices de ruido/DMC se conservan y las posiciones se acotan), pero la repetición o el estado no seguirá siendo exacto.

### `crates/ninrust_app/src/`

| Archivo | Descripción |
|---|---|
| `main.rs` | Punto de entrada: llama a `ninrust_app::run` y traduce el resultado a `ExitCode`. |
| `lib.rs` | Declara módulos y despacha el comando de la CLI (ayuda, versión, inspect, headless, GUI). |
| `error.rs` | `AppError` único del frontend y alias `AppResult`. |
| `cli.rs` | Analizador de argumentos de línea de comandos (`std::env::args_os`). |
| `logging.rs` | Registro mínimo a stderr y a archivo (`ninrust.log`), solo con `std`. |
| `texts.rs` | Cadenas visibles al usuario y mensajes de uso, en inglés. |
| `headless.rs` | Ejecución sin ventana con ROM real o patrón de prueba, estado o repetición opcional al inicio, guardado de estado e informe de CRC, audio y serie. |
| `inspect.rs` | Inventario de cabeceras de ROM de una carpeta (`--inspect`), de solo lectura. |
| `audio/mod.rs` | Declara el módulo de audio y las constantes de mensaje de error de dispositivo. |
| `audio/control.rs` | Volumen y silencio atómicos compartidos entre la UI y el callback de audio. |
| `audio/output.rs` | Stream cpal, cola `ringbuf` y `AudioSink` (productor) con remuestreo y mapeo de canales. |
| `audio/resampler.rs` | Remuestreador de interpolación lineal para audio estéreo intercalado. |
| `config/mod.rs` | Reexporta el modelo y el almacenamiento de la configuración. |
| `config/model.rs` | Modelo serde de la configuración (vídeo, audio, rutas, teclas GB) con saneamiento. |
| `config/storage.rs` | Carga, creación, reparación con copia `.bak` y guardado de `config.toml`. |
| `emu/mod.rs` | Declara y reexporta hilo, comandos, ritmo, persistencia y fábrica de núcleos. |
| `emu/battery.rs` | `BatterySaver`: escribe la RAM de batería modificada en el `.sav` cada 60 fotogramas y al cerrar. |
| `emu/command.rs` | Mensajes `EmuCommand` (UI a emulación) y `EmuEvent` (emulación a UI). |
| `emu/state_io.rs` | Escritura y restauración de archivos de estado de un `System`. |
| `emu/replay_run.rs` | `Recorder` (graba estado inicial y entradas, escribe el `.rpl`) y `Player` (carga y entrega entradas). |
| `rom/region.rs` | Detección de región NES: cabecera NES 2.0 (byte 12) o iNES (byte 9 con relleno limpio), lista mínima de CRC PAL conocidos (Knight Rider) y etiquetas del nombre `(E)`, `(Europe)`, `(PAL)`, `(A)`, `(G)`, `(F)`, `(S)`, `(I)`, `(UK)`...; las etiquetas NTSC (`(U)`, `(UE)`) ganan. Por defecto NTSC. |
| `config/region.rs` | `RegionChoice` (Auto/NTSC/PAL) por juego; se guarda en `config.toml` como `[region_overrides]` con el CRC-32 de la ROM como clave. |
| `ui/region_ui.rs` | Submenú Emulation > Region (NES), etiqueta de región en la barra de menús y título de ventana `[PAL]`/`[NTSC]`. Cambiarla reinicia el juego. `--region auto|ntsc|pal` en modo headless. |
| `emu/factory.rs` | Crea el núcleo para una ROM cargada: `GameBoy` para GB y GBC; el patrón de prueba sigue disponible. |
| `emu/pacing.rs` | Funciones puras de ritmo: `FramePacer` por reloj y criterio por ocupación de la cola de audio. |
| `emu/thread.rs` | Hilo `ninrust-emu`, su `EmuHandle`, el fotograma compartido y la ejecución de comandos de estado, batería, grabación y reproducción. |
| `emu/thread_tests.rs` | Pruebas del hilo: pausa, cierre, estados, ranura vacía, volcado del `.sav`, grabación y reproducción. |
| `input/mod.rs` | Declara los módulos de entrada. |
| `input/gamepad.rs` | Sondeo de mandos con gilrs; el primer mando conectado controla al jugador 0. |
| `input/keyboard.rs` | Muestreo del teclado de egui a `InputState` según los atajos de botones. |
| `input/mapping.rs` | Asociación pura entre nombres de tecla configurados y botones de Game Boy. |
| `rom/mod.rs` | Declara y reexporta carga y detección de ROM. |
| `rom/detect.rs` | Detección del sistema por firma y extensión; enum `CartridgeHeader`. |
| `rom/header_gb.rs` | Analizador de cabecera Game Boy / Game Boy Color. |
| `rom/header_gba.rs` | Analizador de cabecera Game Boy Advance. |
| `rom/header_md.rs` | Analizador de cabecera Mega Drive / Genesis. |
| `rom/header_nes.rs` | Analizador de cabecera iNES / NES 2.0. |
| `rom/header_snes.rs` | Analizador de cabecera SNES por puntuación de candidatos (LoROM, HiROM, ExHiROM). |
| `rom/loader.rs` | Carga ROM planas o ZIP en `RomImage` con su cabecera. |
| `rom/zip_reader.rs` | Extrae una ROM de un ZIP en memoria. |
| `storage/mod.rs` | Declara los ayudantes de almacenamiento persistente. |
| `storage/atomic.rs` | Escritura atómica (archivo `.tmp` y renombrado) y lectura opcional de archivos. |
| `storage/paths.rs` | Rutas de datos de aplicación y saneamiento de nombres de archivo. |
| `ui/mod.rs` | Declara la GUI y abre la ventana principal con `run_gui`. |
| `ui/app.rs` | Aplicación eframe: conecta entrada, sesión, menú, pantalla y atajos. |
| `ui/dialogs.rs` | Diálogos nativos de archivo (rfd) con filtro de extensiones. |
| `ui/fullscreen.rs` | Conmutación de pantalla completa y su reflejo en la configuración. |
| `ui/key_setup.rs` | Ventana "Configure keys" para Game Boy con captura de tecla. |
| `ui/menu_bar.rs` | Barra de menús; dibuja y devuelve los `MenuCommand` elegidos. |
| `ui/messages.rs` | Lista de mensajes acotada mostrada en la parte inferior de la ventana. |
| `ui/replay_ui.rs` | Indicadores de grabación y reproducción, avisos de sus eventos y acciones del menú "Replay". |
| `ui/screen.rs` | Subida de textura del fotograma y dibujo con escala entera. |
| `ui/session.rs` | Servicios de arranque y cierre: rutas, configuración, audio, hilo de emulación, `.sav` y ranura activa. |
| `ui/shortcuts.rs` | Atajos de teclado globales y tabla acción-atajo. |
| `ui/theme.rs` | Tema oscuro y paleta de colores. |

### Modelo de hilos

- Hilo de UI: ejecuta eframe/egui (`NinRustApp::update` en cada fotograma, con `request_repaint`). Es propietario del `AudioOutput`, que mantiene vivo el stream de cpal; al soltarlo se detiene el audio. Muestrea teclado y mando y envía `EmuCommand::SetInput`.
- Hilo de emulación `ninrust-emu`: creado por `EmuHandle::spawn`; es propietario del `Box<dyn System>` (`System: Send`) y del `AudioSink`. Ejecuta fotogramas en ráfagas de hasta 3 y procesa comandos entre ráfagas.
- Callback de cpal: hilo de audio del sistema; consume el consumidor `ringbuf` y aplica la ganancia de `AudioControl` (atómica).
- Comandos: canal `mpsc` UI a emulación (`SetInput`, `Pause`, `Resume`, `Reset`, `SaveState`, `LoadState`, `StartRecording`, `StopRecording`, `PlayReplay`, `Quit`); canal `mpsc` de eventos en sentido inverso (`EmuEvent`). La E/S de estados, del `.sav` y de los `.rpl` ocurre en el hilo de emulación.
- Repeticiones: la grabación toma `save_state` al empezar y anota la entrada realmente usada en cada fotograma; se escribe al detenerla, al llenarse (24 h) o al cerrar el hilo. Durante la reproducción la entrada sale del `.rpl` y la entrada en vivo se ignora; al agotarse se vuelve a la entrada en vivo. `Reset`, `LoadState`, `StartRecording` y `PlayReplay` terminan primero la grabación y la reproducción activas. Mientras se reproduce, el indicador de RAM de batería modificada se descarta sin escribir el `.sav`.
- Batería: la UI lee el `.sav` antes de crear el hilo, y solo después de detener el hilo anterior (que vuelca su `.sav` al terminar). El hilo comprueba la RAM modificada cada 60 fotogramas y la vuelca en todas sus salidas.
- Fotograma compartido: `Arc<Mutex<SharedFrame>>`; el hilo de emulación copia el fotograma terminado y la UI lo lee con `EmuHandle::with_frame` para subir la textura. El bloqueo tolera envenenamiento.
- Audio: cola SPSC `ringbuf` (`HeapRb<f32>`) con capacidad igual a 4 veces la longitud objetivo; el productor nunca bloquea y descarta lo que no cabe.
- Ritmo: con audio disponible, el hilo ejecuta un fotograma cuando la ocupación de la cola cae por debajo del objetivo (`audio_needs_frame`; espera de 1 ms en caso contrario). Sin dispositivo de audio, usa `FramePacer` basado en reloj con esperas de hasta 5 ms. En pausa sondea comandos cada 50 ms.
- Cierre: `EmuHandle::shutdown` envía `Quit` y hace `join`; también se invoca en `Drop`.

## 4. Tipos y funciones

Solo se listan elementos `pub`. Los getters triviales se agrupan.

### `ninrust_core`

**`lib.rs`**: sin elementos propios; reexporta los tipos de los módulos siguientes.

**`audio.rs`**
- `AUDIO_CHANNELS` (const): número de canales de audio del contrato (2).
- `sample_to_f32(s)`: convierte una muestra i16 a f32 normalizado.

**`crc32.rs`**
- `struct Crc32Hasher`: acumulador incremental de CRC-32.
- `Crc32Hasher::new`, `update`, `finish`: crea el acumulador, añade bytes y devuelve el CRC acumulado.
- `crc32(data)`: calcula el CRC-32 de un bloque completo.

**`error.rs`**
- `enum CoreError`: errores de cabecera, cartucho, tamaño de ROM, estados y repeticiones (`InvalidReplay`).
- `type CoreResult<T>`: alias de `Result` con `CoreError`.

**`input.rs`**
- `MAX_PLAYERS` (const): número máximo de jugadores (4).
- `enum Button`: 15 botones lógicos (direcciones, A/B/C/X/Y/Z, L/R, Select/Start/Mode).
- `Button::ALL` (const): lista de todos los botones.
- `Button::bit`, `name`: máscara de bit del botón y nombre legible.
- `struct InputState`: máscaras de botones por jugador.
- `InputState::new`, `press`, `release`, `set`: crea el estado y cambia botones, ignorando jugadores fuera de rango.
- `InputState::is_pressed`, `mask`, `set_mask`, `clear`: consulta o sustituye la máscara de un jugador y limpia todo.

**`region.rs`**
- `enum Region`: `Ntsc`, `Pal`, `NtscJ`.

**`replay.rs`** (contrato de formato: no modificar sin versionar)
- `REPLAY_MAGIC`, `REPLAY_VERSION`, `MAX_REPLAY_FRAMES` (const): marca `NRPL`, versión 1 y límite de 24 h a 60 fps.
- `struct Replay`: jugadores, estado inicial y entradas por fotograma.
- `Replay::new(players, start_state)`: crea una repetición vacía; los jugadores se limitan a 1–4.
- `Replay::players`, `start_state`, `frames`, `frame(i)`, `len`, `is_empty`: getters de jugadores, estado inicial y fotogramas.
- `Replay::push(input)`: añade un fotograma con solo los jugadores guardados; `false` si está llena.
- `Replay::encode`, `decode(data)`: serializan y validan (marca, versión, cabecera, longitud y tamaño exacto) con `InvalidReplay`.

**`rom_info.rs`**
- `MAX_ROM_SIZE` (const): tamaño máximo admitido de ROM (64 MiB).
- `struct RomImage`: ROM validada con nombre, sistema, datos y CRC-32.
- `RomImage::new(name, kind, data)`: valida el tamaño y calcula el CRC-32; devuelve `CoreResult`.
- `RomImage::name`, `kind`, `data`, `crc32`, `len`, `is_empty`: getters de los campos y del tamaño.

**`state_format.rs`** (contrato de formato: no modificar sin versionar)
- `STATE_MAGIC`, `STATE_HEADER_LEN` (const): marca `NRST` y longitud de 16 bytes de la cabecera del estado.
- `struct StateHeader`: versión, sistema, CRC-32 de ROM y longitud de carga.
- `encode_state(kind, version, rom_crc32, payload)`: serializa un estado con cabecera y carga; define el formato en disco.
- `decode_state(data, kind, version, rom_crc32)`: valida marca, versión, sistema y ROM, y devuelve la carga o un `CoreError`.
- `struct StateWriter`: búfer de escritura de campos little-endian.
- `StateWriter::new`, `into_bytes`: crea el escritor y entrega los bytes acumulados.
- `StateWriter::write_u8`, `write_u16`, `write_u32`, `write_u64`, `write_i16`, `write_i32`, `write_bool`: añaden valores primitivos.
- `StateWriter::write_bytes`, `write_blob`: añaden bytes crudos o un bloque con prefijo de longitud.
- `struct StateReader<'a>`: lector con comprobación de límites sobre un segmento de bytes.
- `StateReader::new`, `remaining`, `is_finished`: crea el lector y consulta los bytes restantes.
- `StateReader::read_u8`, `read_u16`, `read_u32`, `read_u64`, `read_i16`, `read_i32`, `read_bool`: leen primitivos o fallan con `StateCorrupted`.
- `StateReader::read_bytes`, `read_blob`, `read_into`: leen bytes crudos, un bloque con prefijo o rellenan un búfer.

**`system.rs`**
- `enum SystemKind`: `GameBoy`, `GameBoyColor`, `Nes`, `GameBoyAdvance`, `MegaDrive`, `Snes`.
- `SystemKind::ALL` (const): los seis sistemas en orden de desarrollo.
- `SystemKind::display_name`, `extensions`: nombre visible y extensiones de ROM asociadas.
- `SystemKind::to_u8`, `from_u8`: identificador numérico estable para el formato de estado.
- `struct SystemInfo`: sistema, resolución, tasa de fotogramas, tasa de audio y botones.
- `trait System: Send`: contrato de un núcleo de emulación.
- Métodos requeridos de `System`: `info`, `reset`, `run_frame(input)`, `frame`, `drain_audio(out)`, `save_state`, `load_state(data)`.
- Métodos opcionales de `System`: `battery_ram`, `load_battery_ram`, `take_battery_dirty`, `drain_serial` (por defecto vacíos o `false`).
- `System::take_battery_dirty`: indica si la RAM de batería se escribió desde la última llamada y borra el indicador; `load_battery_ram` no lo activa.

**`test_pattern.rs`**
- `struct TestPatternSystem`: núcleo falso determinista que implementa `System`.
- `TestPatternSystem::new` y `Default`: crea el sistema en estado inicial.

**`video.rs`**
- `struct FrameBuffer`: búfer de fotograma RGBA8 con ancho y alto.
- `FrameBuffer::new`, `width`, `height`, `pixels`, `pixels_mut`: crea el búfer (negro opaco) y da acceso a dimensiones y bytes.
- `FrameBuffer::set_pixel`, `pixel`, `fill`: escribe, lee o rellena píxeles; fuera de rango es seguro.
- `FrameBuffer::crc32`, `to_ppm`: huella del contenido y volcado en formato PPM.

### `ninrust_gb`

**`lib.rs`**: reexporta `GameBoy` y `Model`; declara los módulos públicos.

**`model.rs`**
- `enum Model`: `Dmg` (predeterminado) o `Cgb`.
- `Model::from_cgb_flag(flag)`: `Cgb` si el bit 7 del indicador está activo.
- `Model::is_cgb`: indica si el modelo es CGB.

**`gameboy.rs`**
- `SAMPLE_RATE` (const): tasa de audio de salida (48 000 Hz).
- `FRAME_M_CYCLES` (const): M-cycles de vídeo por fotograma (17 556).
- `STATE_VERSION` (const): versión de la carga de estado DMG (1).
- `CGB_STATE_VERSION` (const): versión de la carga de estado CGB (2).
- `struct GameBoy`: máquina completa; implementa `System`.
- `GameBoy::new(rom)`: crea la máquina; elige DMG o CGB por el indicador de la cabecera.
- `GameBoy::new_with_rom_bytes(name, bytes)`: construye una máquina desde bytes, para pruebas.
- `GameBoy::model`: modelo emulado.
- `impl System`: `info`, `reset` (conserva la RAM de batería), `run_frame`, `frame`, `drain_audio`, `save_state`, `load_state`, `battery_ram`, `load_battery_ram`, `take_battery_dirty` (solo con batería), `drain_serial`.

**`bus.rs`**
- `struct Bus`: bus del sistema; posee todos los componentes salvo la CPU; implementa `CpuBus`.
- `Bus::new(cartridge, sample_rate)`: crea el bus en el estado posterior al arranque DMG.
- `Bus::with_model(cartridge, sample_rate, model)`: crea el bus para el modelo indicado.
- `Bus::model`, `double_speed`: modelo y estado de la doble velocidad.
- `Bus::video_cycles`: M-cycles a velocidad normal, base de los fotogramas.
- `Bus::peek`, `cycles`: lectura sin consumir ciclo y contador de M-cycles de CPU.
- `Bus::set_input`, `drain_serial`: aplica la entrada y entrega bytes serie.
- `Bus::ppu`, `ppu_mut`, `apu_mut`, `cartridge`, `cartridge_mut`: acceso a componentes.
- `Bus::save_state`, `load_state`: serializa y restaura todos los componentes.

**`interrupts.rs`**
- `IF_ADDR`, `IE_ADDR` (const): direcciones de IF e IE.
- `VBLANK`, `STAT`, `TIMER`, `SERIAL`, `JOYPAD`, `ALL` (const): máscaras de interrupción.
- `vector(bit)`: vector de salto de una interrupción.
- `highest_priority(pending)`: bit pendiente de mayor prioridad.

**`joypad.rs`**
- `struct Joypad`: registro 0xFF00 con selección de filas.
- `Joypad::new`, `read`, `write`: crea, lee y escribe el registro.
- `Joypad::set_input(input)`: aplica `InputState`; devuelve si se solicita interrupción.
- `Joypad::save_state`, `load_state`: estado guardable.

**`serial.rs`**
- `struct Serial`: puerto serie sin compañero.
- `Serial::new`, `read`, `write`: crea y accede a SB y SC.
- `Serial::tick`: avanza un M-cycle; devuelve si dispara la interrupción.
- `Serial::drain_output(out)`: entrega los bytes transmitidos.
- `Serial::save_state`, `load_state`: estado guardable.

**`timer.rs`**
- `struct TimerOutput`: indicadores `irq` y `div_apu_event` de un ciclo.
- `struct Timer`: DIV, TIMA, TMA y TAC.
- `Timer::new`, `tick`, `read`, `write`: crea, avanza un M-cycle y accede a registros.
- `Timer::set_double_speed(on)`: mueve el evento DIV-APU del bit 12 al 13.
- `Timer::save_state`, `load_state`: estado guardable.

**`wram.rs`**
- `struct Wram`: RAM de trabajo, 8 o 32 KiB.
- `Wram::new(cgb)`, `read`, `write`: crea y accede a 0xC000-0xFDFF con eco.
- `Wram::read_svbk`, `write_svbk`, `bank`, `set_bank`: registro SVBK y banco activo.
- `Wram::bytes`, `bytes_mut`: memoria completa, para el estado guardado.

**`hdma.rs`**
- `BLOCK` (const): bytes por bloque HDMA (16).
- `struct Hdma`: origen, destino, actividad y bloques restantes.
- `Hdma::new`, `write_reg`, `read5`, `is_active`: crea y accede a HDMA1-HDMA5.
- `Hdma::src`, `dst`, `advance_block`: dirección actual y avance tras copiar un bloque.
- `Hdma::start_general`, `start_hblank`, `cancel`: inicia o detiene una transferencia.
- `Hdma::state`, `set_state`: estado guardable como tupla.

**`dma.rs`**
- `struct OamDma`: transferencia DMA hacia OAM.
- `OamDma::new`, `read`, `write`, `is_active`: crea, accede a 0xFF46 y consulta actividad.
- `OamDma::step`: avanza un M-cycle; devuelve índice y dirección de origen.
- `OamDma::save_state`, `load_state`: estado guardable.

**`cpu/`**
- `trait CpuBus`: contrato de la CPU con el bus (`read`, `write`, `tick`, `pending_interrupts`, `acknowledge_interrupt` y `speed_switch`, predeterminado `false`).
- `struct Cpu`: CPU SM83 con registros e indicadores IME, HALT y bloqueo.
- `Cpu::new`, `ime`, `is_halted`, `is_locked`: crea la CPU y consulta su estado.
- `Cpu::for_model(model)`: crea la CPU con los registros posteriores al arranque del modelo.
- `Cpu::step(bus)`: ejecuta una interrupción, un ciclo en espera o una instrucción.
- `Cpu::save_state`, `load_state`: estado guardable.
- `struct Registers`: registros de 8 y 16 bits, `a`–`l`, `sp`, `pc`.
- `FLAG_Z`, `FLAG_N`, `FLAG_H`, `FLAG_C` (const): máscaras de bandera.
- `Registers::post_boot_dmg`, `post_boot_cgb`: valores tras el arranque DMG y CGB.
- `Registers::af`, `bc`, `de`, `hl`, `set_af`, `set_bc`, `set_de`, `set_hl`: pares de registros.
- `Registers::flag`, `set_flag`, `set_flags`: consulta y fija banderas.

**`cartridge/`**
- `enum MbcKind`: `RomOnly`, `Mbc1`, `Mbc2`, `Mbc3`, `Mbc5`.
- `struct CartridgeHeader`: título, indicador CGB, tipo, tamaños y checksum.
- `header::parse(rom)`: analiza la cabecera; un checksum erróneo se informa, no se rechaza.
- `CartridgeHeader::mbc_kind`: controlador soportado; MBC1M y otros tipos fallan.
- `CartridgeHeader::has_battery`, `has_rtc`, `has_rumble`: batería, reloj (0x0F, 0x10) y rumble (0x1C-0x1E).
- `struct Cartridge`: ROM, RAM y controlador de bancos.
- `Cartridge::new(rom)`: construye el cartucho desde bytes.
- `Cartridge::read_rom`, `write_rom`, `read_ram`, `write_ram`: acceso a ROM, registros del MBC y RAM.
- `Cartridge::header`, `has_battery`: cabecera y presencia de batería.
- `Cartridge::battery_ram`, `load_battery_ram`: lee o restaura la RAM de batería.
- `Cartridge::take_ram_dirty`: devuelve y limpia el indicador de RAM modificada (las escrituras al RTC no lo activan).
- `Cartridge::tick_rtc`: avanza el RTC un M-cycle a velocidad normal; sin reloj no hace nada.
- `Cartridge::save_state`, `load_state`: estado guardable.

**`mbc/`**
- `enum Mbc`: `RomOnly`, `Mbc1`, `Mbc2`, `Mbc3` o `Mbc5`.
- `struct RomOnly`, `Mbc1`, `Mbc2`, `Mbc3`, `Mbc5`: controladores de bancos de cada tipo.
- `rom_offset`, `ram_offset`, `ram_enabled`, `write_register`, `save_state`, `load_state`: contrato común de los controladores; `RomOnly` no tiene `write_register`.
- `Mbc::read_rtc`, `write_rtc`, `tick_rtc`: acceso al RTC cuando está seleccionado; solo MBC3 responde.
- `Mbc3::new(ram_size, has_rtc)`, `Mbc5::new(ram_size, rumble)`: crean los controladores.
- `rtc::TICKS_PER_SECOND` (const): M-cycles por segundo emulado (1 048 576).
- `struct Rtc`: segundos, minutos, horas, días, alto y copia cerrada.
- `Rtc::new`, `tick`, `latch`, `read(reg)`, `write(reg, value)`, `save_state`, `load_state`: reloj, cierre y registros 0x08-0x0C.

**`ppu/`**
- `SCREEN_WIDTH`, `SCREEN_HEIGHT` (const): 160 y 144.
- `struct Ppu`: VRAM, OAM, registros LCD y renderizador por línea.
- `Ppu::new`, `frame`, `take_frame_ready`: crea, entrega el fotograma y consume el aviso de fotograma listo.
- `Ppu::with_model(model)`: crea la PPU DMG o CGB (dos bancos de VRAM y paletas).
- `Ppu::take_hblank_entry`: consume el aviso de entrada en H-blank (líneas 0-143), usado por HDMA.
- `Ppu::read_vram`, `write_vram`, `read_oam`, `write_oam`, `write_oam_dma`: acceso a memoria de vídeo.
- `Ppu::read_register`, `write_register`: acceso a los registros LCD.
- `Ppu::tick`: avanza un M-cycle; devuelve las interrupciones solicitadas.
- `Ppu::save_state`, `load_state`: estado guardable.
- `palette::DMG_SHADES` (const): tonos RGBA de los cuatro niveles.
- `palette::map_color(palette, color)`: aplica una paleta DMG a un índice de color.
- `palette::rgb555_to_rgba(color)`: convierte un color CGB a RGBA con `(c<<3)|(c>>2)`.

**`apu/`**
- `struct Apu`: cuatro canales, secuenciador de fotogramas y mezclador.
- `Apu::new(sample_rate)`, `sample_rate`: crea y consulta la tasa.
- `Apu::read`, `write`: acceso a los registros de sonido y a la RAM de onda.
- `Apu::tick`: avanza un M-cycle.
- `Apu::div_event`: recibe el evento de DIV del temporizador.
- `Apu::drain_samples(out)`: entrega muestras i16 estéreo.
- `Apu::save_state`, `load_state`: estado guardable.

### `ninrust_nes`

**`lib.rs`**: reexporta `Nes`; declara los módulos públicos.

**`nes.rs`**
- `SAMPLE_RATE` (const): tasa de audio de salida (48 000 Hz).
- `FRAME_CYCLES` (const): ciclos de CPU por fotograma (29 781).
- `STATE_VERSION` (const): versión de la carga de estado NES (1).
- `struct Nes`: máquina completa; implementa `System`.
- `Nes::new(rom)`: crea la máquina; rechaza ROM de otros sistemas.
- `Nes::new_with_rom_bytes(name, bytes)`: construye una máquina desde bytes, para pruebas.
- `Nes::soft_reset`: botón de reset; conserva RAM.
- `Nes::peek(addr)`, `bus`: lectura sin efectos y acceso al bus, para pruebas.
- `impl System`: `info` (256 × 240, 60,0988 Hz), `reset`, `run_frame`, `frame`, `drain_audio`, `save_state`, `load_state`, `battery_ram`, `load_battery_ram`, `take_battery_dirty`.

**`bus.rs`**
- `struct Bus`: posee RAM, PPU, APU, cartucho y mandos; implementa `CpuBus`.
- `Bus::new(cart, sample_rate)`: crea el bus.
- `Bus::ppu`, `ppu_mut`, `apu`, `apu_mut`, `cart`, `cart_mut`: acceso a componentes.
- `Bus::cycles`, `set_input`, `soft_reset`, `peek`: ciclos, entrada, reset y lectura sin efectos.
- `Bus::save_state`, `load_state`: estado guardable.

**`joypad.rs`**
- `struct Joypads`: dos mandos (A, B, Select, Start, arriba, abajo, izquierda, derecha).
- `Joypads::new`, `set_input`, `write_strobe`, `read(port)`, `save_state`, `load_state`.

**`cpu/`**
- `struct InterruptLines`: niveles de NMI e IRQ.
- `trait CpuBus`: `read`, `write` (un ciclo cada uno), `interrupts`, `acknowledge_nmi`.
- `struct Registers`, `FLAG_*` (const): registros y bits de P.
- `struct Cpu`: CPU 2A03 sin modo decimal.
- `Cpu::new`, `reset(bus)`, `step(bus)`: crea, reset de 7 ciclos y una instrucción o interrupción.
- `Cpu::registers`, `registers_mut`, `cycles`, `set_cycles`, `is_jammed`, `save_state`, `load_state`.

**`ppu/`**
- `enum FetchKind`: búsqueda de fondo, sprite o CPU.
- `trait PpuBus`: `ppu_read`, `ppu_write`, `set_address` (vigilancia de A12).
- `SCREEN_WIDTH`, `SCREEN_HEIGHT` (const): 256 y 240.
- `struct Ppu`: PPU 2C02 (NTSC) o 2C07 (PAL).
- `Ppu::new`, `reset`, `tick(bus)`: crea, reset y avance de un punto.
- `Ppu::cpu_read(reg, bus)`, `cpu_write(reg, value, bus)`, `write_oam_dma(value)`: registros y DMA.
- `Ppu::nmi_line`, `take_frame_ready`, `frame`, `scanline`, `dot`, `frame_count`, `rendering_enabled`.
- `Ppu::save_state`, `load_state`: estado guardable.

**`apu/`**
- `CPU_CLOCK_NTSC` (const): 1 789 772,7 Hz.
- `struct Apu`: cinco canales, frame counter, mezclador y remuestreo.
- `Apu::new(sample_rate)`, `sample_rate`, `reset`, `write`, `read_status`, `tick`.
- `Apu::irq_line`, `dmc_dma_request`, `dmc_dma_complete(value)`: IRQ y DMA del DMC.
- `Apu::drain_samples(out)`, `save_state`, `load_state`.

**`cartridge/`**
- `struct CartridgeHeader`: tamaños, mapeador, submapeador, espejado, batería, trainer y NES 2.0.
- `header::parse(rom)`, `CartridgeHeader::prg_offset`: análisis y desplazamiento de PRG.
- `struct Cartridge`: cabecera, memoria y mapeador; implementa `PpuBus`.
- `Cartridge::new(rom)`, `header`, `mirroring`: crea y consulta.
- `Cartridge::cpu_read` (`None` es bus abierto), `cpu_write`, `snoop_ppu_register`, `cpu_cycle`, `irq_pending`.
- `Cartridge::has_battery`, `battery_ram`, `load_battery_ram`, `take_ram_dirty`, `save_state`, `load_state`.

**`mapper/`**
- `SUPPORTED` (const): mapeadores 0, 1, 2, 3, 4, 5, 7, 50, 66, 69 y 71.
- `default_prg_ram_len(number)`: 64 KiB para MMC5, 8 KiB para el resto.
- `struct MapperConfig`: número, submapeador, espejado, tamaños y batería.
- `trait Board`: acceso CPU, CHR, nametables, vigilancia de A12, `notify_fetch(addr, kind: FetchKind)` (por defecto llama a `notify_address`; la envía `Mapper` desde `Cartridge::ppu_read`), espionaje de registros PPU, ciclo M2, IRQ y estado.
- `enum Mapper`, `Mapper::new(config)`: placa concreta; rechaza números desconocidos.
- `struct CartMemory`, `CIRAM_SIZE`: memoria del cartucho con lectura y escritura por bancos.
- `enum Mirroring`, `NAMETABLE_SIZE`: espejado de nametables e índice en VRAM.
- Cada placa expone `new(config)` e implementa `Board`.

### `ninrust_app`

**`main.rs`**: sin elementos públicos; función `main` que devuelve `ExitCode`.

**`lib.rs`**
- `run()`: analiza la línea de comandos y ejecuta ayuda, versión, inspect, headless o GUI.

**`error.rs`**
- `enum AppError`: errores de E/S, núcleo, ZIP, sistema, configuración, audio, vídeo y uso.
- `AppError::io(path, source)`: construye un error de E/S asociado a una ruta.
- `type AppResult<T>`: alias de `Result` con `AppError`.

**`cli.rs`**
- `struct HeadlessOptions`: ROM, fotogramas (`frames_explicit` indica `--frames` explícito), repetición, volcados, hash, serie y estados.
- `enum Command`: `Gui`, `Headless`, `Inspect`, `Help`, `Version`.
- `usage()`: devuelve el texto de ayuda.
- `parse(args)`: analiza los argumentos y devuelve el `Command` o un error de uso; `--input` con `--load-state` es error de uso.

**`logging.rs`**
- `info`, `warn`, `error`: escriben una línea con prefijo a stderr y al archivo si está iniciado.
- `init_file(dir)`: crea la carpeta y empieza a duplicar el registro en `ninrust.log`; solo surte efecto la primera vez.

**`texts.rs`**
- Constantes `APP_NAME`, `APP_VERSION`, `GUI_NOT_AVAILABLE`, `ROM_LOADING_NOT_AVAILABLE`, `REPLAY_NOT_AVAILABLE`, `INSPECT_ALONE`, `TWO_ROMS`, `FRAMES_ZERO`, `USAGE`, `WINDOW_TITLE`, `ABOUT_TEXT`, `KEY_SETUP_TITLE`, `KEY_CAPTURE_HINT`, `OPEN_ROM_TITLE`: textos fijos.
- `unknown_flag`, `missing_value`, `bad_number`, `needs_headless`, `audio_unavailable`, `gamepad_unavailable`, `rom_loaded`, `unknown_key`: construyen mensajes parametrizados.
- `state_saved`, `state_loaded`, `state_slot_empty`, `state_slot_selected`, `state_failed`, `battery_save_failed`, `battery_load_failed`: mensajes de persistencia (F3).
- `OPEN_REPLAY_TITLE`, `RECORDING_STARTED`, `INPUT_WITH_LOAD_STATE` (const): título del diálogo, aviso de grabación y error de uso (F4).
- `recording_saved(path, frames, crc)`, `playback_started`, `playback_finished`, `replay_failed`: mensajes de repetición con fotogramas y CRC final (F4).

**`headless.rs`**
- `struct HeadlessReport`: fotogramas, CRC del último fotograma, muestras de audio y bytes serie.
- `run_system(system, opts)`: carga `--load-state` o el estado inicial de `--input`, ejecuta los fotogramas, vuelca y guarda `--save-state`.
- Con `--input` se ejecutan los fotogramas de la repetición salvo `--frames` explícito; los fotogramas sobrantes usan entrada vacía.
- `run(opts)`: modo headless; con `--rom` carga la ROM y crea su núcleo, sin ella usa `TestPatternSystem`.
- `format_report(report)`: formatea el informe como cuatro líneas `clave=valor`.

**`inspect.rs`**
- `struct InspectInfo`: sistema, tamaño, CRC-32 y resumen de cabecera de una ROM.
- `struct InspectEntry`: ruta relativa y resultado del análisis.
- `inspect_dir(dir)`: recorre la carpeta y devuelve las entradas y el número de errores.
- `format_entry(entry)`: formatea una entrada como línea de texto.
- `run(dir)`: imprime el inventario y el resumen por sistema.

**`audio/mod.rs`**
- `NO_DEVICE`, `NO_F32_FORMAT` (const): mensajes de dispositivo ausente o sin formato f32.

**`audio/control.rs`**
- `struct AudioControl`: volumen y silencio compartidos de forma atómica.
- `AudioControl::new`, `set_volume`, `volume`, `set_muted`, `is_muted`: crea el control y lee o fija volumen y silencio.
- `AudioControl::gain`: ganancia efectiva (cero si está en silencio).

**`audio/output.rs`**
- `struct AudioOutput`: stream cpal abierto; al soltarlo se detiene el audio.
- `AudioOutput::device_rate`, `channels`, `control`: tasa y canales del dispositivo y control compartido.
- `struct AudioSink`: lado productor de la cola, con remuestreo y mapeo de canales.
- `AudioSink::push(samples)`: remuestrea y encola muestras i16 estéreo; descarta lo que no cabe, sin bloquear.
- `AudioSink::queued_samples`, `target_samples`: muestras en cola y longitud objetivo de la cola.
- `open(source_rate, latency_ms, control)`: abre el dispositivo por defecto y devuelve el stream y el sink.

**`audio/resampler.rs`**
- `struct Resampler`: remuestreador lineal con estado entre llamadas.
- `Resampler::new(src_rate, dst_rate)`: crea el remuestreador.
- `Resampler::process(input, out)`: convierte estéreo i16 intercalado a f32 intercalado a la tasa de destino.

**`config/model.rs`**
- `struct Config`: raíz de la configuración (vídeo, audio, rutas, entrada).
- `struct VideoConfig`: escala entera, pantalla completa y suavizado.
- `struct AudioConfig`: volumen, silencio y latencia en milisegundos.
- `struct PathsConfig`: carpeta de guardados y última carpeta de ROM.
- `struct InputConfig`: asignaciones de teclas por sistema.
- `struct GameBoyKeys`: nombre de tecla para cada botón de Game Boy.
- `Config::sanitize`: corrige valores fuera de rango y devuelve avisos legibles.

**`config/storage.rs`**
- `struct LoadedConfig`: configuración utilizable y avisos.
- `parse_config(text)`: interpreta texto TOML; el error es el texto del fallo.
- `load_or_create(path)`: carga la configuración, la crea si falta o la repara con copia `.bak` si es inválida.
- `save_config(path, config)`: guarda la configuración en TOML.

**`emu/battery.rs`**
- `CHECK_INTERVAL_FRAMES` (const): fotogramas entre comprobaciones de la RAM de batería (60).
- `struct BatterySaver`: ruta del `.sav`, contador e indicadores de reintento y fallo.
- `BatterySaver::new`, `path`, `is_failing`: crea el guardador, da la ruta e indica si la última escritura falló.
- `BatterySaver::on_frame(system)`, `flush(system)`: comprueban cada 60 fotogramas o al momento y escriben si hay cambios o reintento.

**`emu/command.rs`**
- `enum EmuCommand`: `SetInput`, `Pause`, `Resume`, `Reset`, `SaveState{slot,path}`, `LoadState{slot,path}`, `StartRecording{path}`, `StopRecording`, `PlayReplay{path}`, `Quit`.
- `enum EmuEvent`: `Error`, `Notice`, `StateSaved`, `StateLoaded`, `RecordingStarted`, `RecordingSaved{path,frames,frame_crc32}`, `PlaybackStarted{frames}`, `PlaybackFinished{frames,frame_crc32}`.

**`emu/state_io.rs`**
- `save_to(system, path)`: escribe el estado de forma atómica.
- `load_from(system, path)`: restaura el estado; `Ok(false)` si el archivo no existe.

**`emu/replay_run.rs`**
- `struct Recorder`: grabación en curso con ruta de destino.
- `Recorder::start(system, path)`, `record(input)`: toman el estado inicial y anotan una entrada; `record` devuelve `false` si está llena.
- `Recorder::finish(system)`: escribe el `.rpl` de forma atómica y devuelve `Recorded`.
- `struct Recorded`: ruta, fotogramas y CRC del último fotograma.
- `struct Player`: reproducción en curso.
- `Player::open(path)`, `new(replay)`, `start(system)`: leen el `.rpl` y cargan su estado inicial en el sistema.
- `Player::total`, `next_input`, `played`: fotogramas totales, siguiente entrada (`None` al agotarse) y fotogramas reproducidos.

**`emu/factory.rs`**
- `create_system(rom)`: crea `GameBoy` para GB y GBC y `Nes` para NES; devuelve `CoreUnavailable` para GBA, MD y SNES.
- `test_pattern()`: devuelve el sistema de patrón de prueba incorporado.

**`emu/pacing.rs`**
- `enum PaceAction`: `RunFrame` o `Sleep(Duration)`.
- `struct FramePacer`: ritmo por reloj para cuando no hay audio.
- `FramePacer::new(frame_rate)`, `next_action(now)`, `reset(now)`: crea el pacer, decide la siguiente acción y reinicia la referencia temporal.
- `audio_needs_frame(queued, target)`: indica si la cola de audio requiere otro fotograma.
- `target_queue_samples(latency_ms, device_rate, channels)`: longitud objetivo de la cola en muestras intercaladas.

**`emu/thread.rs`**
- `struct SharedFrame`: último fotograma publicado y su contador.
- `struct EmuHandle`: asa de la UI hacia el hilo de emulación.
- `EmuHandle::spawn(system, audio, battery)`: inicia el hilo `ninrust-emu` con propiedad del núcleo y del sink; `battery` es la ruta opcional del `.sav`.
- `EmuHandle::send`, `try_event`, `with_frame`: envía comandos, recoge eventos y lee el fotograma bajo bloqueo breve.
- `EmuHandle::shutdown`: detiene el hilo y espera su fin; es idempotente.

**`input/gamepad.rs`**
- `STICK_THRESHOLD` (const): umbral del stick analógico (0.5).
- `struct Gamepads`: sondeo de mandos con gilrs.
- `Gamepads::new`, `take_warning`, `poll`: inicializa, entrega un aviso pendiente y devuelve el `InputState` del jugador 0.
- `stick_to_dpad(x, y)`: convierte el stick analógico a cuatro booleanos de dirección.

**`input/keyboard.rs`**
- `keyboard_state(input, bindings)`: construye `InputState` desde el estado de egui.
- `state_from(bindings, is_down)`: igual, con un predicado de tecla pulsada inyectable (probable sin egui).

**`input/mapping.rs`**
- `struct KeyBinding`: pareja botón-tecla.
- `GAMEBOY_BUTTONS` (const): los ocho botones de Game Boy.
- `key_name`, `set_key_name`: leen y escriben el nombre de tecla de un botón.
- `default_gameboy_keys`: asignación por defecto.
- `duplicate_buttons(keys)`: botones con tecla repetida.
- `gameboy_bindings(keys)`: convierte nombres a `KeyBinding` y devuelve avisos de nombres desconocidos.

**`rom/detect.rs`**
- `enum CartridgeHeader`: cabecera analizada de cualquier sistema soportado.
- `CartridgeHeader::summary`: descripción de una línea.
- `is_supported_extension(file_name)`: indica si la extensión es de ROM o `zip`.
- `detect(data, file_name)`: identifica el sistema y su cabecera; la firma prevalece sobre la extensión.

**`rom/header_gb.rs`**
- `struct GbHeader`: título, indicador CGB, tipo de cartucho, tamaños y checksum.
- `parse(data)`: analiza la cabecera Game Boy o devuelve `None`.
- `GbHeader::kind`, `cartridge_name`, `summary`: sistema (GB o GBC), nombre del tipo de cartucho y resumen.

**`rom/header_gba.rs`**
- `struct GbaHeader`: título, código de juego y fabricante.
- `parse(data)`, `GbaHeader::summary`: analiza la cabecera y la resume.

**`rom/header_md.rs`**
- `struct MdHeader`: sistema, títulos nacional y extranjero, y región.
- `parse(data)`, `MdHeader::summary`: analiza la cabecera y la resume.

**`rom/header_nes.rs`**
- `struct NesHeader`: tamaños PRG/CHR, mapeador, NES 2.0, espejo, batería y trainer.
- `parse(data)`, `NesHeader::summary`: analiza la cabecera iNES y la resume.

**`rom/header_snes.rs`**
- `enum SnesLayout`: `LoRom`, `HiRom`, `ExHiRom`.
- `struct SnesHeader`: título, disposición, FastROM, coprocesador, tamaños, región y cabecera de copiador.
- `parse(data)`, `SnesHeader::summary`: puntúa candidatos de cabecera y devuelve el mejor, o lo resume.

**`rom/loader.rs`**
- `struct LoadedRom`: `RomImage`, cabecera opcional y ruta de origen.
- `load_rom_from_bytes(file_name, bytes)`: construye una ROM desde memoria, descomprimiendo ZIP si procede.
- `load_rom(path)`: lee un archivo de ROM o ZIP desde disco.

**`rom/zip_reader.rs`**
- `extract_rom(bytes)`: devuelve nombre y datos de la primera ROM soportada del ZIP.

**`storage/atomic.rs`**
- `write_atomic(path, data)`: crea la carpeta, escribe un `.tmp` hermano y lo renombra sobre el destino.
- `read_optional(path)`: lee el archivo completo; `Ok(None)` si no existe.

**`storage/paths.rs`**
- `APP_DIR_NAME` (const): nombre de la carpeta de datos (`NinRust`).
- `struct AppPaths`: rutas de configuración, guardados, estados y registros.
- `AppPaths::from_env`, `with_root`: construye desde `%APPDATA%` o desde una raíz dada (pruebas).
- `AppPaths::root`, `config_file`, `saves_dir`, `states_dir`, `replays_dir`, `logs_dir`: rutas de las carpetas y archivos.
- `AppPaths::replay_file(rom_stem, unix_secs)`: ruta `<rom>-<segundos>.rpl` de una grabación nueva.
- `AppPaths::set_saves_dir`, `ensure_dirs`: cambia la carpeta de guardados y crea las carpetas necesarias.
- `AppPaths::battery_file(rom_stem)`, `state_file(rom_stem, slot)`: rutas del `.sav` y del estado por ranura.
- `sanitize_file_stem(name)`: sustituye caracteres no válidos de un nombre de archivo.

**`ui/mod.rs`**
- `run_gui(rom)`: prepara la sesión, configura la ventana y ejecuta eframe.

**`ui/app.rs`**
- `struct NinRustApp`: aplicación eframe con sesión, pantalla, menú y mensajes.
- `NinRustApp::new(cc, pre, rom)`: construye la aplicación y abre la ROM inicial si existe.
- `impl eframe::App`: `update` procesa atajos, arrastrar y soltar, entrada, foco, eventos y dibujo.

**`ui/dialogs.rs`**
- `all_extensions()`: extensiones de ROM de todos los sistemas más `zip`.
- `pick_rom(start_dir)`: muestra el diálogo de apertura y devuelve la ruta elegida.
- `pick_replay(start_dir)`: diálogo de apertura filtrado a `.rpl`.

**`ui/fullscreen.rs`**
- `set(ctx, config, on)`, `toggle(ctx, config)`: fijan o alternan pantalla completa y actualizan la configuración.

**`ui/key_setup.rs`**
- `struct KeySetup`: estado de la ventana de configuración de teclas (campo `open`).
- `captured_key(events)`: primera tecla pulsada entre los eventos de egui.
- `KeySetup::new`, `capturing`, `show`: crea, indica captura en curso y dibuja; `show` devuelve si cambiaron las teclas.

**`ui/menu_bar.rs`**
- `MENU_BAR_HEIGHT` (const): altura estimada de la barra de menús (26.0).
- `enum MenuCommand`: acciones del menú (abrir, salir, pausa, reinicio, estados y ranuras, grabar y reproducir, vídeo, audio, teclas, acerca de).
- `show(ctx, config, paused, slot, has_rom, replay)`: dibuja menús "State" y "Replay" (desactivados sin ROM) e indicadores "● REC"/"▶ REPLAY".
- `about_window(ctx)`: dibuja la ventana "Acerca de" y devuelve si sigue abierta.

**`ui/messages.rs`**
- `MAX_MESSAGES` (const): capacidad máxima de la lista (50).
- `enum Level`: nivel de un mensaje (información, aviso, error).
- `struct Message`: nivel y texto.
- `struct Messages`: lista acotada de mensajes.
- `Messages::new`, `push`, `info`, `warn`, `error`: crea la lista y añade mensajes.
- `Messages::clear`, `is_empty`, `len`, `iter`: vacía, consulta tamaño e itera.
- `Messages::show(ctx)`: dibuja el panel de mensajes.

**`ui/replay_ui.rs`**
- `struct ReplayFlags`: indicadores `recording` y `playing` reflejados desde los eventos.
- `ReplayFlags::apply(event)`: actualiza los indicadores; devuelve si el evento era de repetición.
- `announce(event, messages)`: convierte un evento de repetición en mensaje visible.
- `toggle_recording(session, flags)`, `play_replay(session)`: inician o detienen la grabación y abren un `.rpl`.

**`ui/screen.rs`**
- `DEFAULT_FRAME_SIZE` (const): tamaño inicial de fotograma (160x144).
- `fit_scale(panel, frame)`: mayor escala entera que cabe en el panel; fraccionaria si es menor que 1.
- `struct Screen`: textura del fotograma emulado.
- `Screen::new`, `invalidate`, `frame_size`: crea, fuerza la resubida y devuelve el tamaño del fotograma.
- `Screen::update(ctx, emu, smooth)`: sube la textura si hay fotograma nuevo.
- `Screen::show(ui)`: dibuja el fotograma centrado sobre fondo negro.

**`ui/session.rs`**
- `struct Preflight`: rutas, configuración y mensajes obtenidos antes de abrir la ventana.
- `prepare()`: resuelve rutas, inicia el registro, carga la configuración y acumula avisos.
- `struct Session`: rutas, configuración, control de audio, nombre de ROM y servicios activos.
- `Session::new(paths, config, messages)`: arranca audio y hilo de emulación con el patrón de prueba.
- `Session::emu`, `send`: acceso al asa de emulación y envío de comandos.
- `Session::open_rom(path, messages)`: carga la ROM y crea su núcleo; si falla, conserva el sistema actual. Si no, detiene el hilo anterior, carga el `.sav` y arranca el nuevo.
- `Session::save_state`, `load_state`: envían el comando de estado de la ranura activa; sin ROM no hacen nada.
- `Session::slot`, `has_rom`, `rom_stem`, `select_slot`, `next_slot`, `prev_slot`: ranura activa 0–9 (con vuelta), ROM cargada y su nombre base.
- `load_battery`, `stop_then` (privadas): leen y aplican el `.sav`, y garantizan detener el hilo antes de leerlo.
- `Session::shutdown`: detiene la emulación y guarda la configuración.

**`ui/shortcuts.rs`**
- `enum UiAction`: `OpenRom`, `TogglePause`, `Reset`, `ToggleFullscreen`, `ToggleMute`, `ExitFullscreen`, `SaveState`, `LoadState`, `PrevSlot`, `NextSlot`, `ToggleRecording`.
- `OPEN_ROM`, `PAUSE`, `RESET`, `FULLSCREEN`, `MUTE`, `ESCAPE` (const): atajos Ctrl+O, P, Ctrl+R, F11, Ctrl+M y Esc.
- `SAVE_STATE`, `PREV_SLOT`, `NEXT_SLOT`, `LOAD_STATE`, `RECORD`, `TABLE` (const): F5, F6, F7, F8, F2 y tabla acción-atajo.
- `poll(ctx, fullscreen, blocked)`: devuelve las acciones activadas este fotograma.

**`ui/theme.rs`**
- `BACKGROUND`, `PANEL`, `TEXT`, `TEXT_SECONDARY`, `ACCENT`, `BORDER`, `ERROR`, `SUCCESS` (const): colores de la paleta.
- `visuals()`, `apply(ctx)`: construyen y aplican el tema oscuro.

## 5. Archivos

### (a) No modificar nunca

- `Cargo.lock`: generado por `cargo`; las versiones exactas condicionan el cumplimiento de `rust-version = "1.85"`. Solo cambia mediante `cargo` con decisión del jefe.
- Carpeta de ROM del usuario (`NINRUST_USER_ROMS`): solo lectura; son archivos del usuario y las pruebas no deben alterarlos.
- `.claude/teoria/`: documentación de diseño; solo la modifica el jefe.
- Contenido de `test_roms/`: referencias descargadas (ROM de prueba GB y NES, `nestest.log` y referencias de dmg-acid2 y cgb-acid2); no se editan.

### (b) Poca o ninguna modificación

- `crates/ninrust_core/src/system.rs`: trait `System`, contrato que implementarán todos los núcleos; un cambio obliga a revisar cada núcleo.
- `crates/ninrust_core/src/state_format.rs`: formato en disco de los estados; cambiarlo invalida los estados guardados.
- `crates/ninrust_core/src/replay.rs`: formato en disco de las repeticiones (`NRPL` v1); cambiarlo sin versionar invalida los `.rpl` existentes.
- `crates/ninrust_core/src/error.rs` y `crates/ninrust_app/src/error.rs`: tipos de error usados en todo el código; añadir variantes es posible, cambiar las existentes rompe a los llamadores.
- `crates/ninrust_app/src/main.rs`: punto de entrada mínimo y estable.
- `crates/ninrust_core/src/lib.rs` y `crates/ninrust_app/src/lib.rs`: API pública y despacho de la CLI; solo se tocan para añadir módulos o modos.
- `Cargo.toml` raíz: define workspace, `rust-version`, edición y perfiles.
- `crates/ninrust_gb/src/cpu/bus.rs`: contrato CPU-bus (`CpuBus`); toda la temporización depende de que cada llamada consuma exactamente un M-cycle.
- `crates/ninrust_gb/src/interrupts.rs`: bits, direcciones y vectores de interrupción usados por CPU, bus, PPU y temporizador.
- `crates/ninrust_gb/src/ppu/mod.rs` y `apu/mod.rs` (contratos públicos usados por `bus.rs`): se puede cambiar el interior, no las firmas públicas.
- `crates/ninrust_gb/src/gameboy.rs`: disposición del estado guardado (`STATE_VERSION` 1 DMG, `CGB_STATE_VERSION` 2); cambiarla invalida los estados guardados. Los bytes del estado DMG deben seguir idénticos (bus 16 902, PPU 8 378); los datos CGB solo se añaden al final de cada bloque en modo CGB.
- `crates/ninrust_gb/src/model.rs`: selección del modelo por el indicador CGB; cambiarla altera el modo de juegos existentes y sus estados.
- `crates/ninrust_nes/src/cpu/bus.rs`: contrato CPU-bus NES; cada acceso es un ciclo y `interrupts()` devuelve las líneas previas al último ciclo.
- `crates/ninrust_nes/src/ppu/bus.rs` y `mapper/board.rs`: contratos PPU-cartucho y de mapeadores; los implementan todas las placas.
- `crates/ninrust_nes/src/bus.rs` (`READ_PRE_DOTS`, `WRITE_PRE_DOTS`, orden de avance y muestreo de IRQ): ajustados con ppu_vbl_nmi, cpu_interrupts y mmc3; cualquier cambio exige repetir todas las ROM blargg.
- `crates/ninrust_nes/src/mapper/mmc3.rs` (regla de fase de sprites) y `bus.rs` (acumulador PAL): cualquier cambio exige repetir blargg y comparar la salida NTSC byte a byte.
- `crates/ninrust_nes/src/nes.rs` y los `save_state` de sus componentes: disposición del estado NES (`STATE_VERSION` 1); cambiarla invalida los estados guardados.
- Resto de contratos de `ninrust_core` (`input.rs`, `video.rs`, `audio.rs`, `rom_info.rs`, `region.rs`, `crc32.rs`): base compartida por todos los núcleos; ampliar con cuidado.

### (c) Modificables libremente

- `crates/ninrust_app/src/ui/*` (incluidos `theme.rs`, `menu_bar.rs`, `messages.rs`): presentación sin efecto sobre el formato de datos.
- `crates/ninrust_app/src/texts.rs`: textos y cabeceras de usuario.
- `crates/ninrust_app/src/input/*`: asignaciones y mapeo de entrada.
- `crates/ninrust_app/src/emu/factory.rs`: punto de extensión previsto para registrar cada núcleo nuevo.
- `crates/ninrust_app/src/rom/header_*.rs`, `inspect.rs`: análisis de cabeceras, sin impacto en formatos persistentes.
- `README.md` y `config.example.toml`: documentación y ejemplo (mantener `config.example.toml` coherente con `config/model.rs`).
- El interior de `ninrust_gb` (renderizado de la PPU, mezcla de la APU, controladores) respetando los contratos anteriores.
- El interior de `ninrust_nes` (placas de mapeador, canales de la APU, renderizado) respetando los contratos anteriores y las ROM blargg.
- Crates de núcleos nuevos que se añadan en fases posteriores.

## 6. Errores actuales y limitaciones conocidas

1. La GUI se verificó con una prueba de humo y, en F2, con Super Mario Land y Final Fantasy Adventure hasta la pantalla de título. Menús, diálogo de archivo, arrastrar y soltar, captura de teclas, mando y pantalla completa no se ejercitaron manualmente.
2. La escala entera se calcula en puntos de egui; con DPI fraccionario (por ejemplo 125 %) la imagen puede no ser exacta al píxel.
3. `MENU_BAR_HEIGHT` (26.0) es una estimación fija usada al redimensionar la ventana según la escala (`ui/app.rs`, `ui/mod.rs`).
4. Esc, al cancelar la captura de tecla en `ui/key_setup.rs`, podría llegar también al juego en el fotograma siguiente (no se ha reproducido; la captura bloquea los atajos mientras está activa).
5. `texts::ROM_LOADING_NOT_AVAILABLE`, `texts::GUI_NOT_AVAILABLE` y `texts::REPLAY_NOT_AVAILABLE` no se usan.
6. `logging::info` también escribe en stderr (toda función de `logging` pasa por `emit`, que usa `eprintln!`). Los mensajes informativos de la GUI no se registran en el log, salvo los resultados de grabación y reproducción.
7. La detección SNES ExHiROM no se probó con una imagen sintética grande.
8. PPU: renderizador por línea ejecutado al inicio del modo 3, con modo 3 fijo de 172 puntos (sin penalizaciones por SCX, ventana ni sprites). No se emulan los efectos a mitad de línea, la peculiaridad de LY=153 ni el error de escritura de STAT de DMG. El primer fotograma tras encender el LCD se dibuja, no se omite.
9. APU: no se emulan el reloj de longitud extra al activar, el acceso a la RAM de onda mientras suena, el retardo de la primera muestra de onda ni el retardo del temporizador al disparar.
10. No se emulan los conflictos de bus durante el DMA de OAM. STOP solo cambia la velocidad en CGB cuando KEY1 lo prepara, de inmediato y sin la pausa de unos 2 050 M-cycles; en otro caso es un NOP de 2 bytes. No se tratan los casos límite de EI seguido de HALT.
11. `Cpu::load_state` y `Bus::load_state` no comprueban bytes sobrantes al final de la carga.
12. Repeticiones: "Play replay…" de la GUI no se ejercitó manualmente (sí el hilo en pruebas y `--input` en headless). La RAM restaurada desde un estado cargado puede llegar al `.sav` en el siguiente volcado.
13. La prueba ignorada `write_sample_replay_for_cli` (`ninrust_gb/tests/replay.rs`) escribe `acid2.nrr` en una ruta fija de la carpeta Temp del usuario.
14. Cartuchos MBC1M (multijuego) y tipos sin controlador implementado (MMM01, HuC1, HuC3, MBC6, MBC7, cámara) se rechazan.
15. Persistencia: la escritura real del `.sav` por un juego no se ha observado en la GUI (Final Fantasy Adventure no escribe SRAM en la pantalla de título); está cubierta por pruebas unitarias e integración. Un cierre forzado del proceso pierde hasta 60 fotogramas de cambios en la RAM de batería.
16. Al cargar un estado con la emulación en pausa, la pantalla conserva el fotograma anterior hasta reanudar.
17. Un estado de una ROM con indicador CGB 0x80 (tipo `GameBoyColor`) cargado en una ROM DMG, o al revés, informa "belongs to a different system" en lugar de "different ROM".
18. Si un `ninrust.exe` abierto bloquea `C:\tuyo_t\release\ninrust.exe`, la compilación release falla con "Acceso denegado" (ocurrió en F3; en F4 no se repitió).
19. RTC del MBC3: avanza solo con tiempo emulado, no se guarda en el `.sav` (solo en los estados) y no avanza con el programa cerrado. No se probó con una ROM MBC3 real.
20. CGB: el renderizador por línea y el modo 3 fijo de 172 puntos también rigen en CGB, por lo que no se ven cambios de paleta a mitad de línea. Las copias HDMA general hacia VRAM durante el modo 3 se descartan. Con el LCD apagado, una transferencia por H-blank copia el primer bloque de inmediato.
21. CGB: no se emulan FF4C (KEY0), FF56 (infrarrojos), FF6C (OPRI) ni FF72-FF77; el modo de compatibilidad DMG en hardware CGB (paletas automáticas para juegos GB) no existe: los cartuchos GB usan siempre el modelo DMG.
22. CGB: la doble velocidad está cubierta por pruebas unitarias, no por un juego real. La escritura real del `.sav` de Bomberman Quest no se ha observado (tras la prueba manual solo existía el estado de la ranura 0).
23. Un estado guardado de una ROM con indicador CGB 0x80 antes de F5 (versión 1, modo DMG) se rechaza ahora, porque esa ROM se ejecuta en CGB y espera la versión 2.
24. NES: se emula PAL; Dendy se trata como NTSC; las repeticiones grabadas en una región se desincronizan en la otra; los juegos detectados como PAL (ROM "(E)" y Knight Rider por CRC) corren a 50 Hz y se pueden devolver a NTSC desde Emulation > Region (NES).
25. NES: mapeadores admitidos 0, 1, 2, 3, 4, 5, 7, 50, 66, 69 y 71; el resto se rechaza con "Unsupported mapper N.". No se emulan los conflictos de bus de UxROM y CNROM.
26. NES: no se emula el audio de expansión de MMC5 ni del Sunsoft 5B (FME-7).
27. NES: el MMC3 emula la revisión Sharp; la ROM mmc3_6 (MMC3A) falla a propósito con el código 2 y la prueba lo comprueba.
28. NES: el DMA del DMC es una espera fija de cuatro ciclos al inicio de una lectura, sin lecturas repetidas ni interacción con el DMA de OAM. El bus abierto solo se actualiza con lecturas.
29. NES: el usuario jugó la GUI manualmente (Super Mario Bros Bio, Rom City Rampage, Knight Rider); el menú de región no se accionó por automatización; las teclas son las de Game Boy (`input.gameboy`) y la GUI solo alimenta el mando 1.
30. NES: a 900 fotogramas sin entrada, Bionic Commando (E), Earthbound Zero (SPA) y Mobile Suit Z Gundam muestran negro por estar en un fundido de su introducción; con Start llegan a pantallas correctas.
31. NES: Rom City Rampage (prototipo casero MMC5) muestra una franja de texto corrupta al pie de su cinemática inicial: el juego espera fondo con el juego CHR B y sprites 8x8, nunca escrito en la partida; los emuladores exactos (Mesen2) muestran lo mismo; pendiente de decisión del usuario sobre una heurística.

## 7. Fases e ideas sin terminar

Terminado:

- F1 (F1.1 a F1.7): esqueleto del frontend con patrón de prueba.
- F2 (F2.0 a F2.6): núcleo Game Boy DMG (CPU SM83, bus, PPU, APU, `System`, integración en `emu::factory` y modo headless con ROM). Validación: blargg cpu_instrs 01–11, instr_timing y mem_timing 01–03 superados; dmg-acid2 con 0 píxeles distintos; determinismo: dos ejecuciones headless de dmg-acid2 dan el mismo `frame_crc32=C1453957`.

- F3: persistencia. Estados en ranuras 0–9 (F5/F8/F6/F7 y menú "State"), `.sav` automáticos con escritura atómica, y `--load-state`/`--save-state` en headless. Validación: 221 pruebas y las pruebas `#[ignore]` superadas. 10 + 10 fotogramas con estado intermedio dan el mismo `frame_crc32=C1453957` que 20 seguidos (dmg-acid2). En la GUI se guardó en las ranuras 0 y 1, se cargó la 1 y la 2 se notificó vacía.

- F4: repeticiones. Formato `.rpl` (`NRPL` v1), grabación (F2 y menú "Replay"), reproducción en la GUI y `--input` en headless. Validación: 234 pruebas y las pruebas `#[ignore]` superadas (dmg-acid2 y cpu_instrs reproducen CRC y audio idénticos; una repetición de otra ROM se rechaza). Una grabación en la GUI de Super Mario Land registró 411 fotogramas y CRC final `0736EB20`; `--input` en headless dio `frames=411` y `frame_crc32=0736EB20`, igual en ejecuciones repetidas.

- F5: Game Boy Color. Modelo CGB por el indicador de cabecera, dos bancos de VRAM, WRAM de 32 KiB, paletas de color, atributos de fondo y prioridades CGB, doble velocidad, HDMA general y por H-blank, MBC3 con RTC y MBC5. Validación: 276 pruebas y las pruebas `#[ignore]` superadas; cgb-acid2 con 0 píxeles distintos; Bomberman Quest (MBC5+RAM+BATTERY) en headless da `frame_crc32=4A2D1B39` a 900 fotogramas en dos ejecuciones, con la pantalla de título en color. El usuario jugó Bomberman Quest en la GUI sin incidencias y guardó un estado en la ranura 0. Sin cambios en DMG: la repetición de Super Mario Land sigue dando `0736EB20` y dmg-acid2 `C1453957`.

- F6: NES. Crate `ninrust_nes`: CPU 2A03 con opcodes no oficiales, PPU 2C02 por punto, APU con DMC, bus con DMA de OAM y DMC, dos mandos, iNES y NES 2.0, mapeadores 0, 1, 2, 3, 4, 5, 7, 50, 66, 69 y 71, PAL (2A07/2C07) con detección automática y ajuste por juego, reglas de compatibilidad (MMC3: un reloj del contador por línea en la fase de sprites; MMC5: con sprites 8x8 todo el CHR usa el último juego escrito), estados (versión 1) y `.sav`. Validación: 539 pruebas en el workspace; nestest coincide en 8991 líneas; blargg all_instrs (16), instr_timing, apu_test (8), ppu_vbl_nmi (10), cpu_interrupts (5) y mmc3_1 a mmc3_5 superados, y mmc3_6 con el fallo MMC3A esperado. Las 53 ROM NES del usuario se ejecutan 900 fotogramas en headless con el mismo `frame_crc32` en dos ejecuciones y gráficos correctos.

Pendiente, en orden:

- **F7 Game Boy Advance.** BIOS HLE.
- **F8 Mega Drive.** 9 ROM del usuario.
- **F9 SNES.** 14 ROM del usuario; un título HiROM con DSP-1 necesita HLE del DSP-1.
- **Futuro:** juego en red.

Inventario de ROM del usuario al cierre de F1: 81 ROM (2 GB, 1 GBC, 2 GBA, 53 NES, 9 MD, 14 SNES), 0 errores.
