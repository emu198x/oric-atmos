//! Oric-1 / Atmos family metadata and runtime surface.

mod input;
mod keyboard;
mod known_firmware;
mod machine;
mod profiles;
mod queries;
mod recording;
mod runtime;
mod snapshot;

pub use emu198x_machine_oric_atmos::OricModel;
pub use machine::Oric;
pub use profiles::{BIOS_FIRMWARE_ID, Model, ORIC1_FIRMWARE_ID, profile_for, profiles};
pub use queries::OricSessionQueryProvider;
pub use runtime::OricRuntime;
