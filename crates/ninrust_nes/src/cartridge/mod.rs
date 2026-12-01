//! Cartridge: iNES / NES 2.0 header, memory and mapper wiring.

pub mod header;
pub mod players_db;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_header;

use ninrust_core::Crc32Hasher;
use ninrust_core::error::{CoreError, CoreResult};
use ninrust_core::state_format::{StateReader, StateWriter};

use crate::mapper::{CartMemory, Mapper, MapperConfig, Mirroring};
use crate::ppu::bus::{FetchKind, PpuBus};
pub use header::CartridgeHeader;
use header::TRAINER_LEN;

/// Offset of the trainer inside PRG RAM ($7000 - $6000).
const TRAINER_RAM_OFFSET: usize = 0x1000;

/// A loaded cartridge: header, memory and board.
#[derive(Debug, Clone)]
pub struct Cartridge {
    header: CartridgeHeader,
    mem: CartMemory,
    mapper: Mapper,
    battery: bool,
    four_score: bool,
}

impl Cartridge {
    /// Parses `rom` and builds the memory and the mapper.
    pub fn new(rom: &[u8]) -> CoreResult<Self> {
        if rom.is_empty() {
            return Err(CoreError::EmptyRom);
        }
        let header = header::parse(rom)?;
        let prg_start = header.prg_offset();
        let chr_start = prg_start + header.prg_rom_len;
        let slice = |from: usize, len: usize| {
            rom.get(from..from + len).ok_or(CoreError::RomTooSmall {
                expected: from + len,
                actual: rom.len(),
            })
        };
        let prg = slice(prg_start, header.prg_rom_len)?;
        let chr = slice(chr_start, header.chr_rom_len)?;
        let mut mem = CartMemory::new(prg, chr, header.chr_ram_len, header.prg_ram_len);
        if header.trainer && mem.prg_ram.len() >= 0x2000 {
            let trainer = slice(header::HEADER_LEN, TRAINER_LEN)?;
            if let Some(dst) = mem
                .prg_ram
                .get_mut(TRAINER_RAM_OFFSET..TRAINER_RAM_OFFSET + TRAINER_LEN)
            {
                dst.copy_from_slice(trainer);
            }
        }
        let config = MapperConfig {
            number: header.mapper,
            submapper: header.submapper,
            mirroring: header.mirroring,
            prg_rom_len: header.prg_rom_len,
            chr_len: mem.chr.len(),
            chr_is_ram: mem.chr_is_ram,
            prg_ram_len: mem.prg_ram.len(),
            battery: header.battery,
        };
        let mapper = Mapper::new(&config)?;
        let mut hasher = Crc32Hasher::new();
        hasher.update(prg);
        hasher.update(chr);
        let four_score = header.declares_four_score()
            || players_db::lookup(hasher.finish()).is_some_and(|n| n >= 4);
        Ok(Self {
            four_score,
            battery: header.battery,
            header,
            mem,
            mapper,
        })
    }

    /// Whether the game uses a Four Score (declared by header or known database).
    pub fn four_score(&self) -> bool {
        self.four_score
    }

    /// The parsed header.
    pub fn header(&self) -> &CartridgeHeader {
        &self.header
    }

    /// Current nametable mirroring.
    pub fn mirroring(&self) -> Mirroring {
        self.mapper.mirroring()
    }

    /// CPU read in 0x4020-0xFFFF; `None` is open bus.
    pub fn cpu_read(&mut self, addr: u16) -> Option<u8> {
        self.mapper.cpu_read(&mut self.mem, addr)
    }

    /// CPU write in 0x4020-0xFFFF.
    pub fn cpu_write(&mut self, addr: u16, value: u8) {
        self.mapper.cpu_write(&mut self.mem, addr, value);
    }

    /// Forwards a CPU write to a PPU register (already mirrored down).
    pub fn snoop_ppu_register(&mut self, reg: u16, value: u8) {
        self.mapper.snoop_ppu_register(reg, value);
    }

    /// One CPU cycle elapsed.
    pub fn cpu_cycle(&mut self) {
        self.mapper.cpu_cycle();
    }

    /// Whether the board asserts the IRQ line.
    pub fn irq_pending(&self) -> bool {
        self.mapper.irq_pending()
    }

    /// Whether PRG RAM is battery-backed.
    pub fn has_battery(&self) -> bool {
        self.battery
    }

    /// Battery-backed PRG RAM contents, if any.
    pub fn battery_ram(&self) -> Option<&[u8]> {
        (self.battery && !self.mem.prg_ram.is_empty()).then_some(self.mem.prg_ram.as_slice())
    }

    /// Restores battery RAM from a save file of exactly the PRG RAM size.
    pub fn load_battery_ram(&mut self, data: &[u8]) -> CoreResult<()> {
        if data.len() != self.mem.prg_ram.len() {
            return Err(CoreError::StateMismatch(
                "The save file does not match this cartridge.".to_string(),
            ));
        }
        self.mem.prg_ram.copy_from_slice(data);
        Ok(())
    }

    /// Returns and clears the "PRG RAM was written" flag.
    pub fn take_ram_dirty(&mut self) -> bool {
        std::mem::take(&mut self.mem.prg_ram_dirty)
    }

    /// Serialises mapper registers and writable memory.
    pub fn save_state(&self, w: &mut StateWriter) {
        self.mapper.save_state(w);
        w.write_blob(&self.mem.prg_ram);
        w.write_blob(&self.mem.ciram);
        if self.mem.chr_is_ram {
            w.write_blob(&self.mem.chr);
        }
    }

    /// Restores the state written by [`Cartridge::save_state`].
    pub fn load_state(&mut self, r: &mut StateReader) -> CoreResult<()> {
        self.mapper.load_state(r)?;
        read_blob_into(r, &mut self.mem.prg_ram)?;
        read_blob_into(r, &mut self.mem.ciram)?;
        if self.mem.chr_is_ram {
            read_blob_into(r, &mut self.mem.chr)?;
        }
        Ok(())
    }
}

fn read_blob_into(r: &mut StateReader, dst: &mut [u8]) -> CoreResult<()> {
    let blob = r.read_blob()?;
    if blob.len() != dst.len() {
        return Err(CoreError::StateCorrupted(
            "Cartridge memory size mismatch.".to_string(),
        ));
    }
    dst.copy_from_slice(blob);
    Ok(())
}

/// Folds 0x3000-0x3EFF down to 0x2000-0x2EFF.
fn fold_nametable(addr: u16) -> u16 {
    if addr >= 0x3000 { addr - 0x1000 } else { addr }
}

impl PpuBus for Cartridge {
    fn ppu_read(&mut self, addr: u16, kind: FetchKind) -> u8 {
        let addr = addr & 0x3FFF;
        self.mapper.notify_fetch(addr, kind);
        if addr < 0x2000 {
            self.mapper.chr_read(&mut self.mem, addr, kind)
        } else {
            self.mapper
                .nametable_read(&mut self.mem, fold_nametable(addr), kind)
        }
    }

    fn ppu_write(&mut self, addr: u16, value: u8) {
        let addr = addr & 0x3FFF;
        self.mapper.notify_address(addr);
        if addr < 0x2000 {
            self.mapper.chr_write(&mut self.mem, addr, value);
        } else {
            self.mapper
                .nametable_write(&mut self.mem, fold_nametable(addr), value);
        }
    }

    fn set_address(&mut self, addr: u16) {
        self.mapper.notify_address(addr & 0x3FFF);
    }
}
