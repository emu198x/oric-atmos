# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.50.1](https://github.com/emu198x/oric-atmos/compare/emu198x-runtime-oric-atmos-v0.50.0...emu198x-runtime-oric-atmos-v0.50.1) - 2027-01-02

### Fixed

- keep the shift on a character typed during the Oric's keyboard scan
- type the characters the fitted Oric ROM has on each key

## [0.50.0](https://github.com/emu198x/oric-atmos/compare/emu198x-runtime-oric-atmos-v0.49.2...emu198x-runtime-oric-atmos-v0.50.0) - 2027-01-02

### Added

- [**breaking**] add a 16K Oric-1

## [0.49.2](https://github.com/emu198x/oric-atmos/compare/emu198x-runtime-oric-atmos-v0.49.1...emu198x-runtime-oric-atmos-v0.49.2) - 2027-01-02

### Fixed

- keep the Oric's colours in a save made part-way along a line
- show Oric screen changes only where the beam has yet to reach

## [0.49.1](https://github.com/emu198x/oric-atmos/compare/emu198x-runtime-oric-atmos-v0.49.0...emu198x-runtime-oric-atmos-v0.49.1) - 2026-12-30

### Performance

- run the Oric with two fifths less processor time

## [0.49.0](https://github.com/emu198x/oric-atmos/compare/emu198x-runtime-oric-atmos-v0.48.9...emu198x-runtime-oric-atmos-v0.49.0) - 2026-12-22

### Added

- [**breaking**] recognise ROMs by checksum and move to shell 0.45

## [0.48.9](https://github.com/emu198x/oric-atmos/compare/emu198x-runtime-oric-atmos-v0.48.8...emu198x-runtime-oric-atmos-v0.48.9) - 2026-12-02

### Added

- *(oric)* record and export cassette saves

### Changed

- First release under the `emu198x-runtime-oric-atmos` name. Until now the crate was
  `runtime-oric-atmos`, versioned with the Emu198x suite and unpublished.

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/runtime-oric-atmos-v0.2.0) - 2026-06-04

### Added

- 6502 group on the shared debug tools (8 machines + Atari 800XL)
- *(parity)* Jupiter Ace / Acorn Atom / Oric Atmos / SVI-328 operational parity

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- rustfmt the workspace clean
