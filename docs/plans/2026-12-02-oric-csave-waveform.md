# Oric Atmos cassette recording replay

Engineering-frontier work for [Emu198x #342](https://github.com/emu198x/emu198x/issues/342).

1. Exercise the stock Atmos ROM through the keyboard. Save a known 16-byte RAM block in fast and slow modes.
2. Sample the VIA from a private machine test at each CPU cycle. Record complete PB7 intervals while PB6 drives the relay. Compare with CB2 as a negative control.
3. Decode the captured framing and compare the filename, load range and payload with the command and independently chosen RAM bytes. Where the existing TAP playback can consume the result, boot a fresh ROM and load the recovered bytes.
4. Use these results to propose how to retain the signal and read existing snapshots before changing the machine or runtime.

## Replay result

The UK Atmos BASIC 1.1 ROM (SHA-256 `4ee38987c85ab007761cfd382f1c726c41a0a47dfddc6c3700d503dca150bfda`) recorded the 16 bytes at `$5000–$500F` under the filename `X`. The [Atmos User Manual, pp. 64–65](https://thespider.oric.org/manuals/Oric-Atmos_Manual.pdf#page=69) gives the memory-block syntax and the optional slow mode.

| ROM mode | 210-clock intervals | 418-clock intervals | CB2 intervals |
| --- | ---: | ---: | ---: |
| Fast | 5,763 | 1,997 | 0 |
| Slow | 28,042 | 15,976 | 0 |

In fast mode a one uses two 210-clock intervals and a zero uses 418 then 210 clocks. In slow mode a one uses sixteen 210-clock intervals and a zero uses eight 418-clock intervals. Both modes yielded a 259-byte leader, sync, the same file header and name, and the complete payload after validating start, parity, and stop bits. A fresh machine loaded each decoded stream with ordinary `CLOAD"X"` and recovered the exact bytes. The decoder rejected the CB2 trace and a PB7 trace with an invalid interval.

```sh
cargo test --locked --release -p emu198x-machine-oric-atmos csave_memory_block_waveforms -- --ignored --nocapture
```

Set `EMU198X_ORIC_ATMOS_ROM` to the stock ROM if it is stored outside `~/.emu198x/roms/oric/oric.rom`. This probe exercises one completed memory-block recording per speed. BASIC programs, multiple files, restore during a pulse, and TAP export are covered in [the cassette recording plan](2026-12-02-oric-cassette-recording.md).
