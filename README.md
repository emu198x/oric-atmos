# oric-atmos

The Oric Atmos family: the Oric-1 and Atmos board and the headless runtime.

| Crate | Registry |
|---|---|
| [`emu198x-machine-oric-atmos`](crates/emu198x-machine-oric-atmos) | [crates.io](https://crates.io/crates/emu198x-machine-oric-atmos) |
| [`emu198x-runtime-oric-atmos`](crates/emu198x-runtime-oric-atmos) | [crates.io](https://crates.io/crates/emu198x-runtime-oric-atmos) |

Part of [Emu198x](https://github.com/emu198x/emu198x), a family of
cycle-accurate retro-computing emulators. Used by the Emu198x Oric Atmos binary and the browser fleet.

## Cassette recording

Use the guest's `CSAVE` to record a BASIC program or memory block. When the
motor stops, export the recording with the shared script or MCP command.

```json
{"action":"export_media","slot":"tape-1","format":"tap","path":"recording.tap"}
```

Export creates a new file. A TAP can contain several completed recordings,
and files saved in either speed load with ordinary `CLOAD`. Version-9
snapshots preserve the original signal, including an active recording.
Version-8 snapshots still load and start with an empty recorder. Save a
snapshot before a hard reset to keep the recording. Signals without supported
ROM framing and Atmos `STORE` arrays stay in the snapshot when TAP export
fails.

Each crate is versioned on its own and bumps only when it changes. Releases go
through release-plz: merging its release pull request tags the crate and
publishes it.

Licensed GPL-2.0-or-later.
