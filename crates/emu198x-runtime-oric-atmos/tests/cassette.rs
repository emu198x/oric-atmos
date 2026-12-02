use emu198x_runtime_oric_atmos::{Model, OricRuntime};
use emu198x_shell::{MachineCore, MachineError, MediaImage, MediaKind, MediaSet, ResetKind};

fn tap() -> Vec<u8> {
    vec![
        0x16, 0x16, 0x16, 0x24, 0, 0, 0x80, 0, 0x40, 0x00, 0x40, 0x00, 0, b'T', 0, 0x60,
    ]
}

fn runtime() -> OricRuntime {
    OricRuntime::new(Model::Atmos, vec![0; 16 * 1024]).expect("synthetic ROM builds")
}

fn load(runtime: &mut OricRuntime, bytes: &[u8]) -> Result<(), MachineError> {
    let mut media = MediaSet::new();
    media.push(MediaImage::new("tape-1", MediaKind::Tape, bytes));
    runtime.load_media(&media)
}

#[test]
fn valid_tap_mounts_and_survives_reset() {
    let mut runtime = runtime();
    load(&mut runtime, &tap()).expect("valid TAP mounts");
    assert!(runtime.machine().expect("machine exists").tape_loaded());
    runtime.reset(ResetKind::Hard);
    assert!(runtime.machine().expect("machine exists").tape_loaded());
}

#[test]
fn malformed_tap_is_invalid_media() {
    let mut runtime = runtime();
    match load(&mut runtime, b"not a TAP") {
        Err(MachineError::InvalidMedia { slot, .. }) => assert_eq!(slot, "tape-1"),
        other => panic!("expected InvalidMedia, got {other:?}"),
    }
}

#[test]
fn unknown_slot_is_rejected() {
    let mut runtime = runtime();
    let bytes = tap();
    let mut media = MediaSet::new();
    media.push(MediaImage::new("tape-2", MediaKind::Tape, &bytes));
    match runtime.load_media(&media) {
        Err(MachineError::UnknownMediaSlot { slot }) => assert_eq!(slot, "tape-2"),
        other => panic!("expected UnknownMediaSlot, got {other:?}"),
    }
}

fn cassette_fixture() -> OricRuntime {
    let mut rom = vec![0xea; 0x4000];
    rom[0x3ffc..0x3ffe].copy_from_slice(&0xc000_u16.to_le_bytes());
    let mut runtime = OricRuntime::new(Model::Atmos, rom).expect("NOP ROM");
    let machine = runtime.machine_mut().expect("machine");
    // Complete power-on reset before counting NOP clocks.
    for _ in 0..4 {
        machine.step_instruction();
    }
    runtime
}

fn output_pulses(runtime: &mut OricRuntime, pulses: &[u32]) {
    let machine = runtime.machine_mut().expect("machine");
    // Output both PB6 (motor) and PB7. The flanking runs end at the
    // recording boundary so only the requested durations are full pulses.
    machine.poke(0x0302, 0xc0);
    let durations = std::iter::once(2).chain(pulses.iter().copied()).chain([2]);
    let mut level = 0;
    for duration in durations {
        machine.cpu_mut().regs.pc = 0xc000; // Reuse the NOP span for each interval.
        machine.poke(0x0300, 0x40 | level);
        for _ in 0..duration / 2 {
            let clocks = machine.step_instruction();
            assert_eq!(
                clocks,
                2,
                "cycle {} address {:04X}",
                machine.cpu_cycles(),
                machine.cpu().addr
            );
        }
        level ^= 0x80;
    }
}

fn stop_motor(runtime: &mut OricRuntime) {
    let machine = runtime.machine_mut().expect("machine");
    // Drop the PB6 direction, leaving the ORB high to distinguish a driven
    // relay from a latch that still holds the old value.
    machine.poke(0x0302, 0x80);
    machine.step_instruction();
}

fn fast_pulses(bytes: &[u8]) -> Vec<u32> {
    let mut pulses = Vec::new();
    for &byte in bytes {
        let data = (0..8).map(|index| byte & (1 << index) != 0);
        let frame = std::iter::once(false).chain(data).chain([
            byte.count_ones() % 2 == 0,
            true,
            true,
            true,
        ]);
        for mark in frame {
            pulses.extend_from_slice(&[if mark { 210 } else { 418 }, 210]);
        }
    }
    pulses
}

#[test]
fn export_uses_captured_output_and_preserves_an_active_window_across_restore() {
    let mut runtime = cassette_fixture();
    load(&mut runtime, &tap()).expect("mount playback before recording");
    assert!(runtime.export_media("tape-1", "tap").is_err());
    assert!(runtime.export_media("tape-2", "tap").is_err());
    assert!(runtime.export_media("tape-1", "uef").is_err());
    assert!(
        OricRuntime::blank(Model::Atmos)
            .export_media("tape-1", "tap")
            .is_err()
    );

    let mut output = tap();
    *output.last_mut().expect("payload") = 0xd3;
    output_pulses(&mut runtime, &fast_pulses(&output));
    assert!(runtime.export_media("tape-1", "tap").is_err());
    let snapshot = runtime.snapshot().expect("active snapshot");
    let mut restored = cassette_fixture();
    restored
        .restore(&snapshot)
        .expect("restore current motor window");
    stop_motor(&mut restored);
    assert!(restored.machine().expect("machine").tape_loaded());
    assert_eq!(
        restored
            .export_media("tape-1", "tap")
            .expect("completed TAP"),
        output
    );
}

#[test]
fn invalid_and_unsupported_recordings_survive_failed_conversion() {
    for (pulses, expected) in [
        (vec![210, 330, 418], "supported Oric ROM framing"),
        (
            {
                let mut array = tap();
                array[5] = 1; // nonzero array flag in an otherwise valid frame
                fast_pulses(&array)
            },
            "array",
        ),
        (
            {
                let mut unknown = tap();
                unknown[6] = 0x42;
                fast_pulses(&unknown)
            },
            "unsupported Oric TAP file type",
        ),
    ] {
        let mut runtime = cassette_fixture();
        output_pulses(&mut runtime, &pulses);
        stop_motor(&mut runtime);
        let before = runtime.snapshot().expect("snapshot with raw signal");
        let error = runtime
            .export_media("tape-1", "tap")
            .expect_err("reject conversion");
        assert!(error.to_string().contains(expected), "{error}");
        assert_eq!(runtime.snapshot().expect("snapshot after error"), before);
    }
}
