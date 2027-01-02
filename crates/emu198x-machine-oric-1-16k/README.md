# 16K Oric-1 board

The 16K Oric-1 is a different board from the 48K one, with two TMS4416 RAM chips
in place of eight 4164s. It has the same ULA, 6522 VIA, AY-3-8912 and 16 KB ROM.

The board ignores the top two address lines when it reaches the RAM, so the same
16 KB answers at `$0000`, `$4000` and `$8000`. BASIC 1.0 tests for that at
switch-on. It then ends its memory at `$3FFF` and puts the TEXT screen at
`$3B80`.

The source is Oric Products International's *Service Manual for the Oric-1 and
Oric Atmos* (1984), pp. 10-11 and 60-65. The same manual says the 16K machine
"is not suitable for use with disc drives".

```rust
use emu198x_machine_oric_1_16k::{Board, Oric1};

let rom = vec![0u8; 16 * 1024];
let mut oric = Oric1::new(rom, Board);
oric.run_frame();
```

You supply the ROM. I haven't compared this with a real 16K Oric-1.
