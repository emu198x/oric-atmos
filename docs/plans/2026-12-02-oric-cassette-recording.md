# Oric cassette recording and TAP export

Engineering-frontier work for [Emu198x #342](https://github.com/emu198x/emu198x/issues/342). The stock-ROM waveform replay defines the fast and slow framing used here.

1. Sample the relay and PB7 after each VIA tick in the machine crate. Retain driven levels, high-impedance intervals and independent motor windows. Unit-test output direction, uninterrupted runs and motor stops.
2. Carry the recorder in the runtime's version-9 snapshot envelope. Read the version-8 machine payload as before and start with an empty recorder. Verify legacy bytes and interruption during live recording.
3. Decode ordinary recordings in the runtime and encode them through the existing Format198x codec. Add TAP export on `tape-1` through the shared session. Refuse active, malformed or unsupported recordings and check the captured signal is retained.
4. Boot fresh stock ROMs, run keyboard SAVE and LOAD through the session, compare the recovered data, verify immutable destinations, and exercise multiple files and restore during pulse, header and body. Run workspace formatting, Clippy, tests and coverage, then open a pull request.

## Verification

The shared session recorded a fast memory block, a slow memory block and a BASIC program through each reference ROM. A fresh machine of each model reopened the exported file, recovered both 16-byte blocks and ran the BASIC program. The original mounted file remained byte-identical after an export to its occupied path was refused.

On Atmos, restores during a leader pulse, header pulse and payload pulse produced the same completed signal and TAP as uninterrupted capture. A synthetic version-8 snapshot was generated from the previous runtime at `8710236`. The compatibility test compares its SHA-256 before checking restored RAM, time and the empty recording.

```sh
cargo test --locked --workspace
EMU198X_ORIC_REFERENCE_ROM_DIR=/path/to/reference-roms \
  cargo test --locked --release -p emu198x-runtime-oric-atmos \
    --test real_rom_firmware recording_exports -- --ignored --nocapture
```
