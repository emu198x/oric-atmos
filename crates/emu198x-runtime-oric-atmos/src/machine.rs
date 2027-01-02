//! Closed dispatch over the Oric family's boards.

use emu198x_common_oric::{
    Acia6551Registers, AyWriteRecord, M6502, SerialAttributes, TapeRecording, Via6522,
};
use emu198x_machine_oric_1_16k::{Board, Oric1};
use emu198x_machine_oric_atmos::{OricAtmos, OricModel};
use serde::Serialize;

use crate::profiles::Model;

/// The board the runtime holds. It serialises as the board itself, so a saved
/// state has no mark of its own for which one it is; the envelope's model does.
#[derive(Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum Oric {
    /// The 48K Oric-1 and the Atmos, with 64 KB of DRAM.
    Ram64K(Box<OricAtmos>),
    /// The 16K Oric-1.
    Ram16K(Box<Oric1>),
}

impl Oric {
    pub(crate) fn new(rom: Vec<u8>, model: Model) -> Self {
        match model {
            Model::Oric1 => Self::Ram64K(Box::new(OricAtmos::new(rom, OricModel::Oric1))),
            Model::Atmos => Self::Ram64K(Box::new(OricAtmos::new(rom, OricModel::Atmos))),
            Model::Oric1Ram16K => Self::Ram16K(Box::new(Oric1::new(rom, Board))),
        }
    }
}

macro_rules! forward {
    ($(& $name:ident($($arg:ident: $ty:ty),*) $(-> $out:ty)?;)*
     mut: $(& $mut_name:ident($($mut_arg:ident: $mut_ty:ty),*) $(-> $mut_out:ty)?;)*) => {
        /// Each method is [`OricCore`](emu198x_common_oric::OricCore)'s own, on
        /// whichever board this is.
        #[allow(clippy::fn_params_excessive_bools)]
        impl Oric {
            $(
                #[doc = concat!("The board's `", stringify!($name), "`.")]
                #[must_use]
                pub fn $name(&self $(, $arg: $ty)*) $(-> $out)? {
                    match self {
                        Self::Ram64K(board) => board.$name($($arg),*),
                        Self::Ram16K(board) => board.$name($($arg),*),
                    }
                }
            )*
            $(
                #[doc = concat!("The board's `", stringify!($mut_name), "`.")]
                pub fn $mut_name(&mut self $(, $mut_arg: $mut_ty)*) $(-> $mut_out)? {
                    match self {
                        Self::Ram64K(board) => board.$mut_name($($mut_arg),*),
                        Self::Ram16K(board) => board.$mut_name($($mut_arg),*),
                    }
                }
            )*
        }
    };
}

forward! {
    &framebuffer() -> &[u32];
    &cpu() -> &M6502;
    &via() -> &Via6522;
    &cpu_cycles() -> u64;
    &frame_count() -> u64;
    &ula_mode() -> u8;
    &frame_lines() -> u32;
    &peek(addr: u16) -> u8;
    &serial_attributes() -> SerialAttributes;
    &tape_recording() -> &TapeRecording;
    &tape_loaded() -> bool;
    &tape_position() -> Option<usize>;
    &joystick_port_mask(port: u8) -> u8;
    &ay_write_watch_records() -> Option<&[AyWriteRecord]>;
    &expansion_romdis() -> bool;
    &expansion_map() -> bool;
    &has_serial_port() -> bool;
    &serial_input_pending() -> usize;
    &acia_registers() -> Option<Acia6551Registers>;
    &acia_baud_rate() -> Option<f64>;
    mut:
    &cpu_mut() -> &mut M6502;
    &run_frame() -> u64;
    &step_instruction() -> u64;
    &poke(addr: u16, value: u8);
    &press_key(col: usize, row: u8);
    &release_key(col: usize, row: u8);
    &set_joystick(port: u8, up: bool, down: bool, left: bool, right: bool, fire: bool);
    &take_audio_buffer() -> Vec<f32>;
    &insert_tape(bytes: Vec<u8>);
    &restore_tape_recording(recording: TapeRecording);
    &restore_serial_attributes(attributes: SerialAttributes);
    &rescan_line();
    &start_ay_write_watch() -> u32;
    &stop_ay_write_watch();
    &clear_ay_write_watch_records();
    &set_expansion_romdis(asserted: bool);
    &set_expansion_map(asserted: bool);
    &set_serial_card(fitted: bool);
    &queue_serial_input(bytes: &[u8]) -> bool;
    &drain_serial_output() -> Vec<u8>;
    &set_serial_modem_inputs(cts: bool, dsr: bool, dcd: bool) -> bool;
}
