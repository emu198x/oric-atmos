#!/usr/bin/env python3
"""Build synthetic, fully-free firmware images that prove a machine boots.

The Oric Atmos manufacturer ROM cannot be copied to a public CI runner. So
the claim that matters most — "does this machine start at all" — is the
one public CI can least often check.

A synthetic firmware image answers a weaker but real version of it. The
machine crate takes its ROM as bytes, so the ROM socket can hold code this
project wrote. That proves the reset vector is fetched, the ROM is readable
where the memory map says it is, the CPU executes, the video hardware takes
its programming, and a frame reaches the framebuffer.

**It does not prove the manufacturer's firmware boots.** That is a different
and stronger claim, available only where the real ROM may be distributed.
The two should be worded differently wherever they are reported.

The Oric has no background register: colour lives in the text stream
itself, as attribute bytes. Filling video RAM with a paper attribute makes
every cell background, so the whole frame becomes one colour.

Each image is paired with a control image that spins immediately without
touching any hardware. The control is what "the firmware never ran" looks
like, and it renders black. That is the comparison the expected colour is
chosen against; it is not guesswork about what a hung machine would show.

Run with no arguments to write the images; `--check` rebuilds and compares
instead, for CI.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def oric_atmos() -> bytes:
    """Oric Atmos, 16 KiB ROM at `$C000`.

    The Oric has no background register: colour lives in the text stream
    itself, as attribute bytes. Filling video RAM at `$BB80` with a paper
    attribute makes every cell background, so the whole frame becomes one
    colour. `$16` is attribute 22 — paper 6.
    """
    rom = bytearray(b"\xFF" * 0x4000)
    rom[:26] = bytes([
        0x78,                     # sei
        0xA9, 0x16,               # lda #$16        paper attribute
        0xA2, 0x00,               # ldx #$00
        0x9D, 0x80, 0xBB,         # sta $BB80,x     loop
        0x9D, 0x80, 0xBC,         # sta $BC80,x
        0x9D, 0x80, 0xBD,         # sta $BD80,x
        0x9D, 0x80, 0xBE,         # sta $BE80,x
        0x9D, 0x80, 0xBF,         # sta $BF80,x
        0xE8,                     # inx
        0xD0, 0xEE,               # bne loop
        0x4C, 0x17, 0xC0,         # jmp $C017
    ])
    rom[0x3FFC:0x3FFE] = bytes([0x00, 0xC0])
    return bytes(rom)


def oric_atmos_control() -> bytes:
    """The same socket, spinning immediately. Renders black."""
    rom = bytearray(b"\xFF" * 0x4000)
    rom[:4] = bytes([0x78, 0x4C, 0x01, 0xC0])
    rom[0x3FFC:0x3FFE] = bytes([0x00, 0xC0])
    return bytes(rom)


IMAGES = {
    "oric-atmos.rom": oric_atmos,
    "oric-atmos-control.rom": oric_atmos_control,
}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=HERE)
    parser.add_argument(
        "--check",
        action="store_true",
        help="rebuild and compare with the committed images instead of writing",
    )
    args = parser.parse_args()

    drifted = []
    for name, build_image in IMAGES.items():
        path = args.out_dir / name
        image = build_image()
        if args.check:
            current = path.read_bytes() if path.exists() else b""
            if current != image:
                drifted.append(name)
        else:
            path.write_bytes(image)
            print(f"wrote {path} ({len(image)} bytes)")

    if drifted:
        print(f"synthetic firmware has drifted: {', '.join(drifted)}", file=sys.stderr)
        print(f"Run `python3 {Path(__file__).name}` and commit.", file=sys.stderr)
        return 1
    if args.check:
        print(f"synthetic firmware images are current ({len(IMAGES)})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
