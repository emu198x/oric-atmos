//! Postcard-encoded snapshot envelope for the Oric runtime.
//!
//! Serialises the **live machine** (6502, VIA 6522, AY-3-8910 PSG, ROM, RAM,
//! and framebuffer) so a restore resumes exactly, rather than the old bootstrap
//! envelope that cold-booted from the ROM. Mirrors the SG-1000 / Game Boy
//! shape: a borrowing envelope for encode (no clone), an owning envelope for
//! decode.

use emu198x_machine_oric_atmos::{OricAtmos, TapeRecording};
use emu198x_shell::{MachineCore, MachineError, MachineTime};
use serde::{Deserialize, Serialize};

use crate::runtime::OricRuntime;

// Bumped to 6: the machine now carries the expansion port's ROMDIS and MAP
// lines. postcard is not self-describing, so added fields shift every byte
// after them.
// Version 7 preserves the VIA timer 2 load phase (#1677).
// Version 8 adds the optional 6551 serial card and its crystal remainder
// (#1303).
// Version 9 appends the cassette recorder to the version-8 machine payload.
const SNAPSHOT_VERSION: u16 = 9;
const LEGACY_VERSION: u16 = 8;

/// Borrowing envelope used during encode — avoids cloning the live machine.
#[derive(Serialize)]
struct SnapshotRefV8<'a> {
    version: u16,
    time: u64,
    model_id: &'a str,
    machine: Option<&'a OricAtmos>,
}

/// Owning envelope used during decode.
#[derive(Deserialize)]
struct SnapshotV8 {
    version: u16,
    time: u64,
    model_id: String,
    machine: Option<Box<OricAtmos>>,
}

#[derive(Serialize)]
struct SnapshotRefV9<'a> {
    core: SnapshotRefV8<'a>,
    recording: Option<&'a TapeRecording>,
}

pub(crate) fn encode(runtime: &OricRuntime) -> Result<Vec<u8>, MachineError> {
    let machine = runtime.machine();
    let snapshot = SnapshotRefV9 {
        core: SnapshotRefV8 {
            version: SNAPSHOT_VERSION,
            time: runtime.time().get(),
            model_id: runtime.model().model_id(),
            machine,
        },
        recording: machine.map(OricAtmos::tape_recording),
    };
    postcard::to_allocvec(&snapshot).map_err(|reason| MachineError::InvalidSnapshot {
        reason: format!("encode failed: {reason}"),
    })
}

pub(crate) fn decode(runtime: &mut OricRuntime, bytes: &[u8]) -> Result<(), MachineError> {
    fn failed(reason: postcard::Error) -> MachineError {
        MachineError::InvalidSnapshot {
            reason: format!("decode failed: {reason}"),
        }
    }

    let (version, _) = postcard::take_from_bytes::<u16>(bytes).map_err(failed)?;
    if !matches!(version, LEGACY_VERSION | SNAPSHOT_VERSION) {
        return Err(MachineError::InvalidSnapshot {
            reason: format!(
                "unsupported snapshot version {version}; expected {LEGACY_VERSION} or {SNAPSHOT_VERSION}"
            ),
        });
    }
    let (mut snapshot, remaining) =
        postcard::take_from_bytes::<SnapshotV8>(bytes).map_err(failed)?;
    if version == SNAPSHOT_VERSION {
        let (recording, trailing) =
            postcard::take_from_bytes::<Option<TapeRecording>>(remaining).map_err(failed)?;
        if !trailing.is_empty() || recording.is_some() != snapshot.machine.is_some() {
            return Err(MachineError::InvalidSnapshot {
                reason: "invalid cassette recording payload".into(),
            });
        }
        if let (Some(machine), Some(recording)) = (&mut snapshot.machine, recording) {
            machine.restore_tape_recording(recording);
        }
    }
    debug_assert_eq!(snapshot.version, version);
    if snapshot.model_id != runtime.model().model_id() {
        return Err(MachineError::InvalidSnapshot {
            reason: format!(
                "snapshot model {} does not match runtime model {}",
                snapshot.model_id,
                runtime.model().model_id()
            ),
        });
    }
    runtime.set_time(MachineTime::new(snapshot.time));
    runtime.set_machine(snapshot.machine);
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
            if reason == format!("unsupported snapshot version {}; expected {} or {}",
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
    fn version_nine_rejects_missing_and_trailing_recording_data() {
        let mut runtime = OricRuntime::blank(Model::Atmos);
        let original = super::encode(&runtime).expect("empty version 9 envelope");
        let mut damaged = original.clone();
        damaged.push(0);
        assert!(decode(&mut runtime, &damaged).is_err());
        assert!(decode(&mut runtime, &original[..original.len() - 1]).is_err());
        assert_eq!(
            super::encode(&runtime).expect("unchanged snapshot"),
            original
        );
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
            .and_then(emu198x_machine_oric_atmos::OricAtmos::acia_registers)
            .map(|registers| registers.command);
        assert_eq!(command, Some(0x0B));
    }
}
