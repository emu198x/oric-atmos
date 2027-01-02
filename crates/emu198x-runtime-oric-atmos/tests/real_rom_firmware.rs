//! Strict opt-in original-ROM regressions. No firmware is bundled.
use emu198x_runtime_oric_atmos::{Model, OricRuntime};
use emu198x_shell::{FirmwareImage, FirmwareSet};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
const BASIC10: &str = "83d341dab126092f7a6d56f6a92bca0643ff3aa6529d896085004f958c9be2ff";
const BASIC11: &str = "ed28568574716eef5d7c0fde2568d7a47a6e4b1fbca81daff3be05e45723466d";
fn identity(bytes: &[u8], expected: &str) -> Result<(), String> {
    if bytes.len() != 16384 {
        return Err(format!("expected 16384 ROM bytes, got {}", bytes.len()));
    }
    let actual = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if actual != expected {
        return Err(format!(
            "reference ROM SHA-256 mismatch: {actual}, expected {expected}"
        ));
    }
    Ok(())
}
fn fixture(name: &str, expected: &str) -> Vec<u8> {
    let root = PathBuf::from(std::env::var_os("EMU198X_ORIC_REFERENCE_ROM_DIR").expect(
        "set EMU198X_ORIC_REFERENCE_ROM_DIR to the verified basic10.rom/basic11b.rom directory",
    ));
    let bytes = std::fs::read(root.join(name)).expect("reference ROM must exist");
    identity(&bytes, expected).expect("complete reference ROM identity must match before boot");
    bytes
}
fn screen(runtime: &OricRuntime) -> String {
    let sys = runtime.machine().expect("live original firmware");
    (0..28)
        .map(|row| {
            (0..40)
                .map(|col| {
                    let c = sys.peek(0xbb80 + row * 40 + col) & 0x7f;
                    if (32..127).contains(&c) {
                        char::from(c)
                    } else {
                        ' '
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn boot_and_type(model: Model, rom: &[u8]) -> (String, String) {
    let mut firmware = FirmwareSet::new();
    firmware.push(FirmwareImage::new(model.firmware_id(), rom));
    let mut runtime = OricRuntime::from_firmware(model, &firmware)
        .expect("selected model's explicit firmware ID");
    for _ in 0..300 {
        runtime.machine_mut().expect("live").run_frame();
    }
    let boot = screen(&runtime);
    for c in "PRINTASC(STR$(1))\n".chars() {
        let (col, row, shift) = match c {
            'P' => (5, 3, false),
            'R' => (1, 2, false),
            'I' => (5, 1, false),
            'N' => (0, 1, false),
            'T' => (1, 1, false),
            'A' => (6, 5, false),
            'S' => (6, 6, false),
            'C' => (2, 7, false),
            '(' => (3, 1, true),
            ')' => (7, 2, true),
            '$' => (2, 3, true),
            '1' => (0, 5, false),
            '\n' => (7, 5, false),
            _ => panic!("unmapped reference probe key"),
        };
        let sys = runtime.machine_mut().expect("live");
        if shift {
            sys.press_key(4, 4);
        }
        sys.press_key(col, row);
        for _ in 0..4 {
            sys.run_frame();
        }
        sys.release_key(col, row);
        if shift {
            sys.release_key(4, 4);
        }
        for _ in 0..4 {
            sys.run_frame();
        }
    }
    for _ in 0..50 {
        runtime.machine_mut().expect("live").run_frame();
    }
    (boot, screen(&runtime))
}
fn str_result_matches(text: &str, expected: &str) -> bool {
    text.contains("PRINTASC(STR$(1))")
        && !text.contains("ERROR")
        && text.matches("Ready").count() == 2
        && text.lines().any(|line| line.trim() == expected)
}
#[test]
#[ignore = "FIXTURE: needs verified original BASIC 1.0 and 1.1 ROMs; set EMU198X_ORIC_REFERENCE_ROM_DIR"]
fn original_rom_profiles_boot_and_preserve_their_distinct_str_behaviour() {
    for (model, name, hash, banner, free, result) in [
        (
            Model::Oric1,
            "basic10.rom",
            BASIC10,
            "ORIC EXTENDED BASIC V1.0",
            // The Oric Atmos Handbook (1984), p. 157, for the 48K version 1.0.
            Some("47870 BYTES FREE"),
            "2",
        ),
        (
            Model::Oric1Ram16K,
            "basic10.rom",
            BASIC10,
            "ORIC EXTENDED BASIC V1.0",
            // 32 KB fewer.
            Some("15102 BYTES FREE"),
            "2",
        ),
        (
            Model::Atmos,
            "basic11b.rom",
            BASIC11,
            "ORIC EXTENDED BASIC V1.1",
            None,
            "32",
        ),
    ] {
        let rom = fixture(name, hash);
        let (boot, text) = boot_and_type(model, &rom);
        assert!(
            boot.contains(banner) && boot.contains("Ready"),
            "{name}: wrong boot screen\n{boot}"
        );
        if let Some(free) = free {
            assert!(boot.contains(free), "{model:?}: not {free}\n{boot}");
        }
        assert!(
            str_result_matches(&text, result),
            "{name}: wrong ROM-specific STR$ result\n{text}"
        );
        println!("{name}: exact identity, {banner}, Ready and STR$ result {result} verified");
    }
}
#[test]
#[ignore = "FIXTURE: needs verified original BASIC 1.1 ROM; set EMU198X_ORIC_REFERENCE_ROM_DIR"]
fn wrong_rom_and_mutated_images_cannot_pass_the_oric1_reference() {
    let rom = fixture("basic11b.rom", BASIC11);
    assert!(
        identity(&rom, BASIC10).is_err(),
        "Atmos bytes must not pass the Oric-1 identity gate"
    );
    let mut mutated = rom.clone();
    mutated[8192] ^= 1;
    assert!(
        identity(&mutated, BASIC11).is_err(),
        "a changed byte must fail before boot"
    );
    // Deliberately bypass the reference identity gate for this behaviour control.
    // Production still accepts explicitly supplied custom/localised images.
    let (_, text) = boot_and_type(Model::Oric1, &rom);
    assert!(
        str_result_matches(&text, "32"),
        "wrong-ROM control must actually execute Atmos BASIC"
    );
    assert!(
        !str_result_matches(&text, "2"),
        "Atmos must not pass the Oric-1 STR$ regression"
    );
    println!("wrong-ROM identity, one-byte mutation and incorrect STR$ expectation all rejected");
}

mod cassette_recording {
    use super::{BASIC10, BASIC11, fixture, screen};
    use emu198x_runtime_oric_atmos::{Model, OricRuntime};
    use emu198x_shell::script::{ScriptError, ScriptMediaKind, ScriptStep};
    use emu198x_shell::{HeadlessSession, MachineCore, SessionError};
    use std::path::{Path, PathBuf};

    type Session = HeadlessSession<OricRuntime>;

    const MARKER: [u8; 16] = [
        0x6d, 0x2a, 0x9f, 0x53, 0x04, 0x7b, 0xb1, 0xec, 0x1d, 0xa8, 0x50, 0xd7, 0x2c, 0x46, 0x91,
        0xfe,
    ];

    struct Exports(PathBuf);

    impl Exports {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("oric-cassette-replay-{}", std::process::id()));
            std::fs::create_dir(&path).expect("create isolated export directory");
            Self(path)
        }
    }

    impl Drop for Exports {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).expect("remove replay exports");
        }
    }

    fn session(model: Model, rom: &[u8]) -> Session {
        Session::new(
            OricRuntime::new(model, rom.to_vec()).expect("stock ROM"),
            19_968,
        )
    }

    fn boot(model: Model, rom: &[u8]) -> Session {
        let mut session = session(model, rom);
        session.run_frames(200).expect("boot ROM");
        session
    }

    fn type_line(session: &mut Session, line: &str) {
        ScriptStep::TypeString {
            text: format!("{line}\n"),
            hold_frames: Some(4),
            settle_frames: Some(0),
        }
        .execute(session)
        .expect("type through the keyboard matrix");
    }

    fn mount(session: &mut Session, path: &Path) {
        ScriptStep::LoadMedia {
            slot: "tape-1".into(),
            kind: ScriptMediaKind::Tape,
            path: path.to_owned(),
            writable: false,
            cart_type: None,
        }
        .execute(session)
        .expect("mount TAP file");
    }

    fn export(session: &mut Session, path: &Path) -> Result<(), ScriptError> {
        ScriptStep::ExportMedia {
            slot: "tape-1".into(),
            format: "tap".into(),
            path: path.to_owned(),
        }
        .execute(session)
    }

    fn fill(session: &mut Session, start: u16, bytes: [u8; 16]) {
        let machine = session.machine_mut().machine_mut().expect("live machine");
        for (addr, byte) in (start..).zip(bytes) {
            machine.poke(addr, byte);
        }
    }

    fn read(session: &Session, start: u16) -> [u8; 16] {
        let machine = session.machine().machine().expect("live machine");
        std::array::from_fn(|offset| machine.peek(start + u16::try_from(offset).expect("offset")))
    }

    #[track_caller]
    fn finish(session: &mut Session) {
        let machine = session.machine_mut().machine_mut().expect("live machine");
        let deadline = machine.cpu_cycles() + 1_000_000;
        while machine.tape_recording().active().is_empty() && machine.cpu_cycles() < deadline {
            machine.step_instruction();
        }
        assert!(
            !machine.tape_recording().active().is_empty(),
            "ROM must start the relay:\n{}",
            screen(session.machine())
        );
        let machine = session.machine_mut().machine_mut().expect("live machine");
        let deadline = machine.cpu_cycles() + 40_000_000;
        while !machine.tape_recording().active().is_empty() {
            assert!(
                machine.cpu_cycles() < deadline,
                "the ROM must stop the motor"
            );
            machine.step_instruction();
        }
    }

    fn step_into_recording(session: &mut Session, run_count: usize) {
        let machine = session.machine_mut().machine_mut().expect("live machine");
        let deadline = machine.cpu_cycles() + 4_000_000;
        let mut max_runs = 0;
        loop {
            let runs = machine.tape_recording().active();
            max_runs = max_runs.max(runs.len());
            if runs.len() >= run_count
                && runs
                    .last()
                    .is_some_and(|run| (40..180).contains(&run.cycles()))
            {
                break;
            }
            if machine.cpu_cycles() >= deadline {
                let recorded = machine.tape_recording().completed().last().map(Vec::len);
                panic!(
                    "no live pulse at {run_count}, saw {max_runs}, last completed {recorded:?}:\n{}",
                    screen(session.machine())
                );
            }
            machine.step_instruction();
        }
    }

    fn recording_round_trip() {
        let exports = Exports::new();
        for (model, name, hash) in [
            (Model::Atmos, "basic11b.rom", BASIC11),
            (Model::Oric1, "basic10.rom", BASIC10),
            // `$5000` is `$1000` here.
            (Model::Oric1Ram16K, "basic10.rom", BASIC10),
        ] {
            let rom = fixture(name, hash);
            let mut source = boot(model, &rom);
            let old_tape = exports.0.join("original.tap");
            let original = [
                0x16, 0x16, 0x16, 0x24, 0, 0, 0x80, 0, 0x40, 0, 0x40, 0, 0, b'T', 0, 0x60,
            ];
            std::fs::write(&old_tape, original).expect("existing source TAP");
            mount(&mut source, &old_tape);
            fill(&mut source, 0x5000, MARKER);
            type_line(&mut source, "CSAVE\"X\",A20480,E20495");
            assert!(source.machine().export_media("tape-1", "tap").is_err());

            let mut states = Vec::new();
            if model == Model::Atmos {
                // Leader, header, and payload of the 259-byte-leader fast stream.
                for point in [1000, 7080, 7400] {
                    step_into_recording(&mut source, point);
                    states.push(
                        source
                            .snapshot_bytes()
                            .expect("snapshot partway through a pulse"),
                    );
                }
            }
            finish(&mut source);
            let expected_tap = source
                .machine()
                .export_media("tape-1", "tap")
                .expect("fast export");
            let expected_trace = source.machine().machine().expect("live").tape_recording();
            for bytes in states {
                let mut restored = session(model, &rom);
                restored.restore_snapshot(&bytes).expect("resume recording");
                finish(&mut restored);
                assert_eq!(
                    restored.machine().machine().expect("live").tape_recording(),
                    expected_trace
                );
                assert_eq!(
                    restored
                        .machine()
                        .export_media("tape-1", "tap")
                        .expect("restored tape"),
                    expected_tap
                );
            }

            // A slow block and a BASIC file follow the first capture in the same session.
            let mut other = MARKER;
            other.reverse();
            fill(&mut source, 0x5100, other);
            type_line(&mut source, "CSAVE\"Y\",A20736,E20751,S");
            finish(&mut source);
            type_line(&mut source, "10 PRINT 1234");
            type_line(&mut source, "CSAVE\"Z\"");
            finish(&mut source);

            assert!(matches!(
                export(&mut source, &old_tape),
                Err(ScriptError::Session(SessionError::Io(error))) if error.kind() == std::io::ErrorKind::AlreadyExists
            ));
            assert_eq!(std::fs::read(&old_tape).expect("original source"), original);
            let path = exports.0.join(format!("{}.tap", model.variant_id()));
            let tick = source.machine().time();
            export(&mut source, &path).expect("export recording to a new TAP path");
            assert_eq!(source.machine().time(), tick);
            let bytes = std::fs::read(&path).expect("read the exported file");
            let mut restored = session(model, &rom);
            let completed_snapshot = source
                .snapshot_bytes()
                .expect("completed recording snapshot");
            restored
                .restore_snapshot(&completed_snapshot)
                .expect("restore completed recording");
            assert_eq!(
                restored
                    .machine()
                    .export_media("tape-1", "tap")
                    .expect("restored output"),
                bytes
            );
            let files = format198x_tangerine_oric_tap::decode(&bytes).expect("ordinary TAP");
            assert_eq!(
                files
                    .iter()
                    .map(|file| file.name.as_slice())
                    .collect::<Vec<_>>(),
                [b"X", b"Y", b"Z"]
            );
            assert_eq!(files[0].data, MARKER);
            assert_eq!(files[1].data, other);

            let mut playback = boot(model, &rom);
            assert_ne!(read(&playback, 0x5000), MARKER);
            assert_ne!(read(&playback, 0x5100), other);
            mount(&mut playback, &path);
            for (load, address, expected) in [
                ("CLOAD\"X\"", 0x5000, MARKER),
                ("CLOAD\"Y\"", 0x5100, other),
            ] {
                type_line(&mut playback, load);
                playback.run_frames(350).expect("load recorded memory");
                assert_eq!(read(&playback, address), expected, "{name}: {load}");
            }
            type_line(&mut playback, "CLOAD\"Z\"");
            playback.run_frames(350).expect("load recorded BASIC");
            type_line(&mut playback, "RUN");
            let text = screen(playback.machine());
            assert!(
                text.lines().any(|line| line.trim() == "1234"),
                "{name}: {text}"
            );
        }
    }

    /// Both Oric-1s run the same ROM, so what it draws looks the same on each,
    /// though the 16K machine holds it 32 KB lower.
    #[test]
    #[ignore = "FIXTURE: needs the verified BASIC 1.0 ROM in EMU198X_ORIC_REFERENCE_ROM_DIR"]
    fn basic_draws_the_same_pictures_on_both_oric_1s() {
        const TEXT: [&str; 8] = [
            "10 CLS",
            "20 PAPER 4",
            "30 INK 3",
            "40 FOR I=1 TO 15",
            "50 PRINT I,I/3",
            "60 NEXT",
            "LIST",
            "RUN",
        ];
        const HIRES: [&str; 4] = ["HIRES", "CURSET 120,100,3", "CIRCLE 70,1", "DRAW 60,40,1"];
        let rom = fixture("basic10.rom", BASIC10);
        let [large, small] = [Model::Oric1, Model::Oric1Ram16K].map(|model| {
            let mut session = boot(model, &rom);
            [&TEXT[..], &HIRES, &["TEXT", "LIST"]].map(|lines| {
                for line in lines {
                    type_line(&mut session, line);
                    session.run_frames(100).expect("run");
                }
                // Hide the cursor, whose flash has its own phase.
                type_line(&mut session, "POKE 618,2");
                session.run_frames(50).expect("run");
                let machine = session.machine().machine().expect("live");
                (machine.ula_mode(), machine.framebuffer().to_vec())
            })
        });
        for (name, mode, (large, small)) in [
            ("TEXT", 2, (&large[0], &small[0])),
            ("HIRES", 6, (&large[1], &small[1])),
            ("TEXT again", 2, (&large[2], &small[2])),
        ] {
            let ink = small.1.iter().filter(|&&pixel| pixel != small.1[0]);
            assert!(ink.count() > 200, "{name}: a blank picture");
            assert_eq!((large.0, small.0), (mode, mode), "{name}: mode");
            assert!(large.1 == small.1, "{name}: picture");
        }
    }

    #[test]
    #[ignore = "FIXTURE: needs verified BASIC 1.0 and 1.1 ROMs in EMU198X_ORIC_REFERENCE_ROM_DIR"]
    fn recording_exports_and_reloads_from_the_shared_session() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(recording_round_trip)
            .expect("spawn ROM replay")
            .join()
            .expect("ROM replay");
    }
}

mod typing {
    use super::{BASIC10, BASIC11, fixture, screen};
    use emu198x_runtime_oric_atmos::{Model, OricRuntime};
    use emu198x_shell::script::ScriptStep;
    use emu198x_shell::{HeadlessSession, MachineCore};

    /// The machine's own name for what it draws: codes 95 and 96 are `£` and
    /// `©` (*The Oric Atmos Handbook*, 1984, Appendix 4, p. 230).
    fn drawn(text: &str) -> String {
        text.replace('_', "£").replace('`', "©")
    }

    fn type_text(session: &mut HeadlessSession<OricRuntime>, text: &str) {
        ScriptStep::TypeString {
            text: text.to_owned(),
            hold_frames: None,
            settle_frames: None,
        }
        .execute(session)
        .unwrap_or_else(|error| panic!("type {text:?}: {error}"));
    }

    fn machines() -> [(Model, Vec<u8>); 2] {
        [
            (Model::Oric1, fixture("basic10.rom", BASIC10)),
            (Model::Atmos, fixture("basic11b.rom", BASIC11)),
        ]
    }

    fn on_a_big_stack(test: fn()) {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(test)
            .expect("spawn")
            .join()
            .expect("typing test");
    }

    #[test]
    #[ignore = "FIXTURE: needs verified BASIC 1.0 and 1.1 ROMs in EMU198X_ORIC_REFERENCE_ROM_DIR"]
    fn every_character_with_a_key_appears_as_itself() {
        on_a_big_stack(|| {
            for (model, rom) in machines() {
                let runtime = OricRuntime::new(model, rom).expect("stock ROM");
                let mut session = HeadlessSession::new(runtime, 19_968);
                session.run_frames(200).expect("boot ROM");
                // Each run is a line of its own, so a wrong key shows as one.
                for text in [
                    " !\"#$%&'()*+,-./0123456789:;<=>?@",
                    "ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^£{|}",
                    "PRINT \"A@B\"",
                ] {
                    type_text(&mut session, text);
                    let text_screen = drawn(&screen(session.machine()));
                    assert!(
                        text_screen.contains(text),
                        "{model:?}: typed {text:?}\n{text_screen}"
                    );
                    type_text(&mut session, "\n");
                    session.run_frames(20).expect("run the line");
                }
                let text_screen = screen(session.machine());
                assert!(
                    text_screen.lines().any(|line| line.trim() == "A@B"),
                    "{model:?}: the quoted string must print\n{text_screen}"
                );
            }
        });
    }

    /// A chord that lands part-way through the ROM's keyboard scan must not
    /// lose its shift, so type at moments all through three scans.
    #[test]
    #[ignore = "FIXTURE: needs verified BASIC 1.0 and 1.1 ROMs in EMU198X_ORIC_REFERENCE_ROM_DIR"]
    fn shift_counts_at_any_moment_of_the_keyboard_scan() {
        on_a_big_stack(|| {
            for (model, rom) in machines() {
                let mut runtime = OricRuntime::new(model, rom).expect("stock ROM");
                let machine = runtime.machine_mut().expect("live");
                for _ in 0..250 {
                    machine.run_frame();
                }
                let plain = screen(&runtime).matches('7').count();
                for _ in 0..60 {
                    let saved = runtime.snapshot().expect("save");
                    let mut trial = OricRuntime::blank(model);
                    trial.restore(&saved).expect("restore");
                    let mut session = HeadlessSession::new(trial, 19_968);
                    type_text(&mut session, "&");
                    let text = screen(session.machine());
                    assert!(text.contains('&'), "{model:?}: no &\n{text}");
                    assert_eq!(text.matches('7').count(), plain, "{model:?}: a 7\n{text}");

                    let machine = runtime.machine_mut().expect("live");
                    let next = machine.cpu_cycles() + 500;
                    while machine.cpu_cycles() < next {
                        machine.step_instruction();
                    }
                }
            }
        });
    }
}
