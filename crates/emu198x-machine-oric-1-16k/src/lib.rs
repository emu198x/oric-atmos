//! The board of the 16K Oric-1 (1983).
//!
//! It is the shared wiring of [`emu198x_common_oric`] with 16 KB of DRAM. The
//! manufacturer fitted two TMS4416 chips to a PCB of its own, assembly BN0135.
//! The ULA, VIA, AY-3-8912 and ROM socket are those of the 48K machine's BN0130
//! (Oric Products International, *Service Manual for the Oric-1 and Oric Atmos*,
//! 1984, pp. 10 and 60-65).
//!
//! "Since there is only 16K of DRAM available, the top two address bits (A14
//! and A15) are ignored" (p. 11). So the RAM repeats at `$0000`, `$4000` and
//! `$8000`, and the ULA, which still asks for the TEXT screen at `$BB80`, gets
//! the byte at `$3B80`.

pub use emu198x_common_oric::{FB_HEIGHT, FB_WIDTH, SerialAttributes, TapeRecording, TapeRun};
use serde::{Deserialize, Serialize};

/// The one model sold on this board.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board;

/// A 16K Oric-1. Build one with `Oric1::new(rom, Board)`.
pub type Oric1 = emu198x_common_oric::OricCore<Board, 0x4000>;

#[cfg(test)]
mod tests {
    use super::{Board, FB_WIDTH, Oric1};

    /// A ROM that waits for ever, so only the test moves the RAM.
    fn idle() -> Oric1 {
        let mut rom = vec![0xEA; 0x4000];
        rom[..3].copy_from_slice(&[0x4C, 0x00, 0xC0]);
        for vector in [0x3FFA, 0x3FFC, 0x3FFE] {
            rom[vector..vector + 2].copy_from_slice(&[0x00, 0xC0]);
        }
        Oric1::new(rom, Board)
    }

    #[test]
    fn the_ram_repeats_below_the_rom() {
        let mut sys = idle();
        for (written, value) in [(0x0500, 0x11), (0x4501, 0x22), (0x8502, 0x33)] {
            sys.poke(written, value);
            for block in [0x0000, 0x4000, 0x8000] {
                assert_eq!(sys.peek(block + written % 0x4000), value, "{written:04X}");
            }
        }
        assert_eq!(sys.peek(0xC000), 0x4C, "the ROM answers at the top");
        sys.poke(0xC500, 0x44);
        assert_eq!(sys.peek(0x0500), 0x11, "a write to the ROM is lost");
    }

    /// The ULA decodes I/O from A8 to A15, so only `$0300-$03FF` is the VIA and
    /// the page of RAM behind it shows in the other two copies.
    #[test]
    fn page_three_of_the_ram_shows_in_the_other_copies() {
        let mut sys = idle();
        sys.poke(0x0303, 0xFF); // the VIA's DDRA
        sys.poke(0x4303, 0x5A);
        assert_eq!(sys.peek(0x8303), 0x5A);
        assert_eq!(sys.via().peek(0x03), 0xFF);
    }

    #[test]
    fn map_brings_the_same_16k_out_from_under_the_rom() {
        let mut sys = idle();
        sys.poke(0x0500, 0x66);
        sys.set_expansion_map(true);
        assert_eq!(sys.peek(0xC500), 0x66);
        assert_eq!(sys.peek(0x0500), 0xFF, "left for the peripheral");
    }

    /// Draw a screen of `ink` glyphs at the 16K addresses in `screen` and
    /// `charset`, and count the dots the ULA lights.
    fn lit(mode: u8, screen: u16, charset: u16, line: usize) -> usize {
        let mut sys = idle();
        sys.poke(0x3FDF, mode);
        sys.run_frame();
        sys.poke(0x3FDF, 0x20);
        for column in 0..40 {
            sys.poke(screen + column, 0x41);
        }
        for row in 0..8 {
            sys.poke(charset + 0x41 * 8 + row, 0x3F);
        }
        sys.run_frame();
        let start = line * FB_WIDTH as usize;
        sys.framebuffer()[start..start + FB_WIDTH as usize]
            .iter()
            .filter(|&&pixel| pixel == 0xFFFF_FFFF)
            .count()
    }

    /// The *Oric Atmos Handbook* (Century, 1984) puts a 16K machine's TEXT
    /// screen at `$3B80` and its HIRES picture at `$2000`, pp. 151-152, and
    /// *The Oric-1 Companion* says to take `$8000` from every 48K address.
    #[test]
    fn the_ula_reads_its_screens_from_the_only_16k() {
        assert_eq!(lit(0x1A, 0x3B80, 0x3400, 0), 240, "TEXT");
        assert_eq!(lit(0x1E, 0x3F68, 0x1800, 200), 240, "HIRES text window");
        // In HIRES a bitmap byte of $41 is one lit dot.
        assert_eq!(lit(0x1E, 0x2000, 0x1800, 0), 40, "HIRES bitmap");
    }

    #[test]
    fn a_saved_state_goes_on_as_it_would_have() {
        let mut live = idle();
        live.poke(0x3B80, 0x11);
        live.run_frame();
        live.step_instruction();
        let saved = postcard::to_allocvec(&live).expect("save");
        let mut restored: Oric1 = postcard::from_bytes(&saved).expect("load");
        restored.restore_serial_attributes(live.serial_attributes());
        for sys in [&mut live, &mut restored] {
            sys.run_frame();
        }
        assert_eq!(
            postcard::to_allocvec(&restored).expect("restored"),
            postcard::to_allocvec(&live).expect("live")
        );
    }
}
