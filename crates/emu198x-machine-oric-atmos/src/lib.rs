//! The board of the 48K Oric-1 and the Oric Atmos.
//!
//! Both machines are the shared wiring of [`emu198x_common_oric`] with 64 KB of
//! DRAM. "A 48K Oric-1 actually has 64K of RAM, 16K of which is overlaid by the
//! ROM" (*The Oric-1 Companion*, p. 111), the same as the Atmos; MAP on the
//! expansion port reaches it. They differ in the ROM and the keyboard.
//!
//! The 16K Oric-1 is a different board, in `emu198x-machine-oric-1-16k`.

pub use emu198x_common_oric::{FB_HEIGHT, FB_WIDTH, SerialAttributes, TapeRecording, TapeRun};
use serde::{Deserialize, Serialize};

/// Oric model variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OricModel {
    /// Oric-1 (1983): 48 KB of RAM below the ROM and 16 KB more under it.
    Oric1,
    /// Oric Atmos (1984): the same 64 KB of RAM, improved keyboard.
    Atmos,
}

/// A 48K Oric-1 or an Atmos. Build one with `OricAtmos::new(rom, model)`.
pub type OricAtmos = emu198x_common_oric::OricCore<OricModel, 0x1_0000>;
