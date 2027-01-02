# Shared Oric wiring

`OricCore` is the wiring every Oric has: a 6502A, the HCS 10017 ULA, a 6522 VIA,
an AY-3-8912, the keyboard, the cassette port and the expansion port. It takes
the size of the board's RAM.

Use it through a machine crate, which fixes that:

- [`emu198x-machine-oric-atmos`](https://crates.io/crates/emu198x-machine-oric-atmos):
  the 64 KB board of the 48K Oric-1 and the Atmos.
- [`emu198x-machine-oric-1-16k`](https://crates.io/crates/emu198x-machine-oric-1-16k):
  the 16K Oric-1.
