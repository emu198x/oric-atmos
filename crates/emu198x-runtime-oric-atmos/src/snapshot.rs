//! Postcard-encoded snapshot envelope for the Oric runtime.
//!
//! Serialises the **live machine** (6502, VIA 6522, AY-3-8910 PSG, ROM, RAM,
//! and framebuffer) so a restore resumes exactly, rather than the old bootstrap
//! envelope that cold-booted from the ROM. Mirrors the SG-1000 / Game Boy
//! shape: a borrowing envelope for encode (no clone), an owning envelope for
//! decode.

use emu198x_common_oric::{SerialAttributes, TapeRecording};
use emu198x_shell::{MachineCore, MachineError, MachineTime};
use serde::{Serialize, de::DeserializeOwned};

use crate::machine::Oric;
use crate::profiles::Model;
use crate::runtime::OricRuntime;

// Bumped to 6: the machine now carries the expansion port's ROMDIS and MAP
// lines. postcard is not self-describing, so added fields shift every byte
// after them.
// Version 7 preserves the VIA timer 2 load phase (#1677).
// Version 8 adds the optional 6551 serial card and its crystal remainder
// (#1303).
// Version 9 appends the cassette recorder to the version-8 machine payload.
// Version 10 appends the ULA registers part-way along a line: the ULA now
// fetches each character cell as the beam reaches it (emu198x#2543).
const SNAPSHOT_VERSION: u16 = 10;
/// The oldest version that still loads, with no recorder and no ULA registers.
const LEGACY_VERSION: u16 = 8;
/// The last version without the ULA registers.
const RECORDING_VERSION: u16 = 9;

/// Borrowing envelope used during encode — avoids cloning the live machine.
#[derive(Serialize)]
struct SnapshotRefV8<'a> {
    version: u16,
    time: u64,
    model_id: &'a str,
    machine: Option<&'a Oric>,
}

#[derive(Serialize)]
struct SnapshotRefV10<'a> {
    core: SnapshotRefV8<'a>,
    recording: Option<&'a TapeRecording>,
    attributes: Option<SerialAttributes>,
}

pub(crate) fn encode(runtime: &OricRuntime) -> Result<Vec<u8>, MachineError> {
    let machine = runtime.machine();
    let snapshot = SnapshotRefV10 {
        core: SnapshotRefV8 {
            version: SNAPSHOT_VERSION,
            time: runtime.time().get(),
            model_id: runtime.model().model_id(),
            machine,
        },
        recording: machine.map(Oric::tape_recording),
        attributes: machine.map(Oric::serial_attributes),
    };
    postcard::to_allocvec(&snapshot).map_err(|reason| MachineError::InvalidSnapshot {
        reason: format!("encode failed: {reason}"),
    })
}

/// Read one field off the front of `bytes`.
fn take<T: DeserializeOwned>(bytes: &[u8]) -> Result<(T, &[u8]), MachineError> {
    postcard::take_from_bytes(bytes).map_err(|reason| MachineError::InvalidSnapshot {
        reason: format!("decode failed: {reason}"),
    })
}

pub(crate) fn decode(runtime: &mut OricRuntime, bytes: &[u8]) -> Result<(), MachineError> {
    let (version, remaining) = take::<u16>(bytes)?;
    if !(LEGACY_VERSION..=SNAPSHOT_VERSION).contains(&version) {
        return Err(MachineError::InvalidSnapshot {
            reason: format!(
                "unsupported snapshot version {version}; expected {LEGACY_VERSION} to {SNAPSHOT_VERSION}"
            ),
        });
    }
    let (time, remaining) = take::<u64>(remaining)?;
    let (model_id, remaining) = take::<String>(remaining)?;
    // The model says which board follows, so it has to match before that is read.
    if model_id != runtime.model().model_id() {
        return Err(MachineError::InvalidSnapshot {
            reason: format!(
                "snapshot model {model_id} does not match runtime model {}",
                runtime.model().model_id()
            ),
        });
    }
    let (mut machine, remaining) = match runtime.model() {
        Model::Oric1 | Model::Atmos => {
            let (board, remaining) = take::<Option<_>>(remaining)?;
            (board.map(Oric::Ram64K), remaining)
        }
        Model::Oric1Ram16K => {
            let (board, remaining) = take::<Option<_>>(remaining)?;
            (board.map(Oric::Ram16K), remaining)
        }
    };
    let (recording, remaining) = if version >= RECORDING_VERSION {
        take::<Option<TapeRecording>>(remaining)?
    } else {
        (None, remaining)
    };
    let (attributes, trailing) = if version == SNAPSHOT_VERSION {
        take::<Option<SerialAttributes>>(remaining)?
    } else {
        (None, remaining)
    };
    let has_machine = machine.is_some();
    if recording.is_some() != (has_machine && version >= RECORDING_VERSION) {
        return Err(MachineError::InvalidSnapshot {
            reason: "invalid cassette recording payload".into(),
        });
    }
    let has_attributes = has_machine && version == SNAPSHOT_VERSION;
    if attributes.is_some() != has_attributes || (version > LEGACY_VERSION && !trailing.is_empty())
    {
        return Err(MachineError::InvalidSnapshot {
            reason: "invalid ULA register payload".into(),
        });
    }
    if let Some(machine) = &mut machine {
        if let Some(recording) = recording {
            machine.restore_tape_recording(recording);
        }
        match attributes {
            Some(attributes) => machine.restore_serial_attributes(attributes),
            // Older versions painted a line when it ended, so one saved
            // part-way along has nothing of that line yet.
            None => machine.rescan_line(),
        }
    }
    runtime.set_time(MachineTime::new(time));
    runtime.set_machine(machine);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SnapshotRefV8, decode};
    use crate::profiles::Model;
    use crate::runtime::OricRuntime;
    use emu198x_shell::MachineError;
    use sha2::{Digest, Sha256};

    /// A future-version envelope is rejected before any state is touched.
    #[test]
    fn decode_rejects_unsupported_version() {
        let mut runtime = OricRuntime::blank(Model::Atmos);
        let bytes = postcard::to_allocvec(&SnapshotRefV8 {
            version: 999,
            time: 0,
            model_id: runtime.model().model_id(),
            machine: None,
        })
        .expect("synthetic envelope should encode");

        let err = decode(&mut runtime, &bytes).expect_err("future version should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains("unsupported snapshot version"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }

    #[test]
    fn decode_rejects_old_schema_before_reading_payload() {
        let mut runtime = OricRuntime::blank(Model::Atmos);
        let before = super::encode(&runtime).expect("snapshot");
        // Deliberately no payload: full deserialisation would fail first.
        let bytes = postcard::to_allocvec(&(super::LEGACY_VERSION - 1)).expect("version");
        let err = decode(&mut runtime, &bytes).expect_err("old schema must reject");
        assert!(matches!(err, MachineError::InvalidSnapshot { reason }
            if reason == format!("unsupported snapshot version {}; expected {} to {}",
                super::LEGACY_VERSION - 1, super::LEGACY_VERSION, super::SNAPSHOT_VERSION)));
        assert_eq!(super::encode(&runtime).expect("unchanged snapshot"), before);
    }

    #[test]
    fn version_eight_restores_machine_with_an_empty_recorder() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let mut baseline =
                    OricRuntime::new(Model::Atmos, vec![0; 0x4000]).expect("runtime");
                baseline.machine_mut().expect("machine").poke(0x5000, 0x6d);
                baseline.set_time(emu198x_shell::MachineTime::new(123));
                let bytes = postcard::to_allocvec(&SnapshotRefV8 {
                    version: super::LEGACY_VERSION,
                    time: 123,
                    model_id: Model::Atmos.model_id(),
                    machine: baseline.machine(),
                })
                .expect("version 8 envelope");
                // SHA-256 of this state written by 8710236's v8 runtime.
                let digest: String = Sha256::digest(&bytes)
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                assert_eq!(
                    digest,
                    "4c9815d19b71c18b5bb575ba9d67bc7918662472747c114cd78ed972e46689d8"
                );
                let mut restored = OricRuntime::blank(Model::Atmos);
                decode(&mut restored, &bytes).expect("legacy restore");
                let machine = restored.machine().expect("restored machine");
                assert_eq!(machine.peek(0x5000), 0x6d);
                assert!(machine.tape_recording().active().is_empty());
                assert!(machine.tape_recording().completed().is_empty());
                assert_eq!(emu198x_shell::MachineCore::time(&restored).get(), 123);
            })
            .expect("spawn")
            .join()
            .expect("restore test");
    }

    #[test]
    fn current_version_rejects_missing_and_trailing_data() {
        let mut runtime = OricRuntime::blank(Model::Atmos);
        let original = super::encode(&runtime).expect("empty envelope");
        let mut damaged = original.clone();
        damaged.push(0);
        assert!(decode(&mut runtime, &damaged).is_err());
        assert!(decode(&mut runtime, &original[..original.len() - 1]).is_err());
        assert_eq!(
            super::encode(&runtime).expect("unchanged snapshot"),
            original
        );
    }

    /// The state the two part-way tests start from: a blank screen, stopped
    /// inside the display part of line 3.
    fn part_way_along_line_three() -> OricRuntime {
        let mut runtime = OricRuntime::new(Model::Atmos, vec![0; 0x4000]).expect("runtime");
        let machine = runtime.machine_mut().expect("machine");
        while machine.cpu_cycles() < 3 * 64 + 12 {
            machine.step_instruction();
        }
        assert!(machine.cpu_cycles() < 3 * 64 + 20);
        runtime
    }

    fn line_three(runtime: &OricRuntime) -> [u32; 240] {
        let machine = runtime.machine().expect("machine");
        machine.framebuffer()[3 * 240..4 * 240]
            .try_into()
            .expect("a line")
    }

    fn on_a_big_stack(test: fn()) {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(test)
            .expect("spawn")
            .join()
            .expect("restore test");
    }

    /// Version 9 painted line 3 only when it ended, from RAM as it stood then.
    /// A save made part-way along it has to go on to show that line whole.
    #[test]
    fn version_nine_saved_part_way_along_a_line_still_paints_it() {
        on_a_big_stack(|| {
            let mut baseline = part_way_along_line_three();
            // Red paper in the first cell, which the beam has passed.
            baseline.machine_mut().expect("machine").poke(0xBB80, 0x11);
            let machine = baseline.machine();
            let bytes = postcard::to_allocvec(&(
                SnapshotRefV8 {
                    version: super::RECORDING_VERSION,
                    time: 0,
                    model_id: Model::Atmos.model_id(),
                    machine,
                },
                machine.map(crate::machine::Oric::tape_recording),
            ))
            .expect("version 9 envelope");
            // SHA-256 of this state saved by the released 0.49.1 runtime.
            let digest: String = Sha256::digest(&bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            assert_eq!(
                digest,
                "fb71cf1c99d5053f2e9247c1cffd96da7bb6e702216d7d8030f379e93e04bc8d"
            );
            let mut restored = OricRuntime::blank(Model::Atmos);
            decode(&mut restored, &bytes).expect("version 9 restore");
            restored.machine_mut().expect("machine").run_frame();
            assert_eq!(line_three(&restored), [0xFFFF_0000; 240]);
        });
    }

    /// The paper colour a passed cell set lives only in the ULA once the
    /// program has overwritten that cell, so a save has to carry it.
    #[test]
    fn a_save_part_way_along_a_line_keeps_the_ula_registers() {
        on_a_big_stack(|| {
            let mut runtime = OricRuntime::new(Model::Atmos, vec![0; 0x4000]).expect("runtime");
            let machine = runtime.machine_mut().expect("machine");
            machine.poke(0xBB80, 0x11);
            while machine.cpu_cycles() < 3 * 64 + 12 {
                machine.step_instruction();
            }
            machine.poke(0xBB80, 0x12);
            let bytes = super::encode(&runtime).expect("snapshot");
            let mut restored = OricRuntime::blank(Model::Atmos);
            decode(&mut restored, &bytes).expect("restore");
            for runtime in [&mut runtime, &mut restored] {
                runtime.machine_mut().expect("machine").run_frame();
                assert_eq!(line_three(runtime), [0xFFFF_0000; 240]);
            }
            assert_eq!(
                super::encode(&restored).expect("restored"),
                super::encode(&runtime).expect("continuous")
            );
        });
    }

    /// The 16K board saves its own 16 KB, and neither Oric-1 takes the other's
    /// save.
    #[test]
    fn a_16k_save_loads_only_into_a_16k_oric_1() {
        on_a_big_stack(|| {
            let new = |model| OricRuntime::new(model, vec![0; 0x4000]).expect("runtime");
            let mut live = new(Model::Oric1Ram16K);
            let machine = live.machine_mut().expect("machine");
            // Red paper, left in the ULA part-way along line 3.
            machine.poke(0x3B80, 0x11);
            while machine.cpu_cycles() < 3 * 64 + 12 {
                machine.step_instruction();
            }
            machine.poke(0x3B80, 0x12);
            let small = super::encode(&live).expect("snapshot");
            let large = super::encode(&new(Model::Oric1)).expect("snapshot");
            assert_eq!(large.len() / 0x4000 - small.len() / 0x4000, 3);

            let mut restored = OricRuntime::blank(Model::Oric1Ram16K);
            assert!(decode(&mut restored, &large).is_err());
            assert!(restored.machine().is_none(), "left as it was");
            assert!(decode(&mut OricRuntime::blank(Model::Oric1), &small).is_err());
            decode(&mut restored, &small).expect("restore");
            for runtime in [&mut live, &mut restored] {
                runtime.machine_mut().expect("machine").run_frame();
                assert_eq!(line_three(runtime), [0xFFFF_0000; 240]);
            }
            assert_eq!(
                super::encode(&restored).expect("restored"),
                super::encode(&live).expect("live")
            );
        });
    }

    /// The serial card and its registers come back with the machine, and the
    /// runtime's fitting follows the restored machine.
    ///
    /// The live machine holds 64 KB of RAM inline, and a debug build keeps
    /// several copies on the stack across encode and decode, so this runs on
    /// a thread with room for them.
    #[test]
    fn the_serial_card_round_trips() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(serial_card_round_trip)
            .expect("spawn")
            .join()
            .expect("round trip");
    }

    fn serial_card_round_trip() {
        let mut rom = vec![0xEA; 0x4000];
        rom[0x3FFD] = 0xC0;
        let mut runtime = OricRuntime::new(Model::Atmos, rom.clone()).expect("runtime");
        runtime.set_serial_card(true);
        runtime.machine_mut().expect("machine").poke(0x031E, 0x0B);
        let bytes = super::encode(&runtime).expect("snapshot");

        let mut restored = OricRuntime::new(Model::Atmos, rom).expect("runtime");
        decode(&mut restored, &bytes).expect("restore");
        assert!(restored.serial_card());
        let command = restored
            .machine()
            .and_then(crate::machine::Oric::acia_registers)
            .map(|registers| registers.command);
        assert_eq!(command, Some(0x0B));
    }

    /// A save holds its own ROM, so its keys type what that ROM makes of them.
    #[test]
    fn a_restored_machine_types_with_its_own_roms_keys() {
        on_a_big_stack(|| {
            let quote = |runtime: &OricRuntime| {
                emu198x_shell::MachineCore::keyboard_target(runtime)
                    .and_then(|keyboard| keyboard.keys_for_char('"'))
            };
            let live = OricRuntime::new(Model::Atmos, crate::keyboard::uk_rom()).expect("runtime");
            let bytes = super::encode(&live).expect("snapshot");
            let mut restored =
                OricRuntime::new(Model::Atmos, vec![0; 0x4000]).expect("another ROM");
            assert_ne!(quote(&restored), quote(&live));
            decode(&mut restored, &bytes).expect("restore");
            assert_eq!(quote(&restored), quote(&live));
        });
    }
}
