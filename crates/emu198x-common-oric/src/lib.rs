//! The wiring every Oric board shares.
//!
//! [`OricCore`] is a whole Oric apart from two things its board settles: how
//! much RAM is fitted, and which models were sold on it. The machine crates
//! settle them. `emu198x-machine-oric-atmos` is the 64 KB board of the 48K
//! Oric-1 and the Atmos, and `emu198x-machine-oric-1-16k` is the 16K Oric-1.
//!
//! Fresh-write against the workspace pin-driven bus pattern (RULES.md
//! rule 6). The donor at `Emu198x-Oldest/crates/emu198x-machine-oric-atmos`
//! used the deprecated `emu_core::Bus` callback and could not port
//! directly; this file uses it as a system spec — VIA at `$0300-$03FF`,
//! AY-via-VIA routing through CA2 (BC1) and CB2 (BDIR), 8×8 keyboard
//! scan via VIA row selection / PB3 sense and AY column drive, TEXT + HIRES
//! ULA video modes with serial attributes — but the wiring is written
//! against [`emu198x_mos_6502::M6502`]'s public pin fields and the
//! `emu198x-mos-via-6522` chip crate's pin-truth surface.
//!
//! # The Oric
//!
//! The Oric-1 (1983) and Atmos (1984) are 6502-based home computers
//! from Tangerine / Oric Products International. Particularly strong
//! in France, where Loriciels and ESAT made the Atmos the de-facto
//! French home-computer machine in the mid-1980s. Famous for the
//! distinctive **AY-via-VIA wiring**: the AY-3-8912 isn't directly
//! addressable — VIA port A carries the AY data bus, CA2 is wired
//! to AY's BC1 pin, and CB2 to AY's BDIR pin. Software sets PCR
//! into one of four (BDIR, BC1) modes to drive the AY.
//!
//! - **CPU:** 6502A @ 1 MHz
//! - **VIA:** MOS 6522 at `$0300-$030F` (mirrored across `$0300-$03FF`)
//! - **PSG:** AY-3-8912 @ 1 MHz — via our `emu198x-gi-ay-3-8912` crate
//! - **ULA:** custom — TEXT (40×28) + HIRES (200 lines + 3 text rows)
//! - **RAM:** 64 KB of DRAM on the 48K Oric-1 and the Atmos alike, 48 KB of
//!   it below the ROM; 16 KB on the 16K Oric-1
//! - **ROM:** 16 KB BASIC + OS at `$C000-$FFFF`
//!
//! # Memory map
//!
//! | Range         | Contents                                       |
//! |---------------|------------------------------------------------|
//! | `$0000-$02FF` | Zero page + system + stack                     |
//! | `$0300-$03FF` | VIA 6522 (every 16 bytes mirror the registers) |
//! | `$0400-$BFFF` | RAM (47.75 KB; 16 KB further under the ROM)    |
//! | `$A000-$BFFF` | HIRES bitmap (top of RAM, doubles as RAM)      |
//! | `$BB80-$BFFF` | TEXT screen + HIRES top 3 text rows ($BF68)    |
//! | `$B400-$BBFF` | Character generator (read by ULA)              |
//! | `$C000-$FFFF` | 16 KB BASIC + OS ROM                           |
//!
//! The ROM is the visible image at `$C000-$FFFF` until an expansion peripheral
//! drives the port's ROMDIS and MAP lines, which bring out the RAM beneath;
//! `expansion_port.rs` says what each one does.
//!
//! # A board with less RAM
//!
//! The ULA decodes the same map on every board. On a 16 KB board "the top two
//! address bits (A14 and A15) are ignored, and the bottom fourteen bits only
//! are used" (Oric Products International service manual, 1984, p. 11), so the
//! same RAM answers at `$0000`, `$4000` and `$8000`, for the 6502 and the ULA
//! alike: the TEXT screen at `$BB80` is also at `$3B80`. Only page 3 itself is
//! the VIA, so the RAM hidden behind it shows at `$4300` and `$8300`.
//!
//! # AY-via-VIA scheme
//!
//! VIA port A = AY data bus. CA2 → AY BC1; CB2 → AY BDIR.
//!
//! The original Oric-1 48K schematic connects IC6 CA2 (pin 39) to IC4
//! BC1 (pin 20), and IC6 CB2 (pin 19) to IC4 BDIR (pin 18). The Oric
//! Products International service manual (1984), p. 53, identifies IC4
//! as AY-3-8912; pp. 16–20 describe sound, keyboard, tape and printer I/O.
//! See the [original schematic](https://homepages.uni-regensburg.de/~hep09515/oric1/oric1-1p.gif).
//!
//! | BDIR | BC1 | Operation                              |
//! |------|-----|----------------------------------------|
//! | 0    | 0   | inactive                               |
//! | 0    | 1   | read selected AY register              |
//! | 1    | 0   | write to selected AY register          |
//! | 1    | 1   | latch register address (port A)        |
//!
//! Software programs PCR to put CA2 / CB2 into "fixed high" output
//! mode (PCR & 0x0E == 0x0E for CA2; PCR & 0xE0 == 0xE0 for CB2),
//! and uses port A for the selected register address or data byte.
//!
//! # Keyboard
//!
//! The AY's I/O port drives the keyboard column mask. VIA port B bits 0–2
//! select the row; PB3 senses whether that row has a pressed key in a
//! column driven low by the AY. The VIA port-A data latch remains distinct
//! from the AY's I/O latch.
//!
//! # Cassette and printer connections
//!
//! PB6 drives the cassette motor relay and CB1 receives tape playback.
//! Tape recording is on PB7, including its timer-1 output function.
//! Printer data shares VIA port A; PB4 supplies strobe and CA1 receives ACK.
//!
//! # Display rendering
//!
//! **Per character cell**: the ULA's 6-bit horizontal counter steps once per
//! 1 µs CPU cycle. In counts 0 to 39 the ULA fetches that column's screen byte
//! ($BB80 TEXT, $A000 HIRES) and then its glyph row ($B400 / $9800 charset),
//! both in the low half of the 1 MHz clock. The 6502 has the high half, so a
//! byte it writes in count N is the byte column N shows. The columns to the
//! left keep what they had already fetched. `raster` is the ULA's vertical
//! counter: the 224 display lines are counts 0..224 and blanking and sync
//! follow, so the frame ends when the counter resets. Nothing on the board
//! lets the 6502 read either counter, or the sync they make.
//!
//! The order within a cycle, the counts and the resets come from the gates of
//! a decapped HCS 10017: Mike Brown, *The Oric 1/Atmos Unofficial ULA Guide*
//! v2.00 (2018, corrected 2020), pp. 12-14, 18-21, 26-30 and 51-61. The
//! counters go on addressing RAM through blanking, but the ULA then decodes no
//! attributes (p. 61), so those fetches change nothing.
//!
//! **Serial attributes**: bytes `$00-$1F` in the screen image update one of
//! the ULA's four 3-bit registers instead of rendering a glyph — ink, style
//! (charset, double height, flash), paper, and mode. Ink, style and paper
//! reset before each line; **the mode register does not**. Each acts from the
//! next column (an attribute cell shows its own new paper). Codes
//! 24-31 set it: bit 2 selects HIRES, bit 1 selects 50 Hz (clear = 60 Hz).
//! The BASIC ROM's `HIRES` and `TEXT` write `$1E` / `$1A` into the last
//! screen cell (`$BFDF`) for the ULA to scan, then overwrite it; the mode
//! persists in the ULA, not in RAM.
//!
//! **Frame length** follows the mode register's 50/60 Hz bit: the vertical
//! counter resets after 312 lines at 50 Hz and 264 at 60 Hz, 64 µs a line.
//! A program that leaves a 60 Hz attribute on screen therefore runs
//! 16 896-cycle frames instead of 19 968 — on a 50 Hz set that is the
//! "unstable display" the Atmos Handbook warns about.
//!
//! **No CPU contention.** The ULA interleaves DRAM access within each 1 µs
//! cycle — one half for the 6502, the other for the ULA's two video fetches,
//! made in TEXT and HIRES alike — so the 6502 never waits and runs exactly
//! 64 cycles a line in every mode (Mike Brown, *The Oric 1/Atmos Unofficial ULA Guide* v1.02,
//! "Memory Multiplex"). Same 8-colour 3-bit RGB palette as the Acorn / BBC
//! family.

use emu198x_gi_ay_3_8912::{Ay3_8912, AyWriteWatch};
use emu198x_mos_acia_6551::Acia6551;
use serde::{Deserialize, Serialize};
use serde_big_array::BigArray;

mod expansion_port;
mod recording;
mod serial;
mod tape;
use expansion_port::{BusTarget, ExpansionLines};
pub use recording::{TapeRecording, TapeRun};
// The chip types this crate's own methods return.
pub use emu198x_gi_ay_3_8912::AyWriteRecord;
pub use emu198x_mos_6502::M6502;
pub use emu198x_mos_acia_6551::Acia6551Registers;
pub use emu198x_mos_via_6522::Via6522;
use tape::TapeDeck;

/// Framebuffer width: 240 pixels, 40 columns of 6.
///
/// **Deliberately narrower than a set's window, because the ULA blanks the
/// rest.** MAME states the whole raster in one line
/// (`mame/tangerine/oric.cpp`):
///
/// ```text
/// screen.set_raw(12_MHz_XTAL / 2, 64*6, 0, 40*6, 312, 0, 28*8);
/// ```
///
/// A 6 MHz dot clock, a 384-dot line of which the visible window is dots
/// 0 to 240, and 312 lines of which the visible window is lines 0 to 224.
/// Everything outside that is blanking, not border: the Oric has no border
/// colour register, and MAME's visible area is the display and nothing else.
///
/// 240 dots is 40 µs of a 64 µs line, so a set's ~52 µs window holds the
/// picture and 12 µs of black. The #1054 audit reads that as 77%, and it is
/// the hardware — see
/// `knowledge/decisions/the-framebuffer-is-the-sets-window.md`, which allows a
/// core to hold less exactly where the chip blanks, provided it says so.
pub const FB_WIDTH: u32 = 240;

/// Framebuffer height: 224 lines, 28 rows of 8.
///
/// Blanked for the same reason, and from the same `set_raw` — 224 of the
/// frame's 312 lines carry picture. A PAL set shows 288, so the audit reads
/// 78%, and the missing 64 lines are the ULA's vertical blanking.
pub const FB_HEIGHT: u32 = 224;

const CPU_CLOCK_HZ: u32 = 1_000_000;
/// One line is one pass of the ULA's 6-bit horizontal counter, clocked at
/// 1 MHz. The 6502 is never held off the bus (see the module docs), so this
/// holds in TEXT and HIRES alike.
const CYCLES_PER_LINE: u32 = 64;
/// Lines per frame with the mode register's 50 Hz bit set. Brown's ULA guide
/// decodes the frame end as `V8 AND V5 AND V4 AND V3` — count 312 — and the
/// 19 966-cycle VIA T1 period Oric software calibrates against real hardware
/// is 312 × 64 less T1's two-cycle reload.
const LINES_50HZ: u32 = 312;
/// Lines per frame with the 50 Hz bit clear: the chip's second frame decode
/// resets the vertical counter at count 264 (Brown's guide v2.00, pp. 21 and
/// 54, from the decapped chip; v1.02 had given 260).
const LINES_60HZ: u32 = 264;
#[cfg(test)]
const TICKS_PER_FRAME: u64 = (LINES_50HZ * CYCLES_PER_LINE) as u64;
/// Display lines at the top of the vertical count. Brown's guide decodes
/// vertical blank as `V5 AND V6 AND V7` — count 224.
const DISPLAY_LINES: u32 = FB_HEIGHT;
/// Columns the ULA shows, one per horizontal count; the guide decodes
/// horizontal blank from count 40.
const DISPLAY_COLUMNS: u32 = FB_WIDTH / 6;
/// HIRES bitmap lines; the rest of a HIRES display is the text window.
const HIRES_LINES: usize = 200;

/// Mode register (r3) bit: 50 Hz frame when set, 60 Hz when clear.
const MODE_50HZ: u8 = 0x02;
/// Mode register (r3) bit: HIRES when set, TEXT when clear.
const MODE_HIRES: u8 = 0x04;
/// Mode register at power-on: TEXT, 50 Hz. No source states the reset
/// value; this is Oricutron's (`ula_powerup_default` decodes `$1A`), and the
/// ROM writes `$1A` itself during cold start.
const MODE_POWER_ON: u8 = MODE_50HZ;

const AY_SAMPLE_RATE: u32 = 48_000;
const AY_SAMPLES_PER_FRAME: usize = 1024;

const ORIC_PALETTE: [u32; 8] = [
    0xFF00_0000, // 0: Black
    0xFFFF_0000, // 1: Red
    0xFF00_FF00, // 2: Green
    0xFFFF_FF00, // 3: Yellow
    0xFF00_00FF, // 4: Blue
    0xFFFF_00FF, // 5: Magenta
    0xFF00_FFFF, // 6: Cyan
    0xFFFF_FFFF, // 7: White
];

/// The colour bits of an ARGB pixel: inverse video complements all three guns.
const RGB_MASK: u32 = 0x00FF_FFFF;

/// The ULA's ink, style and paper registers, which every raster line starts
/// afresh. Part-way along a line they hold what the cells so far have set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialAttributes {
    ink: u32,
    paper: u32,
    alternate_charset: bool,
    double_height: bool,
    flash: bool,
}

impl Default for SerialAttributes {
    fn default() -> Self {
        Self {
            ink: ORIC_PALETTE[7],
            paper: ORIC_PALETTE[0],
            alternate_charset: false,
            double_height: false,
            flash: false,
        }
    }
}

/// One IJK joystick's switch state (active-high here; inverted into the
/// active-low port-A mask when read).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct JoyState {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    fire: bool,
}

/// An Oric with `RAM` bytes of DRAM, which must be a power of two no larger
/// than 64 KB. `M` names the model, for a board sold as more than one.
///
/// Fully serialisable for save-states: the 6502, the VIA 6522, the AY-3-8910
/// PSG, RAM, and the framebuffer all carry live state. `ay_watch` is a
/// host-side debug capture, not machine state, so it is skipped and defaults
/// to `None` on restore. The runtime stores cassette recording and the line's
/// serial attributes separately so the machine payload remains compatible with
/// existing snapshots.
#[derive(Serialize, Deserialize)]
pub struct OricCore<M, const RAM: usize> {
    cpu: M6502,
    via: Via6522,
    psg: Ay3_8912,
    #[serde(with = "BigArray")]
    ram: [u8; RAM],
    rom: Vec<u8>,
    /// 8×8 keyboard matrix, active-low.
    keyboard: [u8; 8],
    /// IJK joystick interface state, `[left port, right port]`. The IJK is the
    /// de-facto Oric joystick: both sticks are read on VIA port A, selected by
    /// port A bits 6-7 and gated by PB4. See [`OricCore::update_ijk_joystick`].
    joystick: [JoyState; 2],
    framebuffer: Vec<u32>,
    /// Always `RAM`. Saved states have held it since before the board fixed it.
    ram_size: usize,
    model: M,
    cpu_cycles: u64,
    frame_count: u64,
    /// Cycle at which the current frame started, and the raster line within
    /// it. Line boundaries used to be local to `run_frame`, so nothing was
    /// painted while the debugger stepped instructions (#1202).
    frame_start: u64,
    raster: u32,
    /// The ULA's mode register (r3): bit 2 HIRES, bit 1 50 Hz. Set by serial
    /// attributes 24-31 as the ULA scans them, and — unlike ink, style and
    /// paper — never reset at the start of a line or frame.
    ula_mode: u8,
    /// The ULA's other registers, as the cells fetched so far on this line
    /// left them. The runtime stores them separately, like the recording.
    #[serde(skip)]
    attributes: SerialAttributes,
    /// The expansion port's ROMDIS and MAP inputs, as the peripheral drives
    /// them. See [`expansion_port`].
    expansion: ExpansionLines,
    /// When `Some`, every write to the AY data register (via the VIA's
    /// BDIR/BC1 handshake) is captured for the shared `watch_ay_*` tools.
    /// Host-side debug only, not part of the snapshot.
    #[serde(skip)]
    ay_watch: Option<AyWriteWatch>,
    tape: Option<TapeDeck>,
    #[serde(skip)]
    tape_recording: TapeRecording,
    /// An optional 6551 ACIA serial card at `$031C-$031F`. See [`serial`].
    acia: Option<Acia6551>,
    /// Crystal ticks owed to the ACIA, carried between CPU cycles: its
    /// 1.8432 MHz crystal does not divide the 1 MHz CPU clock.
    acia_xtal_remainder: u64,
}

impl<M, const RAM: usize> OricCore<M, RAM> {
    /// The address lines the DRAM has: A0-A15 for 64 KB, A0-A13 for 16 KB.
    const RAM_MASK: usize = {
        assert!(RAM.is_power_of_two() && RAM <= 0x1_0000);
        RAM - 1
    };

    /// Create a new Oric with the given 16 KB BASIC + OS ROM and model.
    #[must_use]
    pub fn new(rom: Vec<u8>, model: M) -> Self {
        let mut cpu = M6502::new();
        cpu.reset();
        Self {
            cpu,
            via: Via6522::new(),
            psg: Ay3_8912::new(CPU_CLOCK_HZ, AY_SAMPLE_RATE, AY_SAMPLES_PER_FRAME),
            ram: [0; RAM],
            rom,
            keyboard: [0xFF; 8],
            joystick: [JoyState::default(); 2],
            framebuffer: vec![ORIC_PALETTE[0]; (FB_WIDTH * FB_HEIGHT) as usize],
            ram_size: RAM,
            model,
            cpu_cycles: 0,
            frame_count: 0,
            frame_start: 0,
            raster: 0,
            ula_mode: MODE_POWER_ON,
            attributes: SerialAttributes::default(),
            expansion: ExpansionLines::default(),
            ay_watch: None,
            tape: None,
            tape_recording: TapeRecording::default(),
            acia: None,
            acia_xtal_remainder: 0,
        }
    }

    /// Start (or restart) capturing AY register writes for `watch_ay_*`.
    /// Returns the log capacity (max records before writes are dropped).
    pub fn start_ay_write_watch(&mut self) -> u32 {
        let watch = AyWriteWatch::new();
        let cap = watch.cap() as u32;
        self.ay_watch = Some(watch);
        cap
    }

    /// Stop capturing AY writes and drop the log.
    pub fn stop_ay_write_watch(&mut self) {
        self.ay_watch = None;
    }

    /// Captured AY writes since the last `start_ay_write_watch`, or
    /// `None` when the watch is disarmed.
    #[must_use]
    pub fn ay_write_watch_records(&self) -> Option<&[AyWriteRecord]> {
        self.ay_watch.as_ref().map(AyWriteWatch::records)
    }

    /// Drop captured AY writes while leaving the watch armed.
    pub fn clear_ay_write_watch_records(&mut self) {
        if let Some(w) = &mut self.ay_watch {
            w.clear();
        }
    }

    /// Run to the end of the current frame and return the CPU cycles that
    /// took: 19 968 for a whole 50 Hz frame, 16 896 for a 60 Hz one.
    pub fn run_frame(&mut self) -> u64 {
        let start = self.cpu_cycles;
        let frame = self.frame_count;
        while self.frame_count == frame {
            self.run_ahead();
        }
        self.cpu_cycles - start
    }

    /// The ULA's mode register: bit 2 HIRES, bit 1 50 Hz.
    #[must_use]
    pub fn ula_mode(&self) -> u8 {
        self.ula_mode
    }

    /// Lines in the frame the mode register currently selects.
    #[must_use]
    pub fn frame_lines(&self) -> u32 {
        if self.ula_mode & MODE_50HZ != 0 {
            LINES_50HZ
        } else {
            LINES_60HZ
        }
    }

    /// Cycles the current raster line has run: the ULA's horizontal counter.
    fn horizontal_count(&self) -> u32 {
        (self.cpu_cycles - self.frame_start) as u32 - self.raster * CYCLES_PER_LINE
    }

    /// The ULA's half of the cycle, after the CPU's access: fetch and paint the
    /// cell the horizontal counter has reached, then count.
    ///
    /// The frame ends when the vertical counter reaches the length the mode
    /// register selects *now*: the ULA decodes the frame end combinationally
    /// from the counter and the mode (Brown's guide, "VFRAME"), so a 60 Hz
    /// attribute scanned during the display shortens that same frame.
    #[inline]
    fn finish_ula_cycle(&mut self) {
        let column = self.horizontal_count();
        if column < DISPLAY_COLUMNS && self.raster < DISPLAY_LINES {
            self.fetch_cell(self.raster as usize, column as usize);
        }
        self.cpu_cycles += 1;
        if column + 1 < CYCLES_PER_LINE {
            return;
        }
        self.raster += 1;
        if self.raster >= self.frame_lines() {
            self.frame_start += u64::from(self.raster * CYCLES_PER_LINE);
            self.raster = 0;
            self.frame_count += 1;
        }
    }

    /// The ULA's ink, style and paper registers part-way along a line.
    #[must_use]
    pub fn serial_attributes(&self) -> SerialAttributes {
        self.attributes
    }

    /// Install the ULA registers from the runtime snapshot envelope.
    pub fn restore_serial_attributes(&mut self, attributes: SerialAttributes) {
        self.attributes = attributes;
    }

    /// Fetch the cells the beam has already passed on this line, for a
    /// snapshot from a version that painted each line only when it ended.
    pub fn rescan_line(&mut self) {
        if self.raster < DISPLAY_LINES {
            for column in 0..self.horizontal_count().min(DISPLAY_COLUMNS) {
                self.fetch_cell(self.raster as usize, column as usize);
            }
        }
    }

    /// Run the CPU ahead of the 6522 and the AY to the end of the frame, or
    /// until the 6522 could change a pin, painting each cell as it goes. An
    /// access to the 6522 brings both chips up to the CPU first, and ends the
    /// stretch.
    fn run_ahead(&mut self) {
        self.begin_cycle();
        // With the motor off the deck and the recording hold still. Only the
        // serial card moves on its own clock.
        let quiet = if self.acia.is_some() || self.motor_on() {
            0
        } else {
            self.via.quiet_ticks()
        };
        if quiet < 2 {
            self.cpu.tick();
            self.access_bus();
            self.finish_cycle();
            return;
        }
        let frame = self.frame_count;
        for ran in 0..quiet {
            self.cpu.tick();
            if self.expansion.decode(self.cpu.addr) == BusTarget::Via {
                self.via.run(ran);
                self.psg.run(ran);
                self.access_bus();
                self.finish_cycle();
                return;
            }
            self.access_bus();
            self.finish_ula_cycle();
            if self.frame_count != frame {
                self.via.run(ran + 1);
                self.psg.run(ran + 1);
                return;
            }
        }
        self.via.run(quiet);
        self.psg.run(quiet);
    }

    fn tick_cpu_cycle(&mut self) {
        self.begin_cycle();
        self.cpu.tick();
        self.access_bus();
        self.finish_cycle();
    }

    /// Whether the cassette motor relay is energised: PB6 must be an output
    /// with its latch high. An input pin's pull-up is not a motor command
    /// (Oricutron `via_main_w_iorb`).
    fn motor_on(&self) -> bool {
        self.via.orb() & self.via.peek(0x02) & 0x40 != 0
    }

    /// Move the tape, before the CPU's half of the cycle.
    fn begin_cycle(&mut self) {
        let motor_on = self.motor_on();
        let previous_controls = self.ay_control_levels();
        if let Some(tape) = &mut self.tape {
            self.via.set_cb1_level(tape.tick(motor_on));
            self.process_ay_control_change(previous_controls);
        }
    }

    /// Serve the CPU's access for the current cycle.
    fn access_bus(&mut self) {
        if self.cpu.rw {
            self.cpu.data_in = self.mem_read(self.cpu.addr);
        } else {
            self.mem_write(self.cpu.addr, self.cpu.data);
        }
    }

    /// Step every other chip past the CPU's access.
    fn finish_cycle(&mut self) {
        let previous_controls = self.ay_control_levels();
        self.via.tick();
        let motor = self.motor_on();
        let pb7 = (motor && self.via.peek(0x02) & 0x80 != 0)
            .then(|| self.via.port_b_drive_state() & 0x80 != 0);
        self.tape_recording.sample(motor, pb7);
        self.process_ay_control_change(previous_controls);
        self.psg.tick();
        self.advance_acia();
        // The card's IRQ and the VIA's share the 6502's open-drain IRQ line.
        self.cpu.irq = self.via.irq || self.acia_irq();
        self.finish_ula_cycle();
    }

    fn mem_read(&mut self, addr: u16) -> u8 {
        if let Some(acia) = self.acia_at(addr) {
            return acia.read((addr & 0x03) as u8);
        }
        match self.expansion.decode(addr) {
            BusTarget::Via => {
                // The IJK joystick drives the VIA port-A input lines; refresh
                // them before the register read resolves.
                self.update_ijk_joystick();
                let previous_controls = self.ay_control_levels();
                let value = self.via.read((addr & 0x0F) as u8);
                self.process_ay_control_change(previous_controls);
                value
            }
            target => self.peek_target(target, addr),
        }
    }

    /// The byte a non-VIA access reads, with no side effects.
    fn peek_target(&self, target: BusTarget, addr: u16) -> u8 {
        match target {
            BusTarget::Rom => self
                .rom
                .get((addr - 0xC000) as usize)
                .copied()
                .unwrap_or(0xFF),
            BusTarget::Ram => self.ram_byte(usize::from(addr)),
            BusTarget::Via | BusTarget::Expansion => 0xFF,
        }
    }

    /// DRAM at `addr`, which repeats where the board has less than 64 KB.
    #[inline]
    fn ram_byte(&self, addr: usize) -> u8 {
        self.ram[addr & Self::RAM_MASK]
    }

    fn mem_write(&mut self, addr: u16, value: u8) {
        if let Some(acia) = self.acia_at(addr) {
            acia.write((addr & 0x03) as u8, value);
            return;
        }
        match self.expansion.decode(addr) {
            BusTarget::Via => {
                let reg = (addr & 0x0F) as u8;
                let previous_controls = self.ay_control_levels();
                self.via.write(reg, value);
                // PCR (reg $0C) or port A (reg $01/$0F) writes can
                // drive the AY bus. Other registers can change a control
                // output too (e.g. ORB asserts a CB2 handshake).
                if reg == 0x0C
                    || reg == 0x01
                    || reg == 0x0F
                    || self.ay_control_levels() != previous_controls
                {
                    self.process_ay_bus();
                }
                // Re-sense the keyboard onto PB3: a port B write ($00)
                // changes the column, and an AY-bus write changes the
                // port-A row mask — either alters which key is sensed.
                self.scan_keyboard();
            }
            BusTarget::Ram => self.write_ram(addr, value),
            // The ULA asserts the DRAM's CAS, which is what performs a write,
            // "only if this is actually a RAM write" (Brown's ULA guide), and
            // the top 16 KB is a RAM address only with MAP asserted. A write
            // under the ROM is therefore lost, as RULES.md rule 13 has it.
            BusTarget::Rom | BusTarget::Expansion => {}
        }
    }

    fn write_ram(&mut self, addr: u16, value: u8) {
        self.ram[usize::from(addr) & Self::RAM_MASK] = value;
    }

    /// Resolve the driven control outputs; retain the board's existing low
    /// convention for undriven inputs. Floating voltages are not modelled here.
    fn ay_control_levels(&self) -> (bool, bool) {
        (
            self.via.ca2_drive && self.via.ca2_out,
            self.via.cb2_drive && self.via.cb2_out,
        )
    }

    fn process_ay_control_change(&mut self, previous: (bool, bool)) {
        if self.ay_control_levels() != previous {
            self.process_ay_bus();
            self.scan_keyboard();
        }
    }

    /// Follow the CA2/BC1 and CB2/BDIR output levels, including handshakes,
    /// pulse completion and shift-register output. PCR selects the VIA mode;
    /// it does not itself carry the level reaching the AY.
    fn process_ay_bus(&mut self) {
        let (ca2, cb2) = self.ay_control_levels();
        let port_a = self.via.ora();
        match (ca2, cb2) {
            (true, true) => {
                self.psg.select_register(port_a);
            }
            (true, false) => {
                let ay_data = self.psg.read_data();
                self.via.pa_in = ay_data;
            }
            (false, true) => {
                if let Some(w) = &mut self.ay_watch {
                    w.record(self.cpu.regs.pc, self.psg.selected_register(), port_a);
                }
                self.psg.write_data(port_a);
            }
            (false, false) => {}
        }
    }

    /// Sense the keyboard onto VIA PB3.
    ///
    /// The column is selected by VIA port B bits 0-2; the AY-3-8910 port
    /// A drives the row mask (the scanning routine pulls one row low).
    /// PB3 reads high when a pressed key (active-low in `keyboard[col]`)
    /// sits at the selected column and a driven-low row — i.e. when
    /// `keyboard[col] | row_mask` has any zero bit. (MAME oric `write_pb3`.)
    fn scan_keyboard(&mut self) {
        let col = (self.via.orb() & 0x07) as usize;
        // AY port A drives the row mask. MAME receives this through the PSG's
        // port-A output callback; reading the VIA latch directly bypasses the
        // AY and lets uncommitted data affect the keyboard matrix.
        let row_mask = self.psg.port_a_output();
        if (self.keyboard[col] | row_mask) != 0xFF {
            self.via.pb_in |= 0x08;
        } else {
            self.via.pb_in &= !0x08;
        }
    }

    /// Drive the IJK joystick interface onto the VIA port-A input lines.
    ///
    /// The IJK — the de-facto Oric Atmos joystick interface — hangs off the
    /// printer port and presents the sticks on VIA port A. Modelled from
    /// Oricutron (`joystick.c`):
    ///
    /// * **Enable.** The interface only drives port A while PB4 is configured
    ///   as an output and held **low** (so `port_b_drive_state` bit 4 is 0).
    ///   Otherwise port A is left to the AY bus / keyboard.
    /// * **Select.** Port A bits 6-7 (CPU outputs) pick the stick: bit 6 reads
    ///   the left port, bit 7 the right; both high selects neither.
    /// * **Layout.** Directions and fire come back active low on bits 0-4
    ///   (bit 0 right, 1 left, 2 fire, 3 down, 4 up); bit 5 is always low — the
    ///   IJK-present marker the detection routines look for.
    fn update_ijk_joystick(&mut self) {
        // PB4 must be a driven-low output for the interface to be active.
        if self.via.port_b_drive_state() & 0x10 != 0 {
            return;
        }
        let select = self.via.ora();
        if select & 0xC0 == 0xC0 {
            return; // neither stick selected
        }
        let mut mask = !0x20u8; // bit 5: IJK-present marker (always low)
        if select & 0x40 != 0 {
            mask &= Self::joystick_mask(self.joystick[0]); // left port
        }
        if select & 0x80 != 0 {
            mask &= Self::joystick_mask(self.joystick[1]); // right port
        }
        self.via.pa_in = mask;
    }

    /// The active-low port-A mask one IJK stick would present (`port` 1 = left,
    /// 2 = right): bit 0 right, 1 left, 2 fire, 3 down, 4 up, a pressed control
    /// clearing its bit. For inspection and host-side input wiring.
    #[must_use]
    pub fn joystick_port_mask(&self, port: u8) -> u8 {
        Self::joystick_mask(self.joystick[usize::from(port.clamp(1, 2) - 1)])
    }

    /// The active-low port-A contribution for one stick: a pressed control
    /// clears its bit (bit 0 right, 1 left, 2 fire, 3 down, 4 up).
    fn joystick_mask(state: JoyState) -> u8 {
        let mut m = 0xFFu8;
        for (pressed, bit) in [
            (state.right, 0x01),
            (state.left, 0x02),
            (state.fire, 0x04),
            (state.down, 0x08),
            (state.up, 0x10),
        ] {
            if pressed {
                m &= !bit;
            }
        }
        m
    }

    /// Set the IJK joystick state for `port` (1 = left, 2 = right). Read back on
    /// VIA port A once the program enables the interface (PB4 low) and selects
    /// the stick (port A bit 6 / 7). Out-of-range ports clamp to the pair.
    #[allow(clippy::fn_params_excessive_bools)]
    pub fn set_joystick(
        &mut self,
        port: u8,
        up: bool,
        down: bool,
        left: bool,
        right: bool,
        fire: bool,
    ) {
        let idx = usize::from(port.clamp(1, 2) - 1);
        self.joystick[idx] = JoyState {
            up,
            down,
            left,
            right,
            fire,
        };
    }

    /// Fetch and paint column `col` of display line `fb_y` (0..224) from RAM as
    /// it stands now.
    ///
    /// The address of each cell follows the mode register as it stands at
    /// that cell, so a mode attribute part-way along a line switches the rest
    /// of the line (Oricutron `ula_doraster` recomputes its pointer the same
    /// way). HIRES reads the bitmap at `$A000` for lines 0..200; the last 24
    /// lines are always text, which in HIRES puts the 3-row text window at
    /// `$BF68` at the bottom of the screen (Brown's guide: "a signal which
    /// identifies line 200 (the beginning of the text area)").
    #[inline]
    fn fetch_cell(&mut self, fb_y: usize, col: usize) {
        if col == 0 {
            self.attributes = SerialAttributes::default();
        }
        let hires_mode = self.ula_mode & MODE_HIRES != 0;
        let bitmap = hires_mode && fb_y < HIRES_LINES;
        let addr = if bitmap {
            0xA000 + fb_y * 40 + col
        } else {
            0xBB80 + (fb_y / 8) * 40 + col
        };
        let byte = self.ram_byte(addr);
        // Bit 7 complements the RGB output for this one cell, attribute cells
        // included; it does not swap ink with paper, and the registers keep
        // their own colours (Brown's guide v2.00, pp. 26 and 65).
        let invert = if byte & 0x80 != 0 { RGB_MASK } else { 0 };
        let effective = byte & 0x7F;
        if effective < 32 {
            self.apply_serial_attribute(effective);
            self.fill_scanline_cell(fb_y, col, self.attributes.paper ^ invert);
            return;
        }
        let attrs = self.attributes;
        let pattern = if bitmap {
            effective
        } else {
            // The character generator moves with the mode: $B400 in
            // TEXT, $9800 in HIRES (the bitmap overlays $B400).
            let standard_base = if hires_mode { 0x9800 } else { 0xB400 };
            let charset_base = standard_base + usize::from(attrs.alternate_charset) * 0x400;
            let font_row = if attrs.double_height {
                (fb_y / 2) % 8
            } else {
                fb_y % 8
            };
            self.ram_byte(charset_base + effective as usize * 8 + font_row)
        } & self.flash_mask(attrs.flash);
        let (fg, bg) = (attrs.ink ^ invert, attrs.paper ^ invert);
        let start = fb_y * FB_WIDTH as usize + col * 6;
        for (bit, pixel) in self.framebuffer[start..start + 6].iter_mut().enumerate() {
            *pixel = if pattern & (0x20 >> bit) != 0 { fg } else { bg };
        }
    }

    /// Paint one character cell's six pixels on a single scanline with the
    /// paper colour (used by a serial-attribute control byte).
    fn fill_scanline_cell(&mut self, fb_y: usize, col: usize, paper: u32) {
        for bit in 0..6 {
            let fb_x = col * 6 + bit;
            if fb_x < FB_WIDTH as usize {
                self.framebuffer[fb_y * FB_WIDTH as usize + fb_x] = paper;
            }
        }
    }

    fn flash_mask(&self, flashing: bool) -> u8 {
        if flashing && self.frame_count & 0x10 == 0 {
            0
        } else {
            0x3F
        }
    }

    fn apply_serial_attribute(&mut self, attr: u8) {
        let attrs = &mut self.attributes;
        match attr {
            0..=7 => attrs.ink = ORIC_PALETTE[attr as usize],
            8..=15 => {
                attrs.alternate_charset = attr & 0x01 != 0;
                attrs.double_height = attr & 0x02 != 0;
                attrs.flash = attr & 0x04 != 0;
            }
            16..=23 => attrs.paper = ORIC_PALETTE[(attr - 16) as usize],
            // 24-31: the mode register. It outlives the line.
            _ => self.ula_mode = attr & 0x07,
        }
    }

    /// Framebuffer (240×224 ARGB32).
    #[must_use]
    pub fn framebuffer(&self) -> &[u32] {
        &self.framebuffer
    }

    /// Take audio buffer drained from the AY.
    pub fn take_audio_buffer(&mut self) -> Vec<f32> {
        let mut out = vec![0.0_f32; AY_SAMPLES_PER_FRAME];
        self.psg.end_frame(&mut out);
        out
    }

    /// Press a key at the given (column, row) — Oric matrix is
    /// 8 columns × 8 rows.
    pub fn press_key(&mut self, col: usize, row: u8) {
        if col < 8 && row < 8 {
            self.keyboard[col] &= !(1 << row);
        }
    }

    /// Release a key at the given (column, row).
    pub fn release_key(&mut self, col: usize, row: u8) {
        if col < 8 && row < 8 {
            self.keyboard[col] |= 1 << row;
        }
    }

    /// CPU reference.
    #[must_use]
    pub fn cpu(&self) -> &M6502 {
        &self.cpu
    }

    /// CPU mutable reference.
    pub fn cpu_mut(&mut self) -> &mut M6502 {
        &mut self.cpu
    }

    /// VIA reference.
    #[must_use]
    pub fn via(&self) -> &Via6522 {
        &self.via
    }

    /// Model.
    #[must_use]
    pub fn model(&self) -> M
    where
        M: Copy,
    {
        self.model
    }

    /// CPU cycles since power-on.
    #[must_use]
    pub fn cpu_cycles(&self) -> u64 {
        self.cpu_cycles
    }

    /// Frame count since power-on.
    #[must_use]
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }
}

impl<M, const RAM: usize> OricCore<M, RAM> {
    /// Insert a validated Oric TAP byte stream into the cassette deck.
    pub fn insert_tape(&mut self, bytes: Vec<u8>) {
        self.tape = Some(TapeDeck::new(bytes));
    }

    /// The live cassette output, independent of the mounted playback image.
    #[must_use]
    pub fn tape_recording(&self) -> &TapeRecording {
        &self.tape_recording
    }

    /// Install the cassette output from the runtime snapshot envelope.
    pub fn restore_tape_recording(&mut self, recording: TapeRecording) {
        self.tape_recording = recording;
    }

    /// Whether a cassette image is present.
    #[must_use]
    pub fn tape_loaded(&self) -> bool {
        self.tape.is_some()
    }

    /// Current byte position in the cassette image.
    #[must_use]
    pub fn tape_position(&self) -> Option<usize> {
        self.tape.as_ref().map(TapeDeck::position)
    }

    /// Read one byte with no side effects, through the same decode the 6502
    /// sees: RAM or ROM as the expansion lines select, `$FF` for the VIA and
    /// for an access nothing on the board answers.
    #[must_use]
    pub fn peek(&self, addr: u16) -> u8 {
        if let Some(acia) = self.acia.as_ref().filter(|_| serial::is_acia_address(addr)) {
            return acia.peek((addr & 0x03) as u8);
        }
        self.peek_target(self.expansion.decode(addr), addr)
    }

    /// Write one byte through the bus (RAM accepts it; ROM ignores it).
    pub fn poke(&mut self, addr: u16, value: u8) {
        self.mem_write(addr, value);
    }

    /// Run exactly one whole 6502 instruction, returning the clocks it
    /// consumed. A safety cap prevents an unbounded spin.
    pub fn step_instruction(&mut self) -> u64 {
        let mut ticks = 0u64;
        while self.cpu.instruction_complete() && ticks < 4096 {
            self.tick_cpu_cycle();
            ticks += 1;
        }
        while !self.cpu.instruction_complete() && ticks < 4096 {
            self.tick_cpu_cycle();
            ticks += 1;
        }
        ticks
    }
}

/// The 48K Oric-1 and Atmos board, for the tests of the shared wiring.
#[cfg(test)]
mod test_board {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub(crate) enum OricModel {
        Oric1,
        Atmos,
    }

    pub(crate) type OricAtmos = super::OricCore<OricModel, 0x1_0000>;
}

#[cfg(test)]
mod tests {
    use super::test_board::{OricAtmos, OricModel};
    use super::*;

    struct Random(u32);

    impl Random {
        fn below(&mut self, limit: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            (self.0 >> 8) as usize % limit
        }

        fn byte(&mut self) -> u8 {
            self.below(256) as u8
        }

        fn pick(&mut self, from: &[u8]) -> u8 {
            from[self.below(from.len())]
        }
    }

    /// LDA #value; STA addr
    fn store(code: &mut Vec<u8>, value: u8, addr: u16) {
        code.extend([0xA9, value, 0x8D, addr as u8, (addr >> 8) as u8]);
    }

    /// Straight-line code that draws, works the 6522 and AY, and waits.
    fn random_code(random: &mut Random, length: usize, motor: u8) -> Vec<u8> {
        let mut code = Vec::new();
        while code.len() < length {
            match random.below(14) {
                0 | 1 => {
                    let addr = 0xA000 + random.below(0x1FE0) as u16;
                    store(&mut code, random.byte(), addr);
                }
                2 => {
                    let [low, high] = (0xA000 + random.below(0x1EE0) as u16).to_le_bytes();
                    // LDX #n; loop: TXA; STA addr,X; DEX; BNE loop
                    code.extend([0xA2, random.byte(), 0x8A, 0x9D, low, high]);
                    code.extend([0xCA, 0xD0, 0xF9]);
                }
                3..=5 => {
                    // Choose an AY register, then write or read it.
                    let register = random.pick(&[0, 1, 2, 4, 6, 7, 8, 9, 10, 11, 13, 14]);
                    store(&mut code, register, 0x030F);
                    store(&mut code, 0xFF, 0x030C);
                    store(&mut code, 0xDD, 0x030C);
                    let value = if register == 7 {
                        random.byte() | 0x40
                    } else {
                        random.byte()
                    };
                    store(&mut code, value, 0x030F);
                    store(&mut code, random.pick(&[0xFD, 0xFD, 0xDF]), 0x030C);
                    store(&mut code, 0xDD, 0x030C);
                }
                6 => store(&mut code, random.byte() & (0xBF | motor), 0x0300),
                7 => code.extend([
                    0xAD,
                    random.pick(&[0, 1, 15]),
                    0x03,
                    0x85,
                    0x80 | random.byte(),
                ]),
                8 => {
                    // Restart Timer 1 or Timer 2.
                    let register = random.pick(&[5, 9]);
                    store(&mut code, random.byte(), 0x02FF + u16::from(register));
                    store(
                        &mut code,
                        random.byte() & 0x0F,
                        0x0300 + u16::from(register),
                    );
                }
                9 => store(
                    &mut code,
                    random.pick(&[0x00, 0x40, 0xC0, 0xC0, 0x18]),
                    0x030B,
                ),
                10 => store(&mut code, random.pick(&[0xBB, 0xAA, 0xDD, 0xCC]), 0x030C),
                11 => {
                    let register = random.pick(&[4, 5, 8, 9, 13]);
                    code.extend([0xAD, register, 0x03, 0x85, 0x80 | random.byte()]);
                }
                _ => code.extend([0xA2, random.byte(), 0xCA, 0xD0, 0xFD]),
            }
        }
        code
    }

    #[test]
    fn running_ahead_matches_single_cycles() {
        let (mut interrupts, mut colours, mut sounds, mut recorded) = (0, 0, 0, 0);
        for seed in 1..=40 {
            let mut random = Random(0x9E37_79B1_u32.wrapping_mul(seed));
            let motor = if seed % 4 == 0 { 0x40 } else { 0 };
            // SEI; CLD; LDX #$FF; TXS
            let mut code = vec![0x78, 0xD8, 0xA2, 0xFF, 0x9A];
            store(&mut code, 0xF7, 0x0302);
            store(&mut code, 0xFF, 0x0303);
            store(&mut code, 0xF0, 0x030E);
            code.push(0x58);
            let [low, high] = (0xC000 + code.len() as u16).to_le_bytes();
            code.extend(random_code(&mut random, 0x2800, motor));
            code.extend([0x4C, low, high]);
            // PHA; LDA $0304; LDA $0308; LDA $0300; INC $70; BNE +2; INC $71; PLA; RTI
            code.resize(0x3000, 0xEA);
            code.extend([0x48, 0xAD, 0x04, 0x03, 0xAD, 0x08, 0x03, 0xAD, 0x00, 0x03]);
            code.extend([0xE6, 0x70, 0xD0, 0x02, 0xE6, 0x71, 0x68, 0x40]);
            code.resize(0x4000, 0xEA);
            code[0x3FFA..].copy_from_slice(&[0x00, 0xF0, 0x00, 0xC0, 0x00, 0xF0]);
            let make = || {
                let mut oric = OricAtmos::new(code.clone(), OricModel::Atmos);
                if seed % 2 == 0 {
                    oric.insert_tape((0..=255).cycle().take(2_000).collect());
                }
                if seed % 10 == 1 {
                    oric.set_serial_card(true);
                }
                oric
            };
            let (mut ran, mut stepped) = (make(), make());
            for frame in 0..24 {
                if random.below(3) == 0 {
                    let (column, row) = (random.below(8), random.below(8) as u8);
                    for oric in [&mut ran, &mut stepped] {
                        oric.press_key(column, row);
                    }
                }
                let start = stepped.cpu_cycles;
                let count = stepped.frame_count;
                while stepped.frame_count == count {
                    stepped.tick_cpu_cycle();
                }
                let taken = stepped.cpu_cycles - start;
                assert_eq!(ran.run_frame(), taken, "seed {seed}, frame {frame}");
                let sound = stepped.take_audio_buffer();
                sounds += sound.windows(2).filter(|pair| pair[0] != pair[1]).count();
                assert!(
                    ran.take_audio_buffer() == sound,
                    "seed {seed}, frame {frame}: sound"
                );
                assert!(
                    ran.framebuffer == stepped.framebuffer,
                    "seed {seed}, frame {frame}: picture"
                );
                assert!(
                    ran.tape_recording == stepped.tape_recording,
                    "seed {seed}, frame {frame}: recording"
                );
                assert!(
                    postcard::to_allocvec(&ran).expect("encode")
                        == postcard::to_allocvec(&stepped).expect("encode"),
                    "seed {seed}, frame {frame}: saved state"
                );
            }
            interrupts += u32::from(stepped.ram[0x70]) + 256 * u32::from(stepped.ram[0x71]);
            recorded += stepped.tape_recording.completed().len();
            let dots = stepped.framebuffer.windows(2);
            colours += dots.filter(|pair| pair[0] != pair[1]).count();
        }
        assert!(
            interrupts > 500 && colours > 100_000 && sounds > 10_000 && recorded > 20,
            "too little: {interrupts} interrupts, {colours} edges, {sounds} sound changes, \
             {recorded} recordings"
        );
    }

    impl OricAtmos {
        /// Paint display line `fb_y` from RAM as it stands.
        fn scan_line(&mut self, fb_y: usize) {
            for column in 0..40 {
                self.fetch_cell(fb_y, column);
            }
        }
    }

    fn trap_rom() -> Vec<u8> {
        // 16 KB ROM mapped to $C000-$FFFF. JMP self at $C000 for the
        // reset vector to land safely.
        let mut rom = vec![0xEA_u8; 0x4000];
        rom[0x0000] = 0x4C;
        rom[0x0001] = 0x00;
        rom[0x0002] = 0xC0;
        // Reset / IRQ / NMI vectors all point at $C000.
        rom[0x3FFC] = 0x00;
        rom[0x3FFD] = 0xC0;
        rom[0x3FFE] = 0x00;
        rom[0x3FFF] = 0xC0;
        rom[0x3FFA] = 0x00;
        rom[0x3FFB] = 0xC0;
        rom
    }

    #[test]
    fn frame_runs_expected_cycles() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        let t = sys.run_frame();
        assert_eq!(t, TICKS_PER_FRAME);
        assert_eq!(sys.frame_count(), 1);
    }

    #[test]
    fn many_frames_complete_without_panic() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        for _ in 0..30 {
            sys.run_frame();
        }
        assert_eq!(sys.frame_count(), 30);
    }

    /// Save-state must capture LIVE machine state (6502 + VIA 6522 + AY-3-8910
    /// PSG + 64 KB RAM + framebuffer), not cold-boot from the ROM. Serialise,
    /// advance (so the state differs), then deserialise the first snapshot and
    /// confirm re-serialising it is byte-identical — every stateful field
    /// across all three chips and RAM round-trips.
    #[test]
    fn snapshot_round_trips_live_state() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.run_frame();
        sys.poke(0x0400, 0xA5); // a work-RAM byte to carry across the snapshot
        assert_eq!(sys.peek(0x0400), 0xA5, "RAM accepts the poked byte");
        sys.run_frame();
        let s1 = postcard::to_allocvec(&sys).expect("encode snapshot");

        sys.run_frame(); // advance past the snapshot point
        let s2 = postcard::to_allocvec(&sys).expect("encode again");
        assert_ne!(s1, s2, "running a frame should change the serialised state");

        let restored: OricAtmos = postcard::from_bytes(&s1).expect("decode snapshot");
        let s3 = postcard::to_allocvec(&restored).expect("re-encode restored");
        assert_eq!(
            s1, s3,
            "restore should reproduce the snapshot state exactly"
        );
    }

    #[test]
    fn rom_visible_at_c000() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        assert_eq!(sys.mem_read(0xC000), 0x4C);
        assert_eq!(sys.mem_read(0xFFFC), 0x00);
        assert_eq!(sys.mem_read(0xFFFD), 0xC0);
    }

    /// Stepping instructions and running frames have to drive the same
    /// hardware. The raster loop lived in `run_frame`, so a stepped Oric
    /// painted nothing and handed back a stale framebuffer (#1202).
    #[test]
    fn stepping_a_frames_worth_of_instructions_is_a_frame() {
        let mut stepped = OricAtmos::new(trap_rom(), OricModel::Atmos);
        let mut run = OricAtmos::new(trap_rom(), OricModel::Atmos);

        while stepped.cpu_cycles < TICKS_PER_FRAME {
            stepped.step_instruction();
        }
        run.run_frame();

        assert_eq!(stepped.frame_count(), run.frame_count());
        assert_eq!(
            stepped.framebuffer(),
            run.framebuffer(),
            "a stepped frame has to paint what a run frame paints"
        );
    }

    #[test]
    fn a_line_reads_its_own_character_row() {
        // The renderer must read each line's row from RAM
        // independently — the basis for raster effects. TEXT mode is the
        // power-on mode. A "paper = colour 1" serial-attribute
        // byte ($11) as cell 0 of character row 5 paints that cell.
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.ram[0xBB80 + 5 * 40] = 0x11;

        // A scanline inside row 5 (fb_y 40..48) picks up that byte…
        sys.scan_line(40);
        assert_eq!(sys.framebuffer[40 * FB_WIDTH as usize], ORIC_PALETTE[1]);

        // …a scanline in a different row does not.
        sys.scan_line(32);
        assert_ne!(sys.framebuffer[32 * FB_WIDTH as usize], ORIC_PALETTE[1]);
    }

    /// The CPU has the first half of each cycle and the ULA the second, so a
    /// byte stored in horizontal count N is the one column N shows, and a
    /// column the beam has passed waits for the next line (Brown's guide
    /// v2.00, pp. 14, 18 and 51). The delay walks the store across the line.
    #[test]
    fn a_store_shows_on_its_own_line_only_ahead_of_the_beam() {
        const COLUMN: usize = 20;
        let mut counts = [false; 64];
        for delay in 0..64 {
            let mut rom = trap_rom();
            let mut code = vec![0xEA; delay / 2];
            if delay % 2 == 1 {
                code.extend([0xA5, 0x00]); // LDA $00: one cycle more than NOP
            }
            store(&mut code, 0x11, 0xBB80 + COLUMN as u16); // red paper
            let [low, high] = (0xC000 + code.len() as u16).to_le_bytes();
            code.extend([0x4C, low, high]);
            rom[..code.len()].copy_from_slice(&code);

            let mut sys = OricAtmos::new(rom, OricModel::Atmos);
            while sys.ram[0xBB80 + COLUMN] == 0 {
                sys.tick_cpu_cycle();
            }
            let stored = sys.cpu_cycles as usize - 1;
            let (line, count) = (stored / 64, stored % 64);
            counts[count] = true;
            sys.run_frame();

            let paper = |line: usize, column: usize| {
                sys.framebuffer[line * FB_WIDTH as usize + column * 6] == ORIC_PALETTE[1]
            };
            assert_eq!(paper(line, COLUMN), count <= COLUMN, "count {count}");
            assert!(!paper(line, COLUMN - 1), "nothing to its left");
            assert!(paper(line + 1, COLUMN), "the next line has it");
            assert!(paper(line + 1, COLUMN + 1), "and carries it on");
        }
        assert!(counts.iter().filter(|seen| **seen).count() > 60);
    }

    #[test]
    fn alternate_charset_attribute_selects_the_text_and_hires_banks() {
        let glyph = 32usize;

        let mut text = OricAtmos::new(trap_rom(), OricModel::Atmos);
        text.ram[0xBB80] = 9; // alternate charset, single height, steady
        text.ram[0xBB81] = glyph as u8;
        text.ram[0xB400 + glyph * 8] = 0;
        text.ram[0xB800 + glyph * 8] = 0x20;
        text.scan_line(0);
        assert_eq!(text.framebuffer[6], ORIC_PALETTE[7]);

        let mut hires = OricAtmos::new(trap_rom(), OricModel::Atmos);
        hires.ula_mode = MODE_HIRES | MODE_50HZ;
        hires.ram[0xBF68] = 9;
        hires.ram[0xBF69] = glyph as u8;
        hires.ram[0x9800 + glyph * 8] = 0;
        hires.ram[0x9C00 + glyph * 8] = 0x20;
        hires.scan_line(200);
        assert_eq!(
            hires.framebuffer[200 * FB_WIDTH as usize + 6],
            ORIC_PALETTE[7]
        );
    }

    /// The mode register is the ULA's, not RAM's. The ROM's `HIRES` writes
    /// `$1E` into the last screen cell, lets the ULA scan it, and then
    /// overwrites it — so the mode has to outlive the byte that set it, and
    /// every line and frame after it (#341).
    #[test]
    fn a_scanned_mode_attribute_persists_after_the_byte_is_gone() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.ram[0xBFDF] = 0x1E; // HIRES, 50 Hz — the ROM's own choice of cell
        sys.run_frame();
        assert_eq!(sys.ula_mode(), MODE_HIRES | MODE_50HZ);

        sys.ram[0xBFDF] = 0x20;
        sys.ram[0xA000] = 0x7F; // six lit pixels at the top-left
        sys.run_frame();
        sys.run_frame();
        assert_eq!(sys.ula_mode(), MODE_HIRES | MODE_50HZ);
        assert_eq!(
            sys.framebuffer()[0],
            ORIC_PALETTE[7],
            "the bitmap byte at $A000 is line 0 of a HIRES display"
        );
    }

    /// HIRES is 200 bitmap lines with the 3-row text window *below* them:
    /// the window at $BF68 is lines 200..224, not the top of the screen.
    #[test]
    fn hires_text_window_is_at_the_bottom() {
        let glyph = 32usize;
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.ula_mode = MODE_HIRES | MODE_50HZ;
        sys.ram[0xBF68] = glyph as u8;
        sys.ram[0x9800 + glyph * 8] = 0x20;
        sys.ram[0xA000] = 0x40; // blank bitmap byte

        sys.scan_line(200);
        sys.scan_line(0);
        assert_eq!(sys.framebuffer[200 * FB_WIDTH as usize], ORIC_PALETTE[7]);
        assert_eq!(sys.framebuffer[0], ORIC_PALETTE[0]);
    }

    /// A mode attribute switches the rest of its own line: a HIRES code at
    /// column 0 of a TEXT line makes columns 1.. read the bitmap.
    #[test]
    fn a_mode_attribute_switches_the_rest_of_its_line() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.ram[0xBB80] = 0x1E; // HIRES, 50 Hz
        sys.ram[0xA001] = 0x7F; // bitmap line 0, column 1
        sys.scan_line(0);
        assert_eq!(sys.ula_mode(), MODE_HIRES | MODE_50HZ);
        assert_eq!(sys.framebuffer[6], ORIC_PALETTE[7]);
    }

    /// Attributes 24/25 and 28/29 clear the 50 Hz bit and the vertical
    /// counter resets after 264 lines instead of 312; 26/27 and 30/31 put it
    /// back (#341).
    #[test]
    fn sixty_hertz_attributes_shorten_the_frame() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        assert_eq!(sys.run_frame(), 312 * 64);

        sys.ram[0xBB80 + 10 * 40] = 0x18; // TEXT, 60 Hz, on display row 10
        assert_eq!(sys.run_frame(), 264 * 64, "the frame it is scanned in");
        assert_eq!(sys.run_frame(), 264 * 64, "and every frame after");
        assert_eq!(sys.frame_lines(), 264);

        sys.ram[0xBB80 + 10 * 40] = 0x1A; // TEXT, 50 Hz
        assert_eq!(sys.run_frame(), 312 * 64);

        sys.ram[0xBB80 + 10 * 40] = 0x1C; // HIRES, 60 Hz
        assert_eq!(sys.run_frame(), 264 * 64);
        // In HIRES that cell is bitmap line 186; clear it and switch back
        // from a bitmap line above it.
        sys.ram[0xBB80 + 10 * 40] = 0x40;
        sys.ram[0xA000 + 80 * 40] = 0x1E; // HIRES, 50 Hz
        assert_eq!(sys.run_frame(), 312 * 64);
    }

    /// The 6502 is never held off the bus: the ULA takes its DRAM slots in
    /// the other half of each 1 µs cycle (Brown's ULA guide, "Memory
    /// Multiplex"). So a CPU-bound loop gets 64 cycles a line in TEXT and in
    /// HIRES alike — there is no contention to model (#340).
    #[test]
    fn the_cpu_runs_uncontended_in_text_and_hires() {
        let measure = |mode: u8| {
            let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
            sys.ula_mode = mode;
            sys.run_frame(); // past the reset sequence
            let start = sys.cpu_cycles();
            let mut jumps = 0u64;
            while sys.frame_count() < 3 {
                sys.step_instruction();
                jumps += 1;
            }
            (sys.cpu_cycles() - start, jumps)
        };
        let (text_cycles, text_jumps) = measure(MODE_50HZ);
        let (hires_cycles, hires_jumps) = measure(MODE_HIRES | MODE_50HZ);

        assert_eq!((text_cycles, text_jumps), (hires_cycles, hires_jumps));
        // Two frames of the three-cycle `JMP $C000` loop: one jump per three
        // cycles, with no cycle lost to the ULA.
        let frames = 2 * 312 * 64;
        assert!(text_cycles.abs_diff(frames) < 3, "{text_cycles}");
        assert!(text_jumps.abs_diff(text_cycles / 3) <= 1, "{text_jumps}");
    }

    #[test]
    fn double_height_repeats_each_glyph_raster_line() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        let glyph = 32usize;
        let row = 0xBB80 + 40;
        sys.ram[row] = 10; // standard charset, double height, steady
        sys.ram[row + 1] = glyph as u8;
        sys.ram[0xB400 + glyph * 8 + 4] = 0x20;

        sys.scan_line(8);
        sys.scan_line(9);
        assert_eq!(sys.framebuffer[8 * FB_WIDTH as usize + 6], ORIC_PALETTE[7]);
        assert_eq!(sys.framebuffer[9 * FB_WIDTH as usize + 6], ORIC_PALETTE[7]);
    }

    /// Bit 7 complements both colours of its own cell. Red on black becomes
    /// cyan on white, and code 145, "inverse and red paper", shows cyan for its
    /// own cell and red paper after it. Both are the worked examples of Brown's
    /// guide v2.00, p. 26.
    #[test]
    fn inverse_video_complements_ink_and_paper_for_one_cell() {
        let glyph = 32u8;
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.ram[0xB400 + usize::from(glyph) * 8] = 0x20; // leftmost dot only
        for (cell, byte) in [0x01, glyph | 0x80, glyph, 145, glyph]
            .into_iter()
            .enumerate()
        {
            sys.ram[0xBB80 + cell] = byte;
        }
        sys.scan_line(0);
        let [black, red, white, cyan] = [0, 1, 7, 6].map(|code| ORIC_PALETTE[code]);
        let pair = |cell: usize| (sys.framebuffer[cell * 6], sys.framebuffer[cell * 6 + 1]);
        assert_eq!(pair(1), (cyan, white), "inverse glyph");
        assert_eq!(pair(2), (red, black), "the registers are unchanged");
        assert_eq!(pair(3), (cyan, cyan), "inverse attribute cell");
        assert_eq!(pair(4).1, red, "its paper, from the next cell");
    }

    #[test]
    fn flash_blanks_then_reveals_glyph_data_on_the_ula_phase() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        let glyph = 32usize;
        sys.ram[0xBB80] = 12; // standard charset, single height, flashing
        sys.ram[0xBB81] = glyph as u8;
        sys.ram[0xB400 + glyph * 8] = 0x20;

        sys.frame_count = 0;
        sys.scan_line(0);
        assert_eq!(sys.framebuffer[6], ORIC_PALETTE[0]);

        sys.frame_count = 0x10;
        sys.scan_line(0);
        assert_eq!(sys.framebuffer[6], ORIC_PALETTE[7]);
    }

    #[test]
    fn flash_also_gates_hires_bitmap_data() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.ula_mode = MODE_HIRES | MODE_50HZ;
        sys.ram[0xA000] = 12;
        sys.ram[0xA001] = 0x20;

        sys.frame_count = 0;
        sys.scan_line(0);
        assert_eq!(sys.framebuffer[6], ORIC_PALETTE[0]);
        sys.frame_count = 0x10;
        sys.scan_line(0);
        assert_eq!(sys.framebuffer[6], ORIC_PALETTE[7]);
    }

    /// With MAP released the top 16 KB is not a RAM address, so the ULA
    /// never strobes CAS for a write there (Brown's ULA guide, "Address
    /// Decode" and the write cycle). The RAM under the ROM keeps what it
    /// held, and only a write under MAP changes it.
    #[test]
    fn a_write_under_the_rom_reaches_ram_only_under_map() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.mem_write(0xC000, 0x42);
        assert_eq!(sys.mem_read(0xC000), 0x4C, "the ROM still answers");
        assert_eq!(sys.ram[0xC000], 0x00, "no RAM write without MAP");

        sys.set_expansion_romdis(true);
        sys.mem_write(0xC000, 0x43);
        assert_eq!(sys.ram[0xC000], 0x00, "nor with ROMDIS alone");

        sys.set_expansion_map(true);
        sys.mem_write(0xC000, 0x44);
        assert_eq!(sys.ram[0xC000], 0x44);
        assert_eq!(sys.mem_read(0xC000), 0x44);
    }

    #[test]
    fn via_register_round_trip() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        // DDRA = $FF, then ORA = $42; check via.ora().
        sys.mem_write(0x0303, 0xFF); // DDRA
        sys.mem_write(0x0301, 0x42); // ORA
        assert_eq!(sys.via.ora(), 0x42);
    }

    #[test]
    fn ay_bus_uses_driven_levels_in_all_idle_high_output_modes() {
        for ca2_mode in [0x08, 0x0A, 0x0E] {
            for cb2_mode in [0x80, 0xA0, 0xE0] {
                let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
                sys.mem_write(0x0303, 0xFF);
                sys.mem_write(0x030C, 0xCC);
                sys.mem_write(0x0301, 7);
                sys.start_ay_write_watch();
                sys.mem_write(0x030C, ca2_mode | cb2_mode);
                assert!(sys.via.ca2_drive && sys.via.ca2_out);
                assert!(sys.via.cb2_drive && sys.via.cb2_out);
                assert_eq!(
                    sys.psg.selected_register(),
                    7,
                    "both driven-high pins select the address, PCR={:02x}",
                    ca2_mode | cb2_mode
                );
                assert!(sys.ay_write_watch_records().expect("watch").is_empty());
            }
        }
    }

    fn ay_strobe_guest(ca2_mode: u8) -> Vec<u8> {
        let mut rom = trap_rom();
        let program = [
            0xA9, 0xFF, 0x8D, 0x03, 0x03, // DDRA = outputs
            0xA9, 0xCC, 0x8D, 0x0C, 0x03, // inactive controls
            0xA9, 7, 0x8D, 0x01, 0x03, // register address
            0xA9, ca2_mode, 0x8D, 0x0C, 0x03, // idle-high handshake/pulse
            0xAD, 0x01, 0x03, // read ORA: BC1 falls, writing R7 = 7
            0xA9, 14, 0x8D, 0x0F, 0x03, // data changes without a new strobe
            0xA9, 0xCC, 0x8D, 0x0C, 0x03, // inactive controls
            0xA9, 8, 0x8D, 0x01, 0x03, // amplitude register address
            0xA9, 0xEE, 0x8D, 0x0C, 0x03, // select R8
            0xA9, 0xCC, 0x8D, 0x0C, 0x03, // inactive controls
            0xA9, 15, 0x8D, 0x01, 0x03, // amplitude data
            0xA9, 0xAC, 0x8D, 0x0C, 0x03, // BDIR high: write R8 = 15
            0x8D, 0x00, 0x03, // CB2 pulse; release writes R8 again
            0x4C, 0x3D, 0xC0, // loop at $C03D
        ];
        rom[..program.len()].copy_from_slice(&program);
        rom
    }

    #[test]
    fn cpu_strobes_reach_the_ay_once_per_transfer() {
        for mode in [0xE8, 0xEA] {
            let mut sys = OricAtmos::new(ay_strobe_guest(mode), OricModel::Atmos);
            sys.start_ay_write_watch();
            for _ in 0..300 {
                sys.tick_cpu_cycle();
            }
            let writes: Vec<_> = sys
                .ay_write_watch_records()
                .expect("watch")
                .iter()
                .map(|w| (w.register, w.value))
                .collect();
            let expected: &[(u8, u8)] = if mode == 0xE8 {
                &[(7, 7), (7, 14), (8, 15), (8, 15)]
            } else {
                &[(7, 7), (8, 15), (8, 15)]
            };
            assert_eq!(writes, expected, "PCR={mode:02x}");
            assert_eq!(sys.psg.registers()[8], 15);
        }
    }

    #[test]
    fn restore_preserves_future_ay_strobes_at_each_guest_clock() {
        for mode in [0xE8, 0xEA] {
            for cut in 0..160 {
                let mut continuous = OricAtmos::new(ay_strobe_guest(mode), OricModel::Atmos);
                for _ in 0..=cut {
                    continuous.tick_cpu_cycle();
                }
                let saved = postcard::to_allocvec(&continuous).expect("save guest clock");
                let mut restored: OricAtmos = postcard::from_bytes(&saved).expect("restore clock");
                for _ in 0..32 {
                    continuous.tick_cpu_cycle();
                    restored.tick_cpu_cycle();
                    assert_eq!(restored.psg.registers(), continuous.psg.registers());
                    assert_eq!(
                        restored.psg.selected_register(),
                        continuous.psg.selected_register()
                    );
                }
                assert_eq!(restored.take_audio_buffer(), continuous.take_audio_buffer());
                assert_eq!(
                    postcard::to_allocvec(&restored).expect("restored future"),
                    postcard::to_allocvec(&continuous).expect("continuous future")
                );
            }
        }
    }

    #[test]
    fn ay_bus_follows_port_a_read_strobes_and_their_release() {
        for mode in [0xE8, 0xEA] {
            let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
            sys.mem_write(0x0303, 0xFF);
            sys.mem_write(0x030C, 0xCC);
            sys.mem_write(0x0301, 7);
            sys.mem_write(0x030C, mode);
            assert_eq!(sys.psg.selected_register(), 7);
            assert_eq!(sys.mem_read(0x0301), 7);
            assert!(!sys.via.ca2_out);
            assert_eq!(sys.psg.registers()[7], 7, "read-generated BC1 falling edge");

            // Alternate ORA changes data without releasing the strobe.
            sys.mem_write(0x030F, 14);
            assert_eq!(sys.psg.selected_register(), 7);
            if mode == 0xE8 {
                sys.tick_cpu_cycle();
                assert!(!sys.via.ca2_out, "handshake waits for acknowledgement");
                sys.via.ca1 = false;
            }
            sys.tick_cpu_cycle();
            assert!(sys.via.ca2_out);
            assert_eq!(
                sys.psg.selected_register(),
                14,
                "released BC1 selects address"
            );
        }
    }

    #[test]
    fn ay_bus_follows_cb2_pulse_release_without_repeating_held_writes() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.mem_write(0x0303, 0xFF);
        sys.mem_write(0x030C, 0xCC);
        sys.mem_write(0x0301, 7);
        sys.mem_write(0x030C, 0xEE);
        sys.mem_write(0x030C, 0xCC);
        sys.mem_write(0x0301, 0x38);
        sys.mem_write(0x030C, 0xAC); // CA2 low, CB2 pulse-idle high.
        sys.start_ay_write_watch();
        sys.mem_write(0x0300, 0);
        assert!(!sys.via.cb2_out);
        assert!(sys.ay_write_watch_records().expect("watch").is_empty());
        sys.tick_cpu_cycle();
        assert!(sys.via.cb2_out);
        let writes = sys.ay_write_watch_records().expect("watch");
        assert_eq!(writes.len(), 1, "rising BDIR performs the transfer");
        assert_eq!((writes[0].register, writes[0].value), (7, 0x38));
        for _ in 0..20 {
            let _ = sys.mem_read(0x0300); // B reads do not trigger output handshakes.
            sys.tick_cpu_cycle();
        }
        assert_eq!(sys.ay_write_watch_records().expect("watch").len(), 1);
    }

    #[test]
    fn ay_bus_receives_cb2_handshake_release_from_tape_cb1() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.mem_write(0x0303, 0xFF);
        sys.mem_write(0x030C, 0xCC);
        sys.mem_write(0x0301, 7);
        sys.mem_write(0x030C, 0xEE);
        sys.mem_write(0x030C, 0xCC);
        sys.mem_write(0x0301, 0x38);
        sys.mem_write(0x030C, 0x9C); // CB2 handshake, acknowledge on rising CB1.
        sys.mem_write(0x0302, 0x40);
        sys.via.set_cb1_level(false);
        sys.mem_write(0x0300, 0x40); // Motor on; assert CB2 low.
        sys.insert_tape(vec![0x41]);
        sys.start_ay_write_watch();
        assert!(!sys.via.cb2_out);
        sys.tick_cpu_cycle();
        assert!(sys.via.cb1 && sys.via.cb2_out);
        let writes = sys.ay_write_watch_records().expect("watch");
        assert_eq!(writes.len(), 1);
        assert_eq!((writes[0].register, writes[0].value), (7, 0x38));
    }

    #[test]
    fn ay_bus_decodes_all_four_ca2_cb2_phases() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.mem_write(0x0303, 0xFF);

        // CA2=1, CB2=1: latch the register address.
        sys.mem_write(0x0301, 0x07);
        sys.mem_write(0x030C, 0xEE);
        assert_eq!(sys.psg.selected_register(), 7);

        // CA2=0, CB2=1: write port A to the selected register.
        sys.mem_write(0x030C, 0xCC);
        sys.mem_write(0x0301, 0x38);
        sys.mem_write(0x030C, 0xEC);
        assert_eq!(sys.psg.registers()[7], 0x38);

        // CA2=1, CB2=0: read the selected register onto VIA port A.
        sys.via.pa_in = 0;
        sys.mem_write(0x030C, 0xCE);
        assert_eq!(sys.via.pa_in, 0x38);

        // CA2=0, CB2=0: inactive; neither selected register nor data changes.
        sys.mem_write(0x030C, 0xCC);
        sys.mem_write(0x0301, 0xFF);
        assert_eq!(sys.psg.selected_register(), 7);
        assert_eq!(sys.psg.registers()[7], 0x38);
    }

    #[test]
    fn ay_watch_captures_data_writes_through_the_via() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.mem_write(0x0303, 0xFF); // DDRA = $FF (port A all output)
        assert!(sys.ay_write_watch_records().is_none());
        let cap = sys.start_ay_write_watch();
        assert!(cap > 0);

        // Drive a select-then-write for R7=0x38, then R8=0x0F, the way the
        // ROM does: load port A, then pulse PCR for BC1/BDIR. PCR=$EE
        // selects (CA2=1,CB2=1); PCR=$EC writes (CA2=0,CB2=1); PCR=$00 is
        // inactive so a port-A load between operations is not latched.
        let program = |sys: &mut OricAtmos, reg: u8, val: u8| {
            sys.mem_write(0x030C, 0x00); // inactive
            sys.mem_write(0x0301, reg); // port A = register index
            sys.mem_write(0x030C, 0xEE); // CA2=1,CB2=1 → select
            sys.mem_write(0x030C, 0x00); // inactive
            sys.mem_write(0x0301, val); // port A = data
            sys.mem_write(0x030C, 0xEC); // CA2=0,CB2=1 → write data
        };
        program(&mut sys, 7, 0x38);
        program(&mut sys, 8, 0x0F);

        let records = sys.ay_write_watch_records().expect("armed");
        assert_eq!(records.len(), 2, "two data writes captured");
        assert_eq!((records[0].register, records[0].value), (7, 0x38));
        assert_eq!((records[1].register, records[1].value), (8, 0x0F));

        sys.clear_ay_write_watch_records();
        assert_eq!(sys.ay_write_watch_records().expect("armed").len(), 0);
        sys.stop_ay_write_watch();
        assert!(sys.ay_write_watch_records().is_none());
    }

    #[test]
    fn keyboard_senses_on_pb3() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.mem_write(0x0303, 0xFF); // DDRA: PSG data bus output
        // Press the key at column 3, row 5.
        sys.press_key(3, 5);
        // Select column 3 on port B (PB0-2).
        sys.mem_write(0x0300, 0x03);

        let write_port_a = |sys: &mut OricAtmos, value: u8| {
            sys.mem_write(0x030C, 0x00);
            sys.mem_write(0x0301, 14);
            sys.mem_write(0x030C, 0xEE); // select AY port A
            sys.mem_write(0x030C, 0x00);
            sys.mem_write(0x0301, value);
            sys.mem_write(0x030C, 0xEC); // write AY port A
        };

        // Drive row 5 low through AY port A: the pressed key grounds the
        // sense, so PB3 reads high.
        write_port_a(&mut sys, !(1u8 << 5));
        assert_ne!(sys.via.pb_in & 0x08, 0, "PB3 should sense the pressed key");
        // Driving a different row leaves the sense clear.
        write_port_a(&mut sys, !(1u8 << 2));
        assert_eq!(
            sys.via.pb_in & 0x08,
            0,
            "PB3 clear when the row is not driven"
        );

        // A VIA latch change without an AY write must not alter the matrix.
        sys.mem_write(0x030C, 0x00);
        sys.mem_write(0x0301, !(1u8 << 5));
        assert_eq!(
            sys.via.pb_in & 0x08,
            0,
            "the VIA latch does not bypass AY port A"
        );
    }

    #[test]
    fn key_press_and_release_round_trip() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        sys.press_key(2, 5);
        assert_eq!(sys.keyboard[2] & (1 << 5), 0);
        sys.release_key(2, 5);
        assert_eq!(sys.keyboard[2] & (1 << 5), 1 << 5);
    }

    /// Configure the VIA the way an IJK read routine does: PB4 a driven-low
    /// output (interface enable), port A bits 0-5 inputs and 6-7 outputs.
    fn enable_ijk(sys: &mut OricAtmos) {
        sys.mem_write(0x0302, 0x10); // DDRB: PB4 output
        sys.mem_write(0x0300, 0x00); // ORB: PB4 low
        sys.mem_write(0x0303, 0xC0); // DDRA: bits 6-7 output, 0-5 input
    }

    #[test]
    fn ijk_joystick_reads_on_port_a_when_enabled_and_selected() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        enable_ijk(&mut sys);

        // Select the left port (port A bit 6) and read it idle.
        sys.mem_write(0x0301, 0x40);
        let pa = sys.mem_read(0x0301);
        assert_eq!(pa & 0x20, 0, "bit 5 low = IJK present");
        assert_eq!(pa & 0x1F, 0x1F, "no directions held");

        // Press left-port up + fire: bit 4 (up) and bit 2 (fire) go low.
        sys.set_joystick(1, true, false, false, false, true);
        let pa = sys.mem_read(0x0301);
        assert_eq!(pa & 0x10, 0, "up → bit 4 low");
        assert_eq!(pa & 0x04, 0, "fire → bit 2 low");
        assert_eq!(pa & 0x01, 0x01, "right idle high");

        // The right-port stick is independent — selecting bit 7 reads it.
        sys.set_joystick(2, false, false, true, false, false); // left
        sys.mem_write(0x0301, 0x80);
        let pa = sys.mem_read(0x0301);
        assert_eq!(pa & 0x02, 0, "right-port left → bit 1 low");
        assert_eq!(
            pa & 0x10,
            0x10,
            "right-port up idle (left stick not selected)"
        );
    }

    #[test]
    fn ijk_inactive_unless_pb4_is_a_driven_low_output() {
        let mut sys = OricAtmos::new(trap_rom(), OricModel::Atmos);
        // DDRA set for the read, but PB4 left as an input (interface disabled).
        sys.mem_write(0x0303, 0xC0);
        sys.mem_write(0x0301, 0x40); // select left port
        sys.set_joystick(1, true, false, false, false, false);
        // With the interface disabled, the joystick must not drive port A: the
        // marker bit 5 stays high (open lines read high).
        let pa = sys.mem_read(0x0301);
        assert_ne!(pa & 0x20, 0, "no IJK drive while PB4 is not a low output");
    }
}

#[cfg(test)]
#[path = "../tests/support/csave_replay.rs"]
mod csave_replay;
