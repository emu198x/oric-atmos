# oric-atmos

The Oric-1 and Oric Atmos, 6502 home computers from Tangerine and Oric
Products International, as Rust crates you can use on their own: the machine
and a headless runtime.

| Crate | Registry |
|---|---|
| [`emu198x-machine-oric-atmos`](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-machine-oric-atmos) | [crates.io](https://crates.io/crates/emu198x-machine-oric-atmos) |
| [`emu198x-runtime-oric-atmos`](https://github.com/emu198x/oric-atmos/tree/main/crates/emu198x-runtime-oric-atmos) | [crates.io](https://crates.io/crates/emu198x-runtime-oric-atmos) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Emu198x Oric Atmos binary and the browser fleet
use these crates.

## What it models

This is a whole machine, not a chip. The crates split it like this:

- **`emu198x-machine-oric-atmos`** is the board: a 6502A at 1 MHz, a 6522 VIA
  at `$0300-$03FF`, an AY-3-8912 reached through the VIA, the custom ULA with
  its TEXT and HIRES modes, the keyboard, cassette transport, the expansion
  port's ROMDIS and MAP lines, and an optional 6551 serial card.
- **`emu198x-runtime-oric-atmos`** wraps the board for a host. It holds the
  machine profiles, input, media loading, snapshots and cassette recording.

The AY-3-8912 is not directly addressable. VIA port A carries its data bus,
CA2 drives BC1 and CB2 drives BDIR. The ULA renders the display line by line
from RAM as the beam scans it, with serial attributes, so mid-frame changes
land on the right rows. The frame length follows the ULA's 50 or 60 Hz bit.

Both models have 64 KB of DRAM, 48 KB of it below the 16 KB BASIC and OS ROM at
`$C000-$FFFF`. An expansion peripheral can hide the ROM and reach the RAM under
it. Nothing on the bare board drives those lines.

The crates ship no firmware. The caller supplies the 16 KB ROM.

The runtime recognises the ROMs in MAME's `oric1` and `orica` sets by checksum,
so it finds them in the ROM directory as zips or loose files under any name.

Cassette recording works through the guest's own `CSAVE`. Use it to record a
BASIC program or a memory block. When the motor stops, export the recording
with the shared script or MCP command:

```json
{"action":"export_media","slot":"tape-1","format":"tap","path":"recording.tap"}
```

Export creates a new file. A TAP can contain several completed recordings, and
files saved at either speed load with ordinary `CLOAD`. Version-9 snapshots
preserve the original signal, including an active recording. Version-8
snapshots still load and start with an empty recorder. Save a snapshot before
a hard reset to keep the recording. Signals without supported ROM framing, and
Atmos `STORE` arrays, stay in the snapshot when TAP export fails.

The two models are the Oric-1 48K and the Atmos. Both profiles use the same
64 KB DRAM board. Issue
[emu198x#2543](https://github.com/emu198x/emu198x/issues/2543) says the 16 KiB
BN0135 Oric-1 board is not modelled, and that other board and amplifier
revisions have not been qualified. I have not checked what differs between
them.

## Using it

```rust
use emu198x_machine_oric_atmos::{OricAtmos, OricModel};

let rom = vec![0u8; 16 * 1024];
let mut oric = OricAtmos::new(rom, OricModel::Atmos);
let _cycles = oric.run_frame();
let _pixels = oric.framebuffer();
```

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
| `CSAVE` recording, TAP export and reload | The stock ROMs saving a known memory block and a BASIC program at both speeds, then loading them back in a fresh machine. The syntax follows the *Atmos User Manual*, pp. 64-65 |
| Tape playback | Oricutron's `tape.c` is named as the precedent for the pulse timings. It is an implementation, not a measurement |
| AY-through-VIA wiring | The Oric-1 48K schematic and the Oric Products International service manual (1984), p. 53 and pp. 16-20, as the source cites them |
| Expansion port lines | Mike Brown's *The Oric 1/Atmos Unofficial ULA Guide* v1.02, and *The Oric-1 Companion*, p. 111, as the source cites them |
| Display timing and no CPU contention | The same ULA guide, "Memory Multiplex". The raster size follows MAME's `oric.cpp` |
| Serial card | Euphoric's address convention and Oricutron's behaviour, consulted for facts only |
| Snapshots, firmware identity, model switching | The crates' own behaviour; the tests name no outside source |

MAME, Oricutron and Euphoric are implementations, not measurements of
hardware. No test here compares the crates with a recording from a real Oric.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Aoric-atmos),
where this machine's issues carry the `chip:oric-atmos` label. This list was
last checked against it on 10 December 2026.

- **The display samples a whole scanline at its start.** The renderer reads
  display RAM once per line, not at the ULA's character-cell fetch times. The
  issue asks for sampling at the fetch time.
  ([emu198x#2543](https://github.com/emu198x/emu198x/issues/2543))

## Uncertainties

These are places where I don't know that the crates are right.

- **The serial card's address.** The card sits at `$031C-$031F`, which is
  Euphoric's convention, and Oricutron uses the same default. The source says
  no source in the reference library gives the card's decode.
- **The expansion lines' electrical polarity.** The source says no source in
  the reference library gives ROMDIS's polarity or connector pin, so the API
  names the logical state, asserted or released, rather than a level.
- **What a floating bus reads.** Where nothing drives the bus, a read returns
  `$FF`, the same as absent RAM. The source says no source states what an
  Oric's floating bus reads.

## Not modelled

- **The Microdisc controller.** There is no disk controller, no DOS ROM and no
  disk format.
  ([emu198x#343](https://github.com/emu198x/emu198x/issues/343))
- **The 16 KiB Oric-1 board and other board revisions.** The BN0135 board is
  not modelled.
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
