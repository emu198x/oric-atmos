//! Stock-ROM cassette replay. Samples the driven VIA pins after each board tick.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::test_board::{OricAtmos, OricModel};

const START: u16 = 0x5000;
const MARKER: [u8; 16] = [
    0x6d, 0x2a, 0x9f, 0x53, 0x04, 0x7b, 0xb1, 0xec, 0x1d, 0xa8, 0x50, 0xd7, 0x2c, 0x46, 0x91, 0xfe,
];

fn boot(rom: &[u8]) -> OricAtmos {
    let mut machine = OricAtmos::new(rom.to_vec(), OricModel::Atmos);
    frames(&mut machine, 200);
    machine
}

fn frames(machine: &mut OricAtmos, count: usize) {
    for _ in 0..count {
        machine.run_frame();
    }
}

fn type_command(machine: &mut OricAtmos, command: &str) {
    for key in command.chars() {
        let (col, row, shift) = match key {
            'A' => (6, 5, false),
            'C' => (2, 7, false),
            'D' => (1, 7, false),
            'E' => (6, 3, false),
            'L' => (7, 1, false),
            'O' => (5, 2, false),
            'S' => (6, 6, false),
            'V' => (0, 3, false),
            'X' => (0, 6, false),
            '0' => (7, 2, false),
            '2' => (2, 6, false),
            '4' => (2, 3, false),
            '5' => (0, 2, false),
            '8' => (7, 0, false),
            '9' => (3, 1, false),
            ',' => (4, 1, false),
            '"' => (2, 6, true),
            _ => panic!("no matrix mapping for {key:?}"),
        };
        if shift {
            machine.press_key(4, 4);
        }
        machine.press_key(col, row);
        frames(machine, 4);
        machine.release_key(col, row);
        if shift {
            machine.release_key(4, 4);
        }
        frames(machine, 4);
    }
}

#[derive(Default)]
struct Edges {
    last_edge: Option<u64>,
    level: Option<bool>,
    intervals: Vec<u64>,
}

impl Edges {
    fn sample(&mut self, cycle: u64, level: bool) {
        if self.level.is_some_and(|old| old != level)
            && let Some(last) = self.last_edge.replace(cycle)
        {
            self.intervals.push(cycle - last);
        }
        self.level = Some(level);
    }
}

fn capture(machine: &mut OricAtmos) -> (Vec<u64>, Vec<u64>) {
    let mut pb7 = Edges::default();
    let mut cb2 = Edges::default();
    let mut motor_seen = false;
    machine.press_key(7, 5);
    for tick in 0..40_000_000 {
        if tick == 80_000 {
            machine.release_key(7, 5);
        }
        machine.tick_cpu_cycle();
        let via = machine.via();
        if via.orb() & via.peek(0x02) & 0x40 != 0 {
            motor_seen = true;
            pb7.sample(machine.cpu_cycles(), via.port_b_drive_state() & 0x80 != 0);
            cb2.sample(machine.cpu_cycles(), via.cb2_out);
        } else if motor_seen {
            return (pb7.intervals, cb2.intervals);
        }
    }
    let screen: String = (0xbb80..0xbb80 + 28 * 40)
        .map(|addr| char::from(machine.peek(addr) & 0x7f))
        .collect();
    panic!("CSAVE did not finish its motor window: {screen:?}");
}

// This decoder is a test instrument for the observed ROM signal. It requires
// the exact timer durations and checks each start, parity, and stop bit.
#[derive(Clone, Copy, Debug)]
enum Speed {
    Fast,
    Slow,
}

impl Speed {
    fn bit(self, remaining: &mut &[u64]) -> Option<bool> {
        let one = *remaining.first()? == 210;
        let pattern: &[u64] = match (self, one) {
            (Self::Fast, true) => &[210, 210],
            (Self::Fast, false) => &[418, 210],
            (Self::Slow, true) => &[210; 16],
            (Self::Slow, false) => &[418; 8],
        };
        *remaining = remaining.strip_prefix(pattern)?;
        Some(one)
    }
}

fn decode(mut remaining: &[u64], speed: Speed) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(start) = remaining.iter().position(|&duration| duration != 210) {
        remaining = &remaining[start..];
        if speed.bit(&mut remaining)? {
            return None;
        }
        let mut byte = 0_u8;
        for shift in 0..8 {
            byte |= u8::from(speed.bit(&mut remaining)?) << shift;
        }
        let odd = byte.count_ones() % 2 == 1;
        if speed.bit(&mut remaining)? == odd {
            return None;
        }
        for _ in 0..3 {
            if !speed.bit(&mut remaining)? {
                return None;
            }
        }
        bytes.push(byte);
    }
    (!bytes.is_empty()).then_some(bytes)
}

#[test]
#[ignore = "FIXTURE: needs the stock Oric Atmos ROM"]
fn csave_memory_block_waveforms() {
    let rom = std::env::var_os("EMU198X_ORIC_ATMOS_ROM").map_or_else(
        || {
            PathBuf::from(std::env::var_os("HOME").expect("home directory"))
                .join(".emu198x/roms/oric/oric.rom")
        },
        PathBuf::from,
    );
    let rom = std::fs::read(rom).expect("stock Oric Atmos ROM");
    assert_eq!(rom.len(), 0x4000);
    let mut expected = vec![0x16; 259];
    expected.extend_from_slice(&[0x24, 0, 0, 0x80, 0, 0x50, 0x0f, 0x50, 0, 0, b'X', 0]);
    expected.extend_from_slice(&MARKER);
    for (speed, command) in [
        (Speed::Fast, "CSAVE\"X\",A20480,E20495"),
        (Speed::Slow, "CSAVE\"X\",A20480,E20495,S"),
    ] {
        let mut machine = boot(&rom);
        for (addr, byte) in (START..).zip(MARKER) {
            machine.poke(addr, byte);
        }
        type_command(&mut machine, command);
        let (mut pb7, cb2) = capture(&mut machine);
        let mut histogram = BTreeMap::new();
        for &duration in &pb7 {
            *histogram.entry(duration).or_insert(0) += 1;
        }
        println!(
            "{speed:?}: PB7={} CB2={} {histogram:?}",
            pb7.len(),
            cb2.len()
        );
        let tape = decode(&pb7, speed).expect("PB7 must carry the complete file");
        assert_eq!(tape, expected, "{speed:?} decoded TAP");
        assert!(cb2.is_empty());
        assert!(decode(&cb2, speed).is_none(), "CB2 cannot decode a file");

        let mut reloaded = boot(&rom);
        let addresses = START..START + u16::try_from(MARKER.len()).expect("marker length");
        assert_ne!(
            addresses
                .clone()
                .map(|addr| reloaded.peek(addr))
                .collect::<Vec<_>>(),
            MARKER,
        );
        reloaded.insert_tape(tape);
        type_command(&mut reloaded, "CLOAD\"X\"");
        reloaded.press_key(7, 5);
        frames(&mut reloaded, 4);
        reloaded.release_key(7, 5);
        frames(&mut reloaded, 400);
        let loaded: Vec<_> = addresses.map(|addr| reloaded.peek(addr)).collect();
        assert_eq!(loaded, MARKER, "{speed:?} recording reloaded as TAP");

        let midpoint = pb7.len() / 2;
        pb7[midpoint] = 300;
        assert!(
            decode(&pb7, speed).is_none(),
            "unrecognised pulse in the leader"
        );
    }
}
