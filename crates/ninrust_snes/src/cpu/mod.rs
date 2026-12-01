//! WDC 65C816 CPU (F9.1).

mod addressing;
mod alu;
pub mod bus;
mod decode;
mod interrupts;
mod mem;
mod ops;
mod ops_flow;
mod ops_misc;
mod regs;
mod state;

#[cfg(test)]
mod tests_alu;
#[cfg(test)]
mod tests_flow;
#[cfg(test)]
mod tests_support;

pub use bus::CpuBus;
pub use regs::{Cpu, Regs};
pub use regs::{FLAG_C, FLAG_D, FLAG_I, FLAG_M, FLAG_N, FLAG_V, FLAG_X, FLAG_Z};
