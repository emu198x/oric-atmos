# oric-atmos

The Oric-1 and Oric Atmos, 6502 home computers from Tangerine and Oric
Products International, as Rust crates you can use on their own: the shared
wiring, a fixed board for each machine, and a headless runtime.

| Crate | Registry |
|---|---|
| [`emu198x-common-oric`](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-common-oric) | [crates.io](https://crates.io/crates/emu198x-common-oric) |
| [`emu198x-machine-oric-1-16k`](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-machine-oric-1-16k) | [crates.io](https://crates.io/crates/emu198x-machine-oric-1-16k) |
| [`emu198x-machine-oric-atmos`](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-machine-oric-atmos) | [crates.io](https://crates.io/crates/emu198x-machine-oric-atmos) |
| [`emu198x-runtime-oric-atmos`](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-runtime-oric-atmos) | [crates.io](https://crates.io/crates/emu198x-runtime-oric-atmos) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Emu198x Oric Atmos binary and the browser fleet
use these crates.

## What it models

This is a whole machine, not a chip. The crates split it like this:

- **`emu198x-common-oric`** is the wiring every board shares: a 6502A at 1 MHz, a 6522 VIA
  at `$0300-$03FF`, an AY-3-8912 reached through the VIA, the custom ULA with
  its TEXT and HIRES modes, the keyboard, cassette transport, the expansion
  port's ROMDIS and MAP lines, and an optional 6551 serial card.
- **`emu198x-machine-oric-atmos`** is that wiring with 64 KB of RAM: the board of
  the 48K Oric-1 and the Atmos.
- **`emu198x-machine-oric-1-16k`** is that wiring with 16 KB of RAM: the 16K
  Oric-1.
- **`emu198x-runtime-oric-atmos`** wraps the board for a host. It holds the
  machine profiles, input, media loading, snapshots and cassette recording.

The AY-3-8912 is not directly addressable. VIA port A carries its data bus,
CA2 drives BC1 and CB2 drives BDIR. The ULA fetches each character cell from
RAM as the beam reaches it, with serial attributes, so a program that changes
the screen part-way along a line affects only the cells still to come. The
frame length follows the ULA's 50 or 60 Hz bit.

The 48K Oric-1 and the Atmos have 64 KB of DRAM, 48 KB of it below the 16 KB BASIC and OS ROM at
`$C000-$FFFF`. An expansion peripheral can hide the ROM and reach the RAM under
it. Nothing on the bare board drives those lines.

The 16K Oric-1 has 16 KB of DRAM and ignores the top two address lines, so the
same RAM answers at `$0000`, `$4000` and `$8000`. BASIC 1.0 notices at switch-on
and reports 15102 bytes free, and the screen sits 32 KB lower in memory. A
program written for 48K overwrites itself or the screen as it loads, or stops
with BASIC's `OUT OF MEMORY`.

The crates ship no firmware. The caller supplies the 16 KB ROM.

The runtime recognises the ROMs in MAME's `oric1` and `orica` sets by checksum,
so it finds them in the ROM directory as zips or loose files under any name.

Text typed through the shared tools follows the keyboard table in the fitted
ROM, because the ROMs differ. The standard BASIC 1.0 and 1.1 have `"` on
SHIFT and `'`, and `@` on SHIFT and `2`; the UK BASIC 1.1 has them the other way
round. The Oric has `£` and no `_`, backquote or `~`, so those three are
refused.

Cassette recording works through the guest's own `CSAVE`. Use it to record a
BASIC program or a memory block. When the motor stops, export the recording
with the shared script or MCP command:

```json
{"action":"export_media","slot":"tape-1","format":"tap","path":"recording.tap"}
```

Export creates a new file. A TAP can contain several completed recordings, and
files saved at either speed load with ordinary `CLOAD`. Snapshots preserve the
original signal, including an active recording. Version-8 and version-9
snapshots still load; version 8 starts with an empty recorder. Save a snapshot before
a hard reset to keep the recording. Signals without supported ROM framing, and
Atmos `STORE` arrays, stay in the snapshot when TAP export fails.

The three models are the 48K Oric-1, the 16K Oric-1 and the Atmos.

## Using it

```rust
use emu198x_machine_oric_atmos::{OricAtmos, OricModel};

let rom = vec![0u8; 16 * 1024];
let mut oric = OricAtmos::new(rom, OricModel::Atmos);
let _cycles = oric.run_frame();
let _pixels = oric.framebuffer();
```

The 16K Oric-1 is `emu198x_machine_oric_1_16k::Oric1::new(rom, Board)`.

The [API documentation](https://docs.rs/emu198x-machine-oric-atmos) is on
docs.rs, and so is the
[runtime's](https://docs.rs/emu198x-runtime-oric-atmos).

## How it is checked

Each row is a group of tests in the `tests/` folders of the
[machine](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-machine-oric-atmos/tests)
and
[runtime](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-runtime-oric-atmos/tests)
crates, plus unit tests in the source.

The real ROMs cannot be copied to a public runner, so most tests here use
firmware this project wrote. The tests that need the real ROMs are marked
`#[ignore]` or opt in with an environment variable, and run only when the ROMs
are present locally. The runtime's tests check each ROM by SHA-256 before use.

| Area | Checked against |
|---|---|
| The machine starts and runs code from the ROM socket, and a frame reaches the framebuffer | Firmware written for this project. The test says it does not prove the real firmware boots |
| Boot to the initial screen, and distinct banners for BASIC 1.0 and 1.1 | The real ROMs, locally. Nothing is compared with a hardware recording |
| The 16K board's repeating RAM and lower screen | Oric Products International's *Service Manual for the Oric-1 and Oric Atmos* (1984), pp. 10-11, and *The Oric Atmos Handbook* (1984), pp. 151-152, for the screen addresses |
| The 16K Oric-1's 15102 bytes free, and the same TEXT and HIRES pictures as the 48K one | The real BASIC 1.0 ROM, locally. The Handbook, p. 157, gives the 48K figure, 47870, which is 32 KB more |
| `CSAVE` recording, TAP export and reload | The stock ROMs saving a known memory block and a BASIC program at both speeds, then loading them back in a fresh machine. The syntax follows the *Atmos User Manual*, pp. 64-65 |
| Typing every character that has a key | The real BASIC 1.0 and 1.1 ROMs, locally, by reading the screen back. The character codes follow *The Oric Atmos Handbook* (1984), p. 230 |
| Tape playback | Oricutron's `tape.c` is named as the precedent for the pulse timings. It is an implementation, not a measurement |
| AY-through-VIA wiring | The Oric-1 48K schematic and the Oric Products International service manual (1984), p. 53 and pp. 16-20, as the source cites them |
| Expansion port lines | Mike Brown's *The Oric 1/Atmos Unofficial ULA Guide* v1.02, and *The Oric-1 Companion*, p. 111, as the source cites them |
| Display timing, character-cell fetches and no CPU contention | Version 2.00 of the same guide (2018, corrected 2020), which traces the gates of a decapped ULA. The raster size follows MAME's `oric.cpp` |
| Serial card | Euphoric's address convention and Oricutron's behaviour, consulted for facts only |
| Snapshots, firmware identity, model switching | The crates' own behaviour; the tests name no outside source |

MAME, Oricutron and Euphoric are implementations, not measurements of
hardware. No test here compares the crates with a recording from a real Oric.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Aoric-atmos),
where this machine's issues carry the `chip:oric-atmos` label. None was open
for a wrong behaviour on 2 January 2027; the gaps are under
[Not modelled](#not-modelled).

## Uncertainties

These are places where I don't know that the crates are right.

- **The serial card's address.** The card sits at `$031C-$031F`, which is
  Euphoric's convention, and Oricutron uses the same default. The source says
  no source in the reference library gives the card's decode.
- **The expansion lines' electrical polarity.** The source says no source in
  the reference library gives ROMDIS's polarity or connector pin, so the API
  names the logical state, asserted or released, rather than a level.
- **A real 16K Oric-1.** I haven't compared that model with one. Its behaviour
  follows the service manual, and the real ROM agrees with it.
- **What a floating bus reads.** Where nothing drives the bus, a read returns
  `$FF`. The source says no source states what an
  Oric's floating bus reads.

## Not modelled

- **The Microdisc controller.** There is no disk controller, no DOS ROM and no
  disk format.
  ([emu198x#343](https://github.com/emu198x/emu198x/issues/343))
- **Board and amplifier revisions.** Oric changed both boards during their
  life. I haven't worked out which changes a program or a listener could notice.
  ([emu198x#2543](https://github.com/emu198x/emu198x/issues/2543))

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use these crates on their own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which crate is at fault before filing.

The most useful reports name the Oric model and ROM version, include the
program or register sequence, and say what real hardware does and how you
know: a manual page, a recording, or a photograph.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

Each crate is versioned on its own and bumps only when it changes; see the
changelog in each crate's folder, such as the
[machine crate's](https://github.com/emu198x/oric-atmos/blob/main/crates/emu198x-machine-oric-atmos/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crates that changed and publishes them.

Licensed GPL-2.0-or-later.
