//! Runtime wrapper for the Oric-1s and the Atmos.

use emu198x_common_oric::{FB_HEIGHT, FB_WIDTH};
use emu198x_shell::{
    AudioPacket, CapabilitySet, ControlCommand, FirmwareSet, FramePacket, HostIo, InputEvent,
    MachineCore, MachineError, MachineProfile, MachineTime, MediaKind, MediaSet, PixelFormat,
    ResetKind, RunResult, StopReason,
};

use crate::input::apply_input_event;
use crate::keyboard::{Keyboard, is_modifier};
use crate::machine::Oric;
use crate::profiles::{Model, profile_for};
use crate::snapshot;
use emu198x_shell::display::Display;

/// Framebuffer pixels per second.
const PIXEL_CLOCK_HZ: f64 = 6_000_000.0;

const BIOS_SIZE: usize = 16 * 1024;
const AUDIO_SAMPLE_RATE: u32 = 48_000;

/// How long SHIFT or CTRL goes down before a key pressed with it.
///
/// The ROM reads the modifiers and the keys at different moments of one
/// keyboard scan. A chord that lands between them types the plain key: typing
/// `&` gave `7` at up to one moment in ten, over a stretch of 3,000 cycles.
const MODIFIER_LEAD_CYCLES: u64 = 4_000;

pub struct OricRuntime {
    profile: MachineProfile,
    model: Model,
    machine: Option<Oric>,
    bios_bytes: Option<Vec<u8>>,
    time: MachineTime,
    rgba_framebuffer: Vec<u8>,
    controller_cache: crate::input::ControllerCache,
    /// What the keys type on the fitted ROM.
    keyboard: Keyboard,
    tape_bytes: Option<Vec<u8>>,
    /// Whether the 6551 serial card is fitted; survives a rebuild.
    serial_card: bool,
}

impl OricRuntime {
    #[must_use]
    pub fn blank(model: Model) -> Self {
        Self {
            profile: profile_for(model),
            model,
            machine: None,
            bios_bytes: None,
            time: MachineTime::default(),
            rgba_framebuffer: vec![0; (FB_WIDTH * FB_HEIGHT * 4) as usize],
            controller_cache: crate::input::ControllerCache::default(),
            keyboard: Keyboard::default(),
            tape_bytes: None,
            serial_card: false,
        }
    }

    /// Build directly from a 16 KB BASIC + OS ROM.
    ///
    /// # Errors
    ///
    /// Returns `MachineError::InvalidFirmware` if the ROM size is wrong.
    pub fn new(model: Model, bios: Vec<u8>) -> Result<Self, MachineError> {
        let mut runtime = Self::blank(model);
        runtime.set_bios(bios)?;
        Ok(runtime)
    }

    /// Build from a profile firmware set.
    ///
    /// # Errors
    ///
    /// Returns an error if firmware validation fails.
    pub fn from_firmware(model: Model, firmware: &FirmwareSet<'_>) -> Result<Self, MachineError> {
        let profile = profile_for(model);
        firmware.validate_for_profile(&profile)?;
        let bytes =
            firmware
                .bytes(model.firmware_id())
                .ok_or_else(|| MachineError::MissingFirmware {
                    id: model.firmware_id().to_owned(),
                })?;
        Self::new(model, bytes.to_vec())
    }

    /// Replace the ROM image and rebuild the wrapped machine.
    ///
    /// # Errors
    ///
    /// Returns `MachineError::InvalidFirmware` if the ROM size is wrong.
    pub fn set_bios(&mut self, bios: Vec<u8>) -> Result<(), MachineError> {
        if bios.len() != BIOS_SIZE {
            return Err(MachineError::InvalidFirmware {
                id: self.model.firmware_id().to_owned(),
                reason: format!("ROM is {} bytes; expected {BIOS_SIZE}", bios.len()),
            });
        }
        self.keyboard = Keyboard::from_rom(&bios).unwrap_or_default();
        self.bios_bytes = Some(bios);
        self.rebuild_machine();
        Ok(())
    }

    #[must_use]
    pub fn machine(&self) -> Option<&Oric> {
        self.machine.as_ref()
    }

    pub fn machine_mut(&mut self) -> Option<&mut Oric> {
        self.machine.as_mut()
    }

    #[must_use]
    pub fn model(&self) -> Model {
        self.model
    }

    /// Fit or remove the 6551 serial card at `$031C-$031F`. The choice
    /// outlives a hard reset or a new ROM; a card already fitted keeps its
    /// state.
    pub fn set_serial_card(&mut self, fitted: bool) {
        self.serial_card = fitted;
        if let Some(machine) = &mut self.machine {
            machine.set_serial_card(fitted);
        }
    }

    /// Whether the serial card is fitted.
    #[must_use]
    pub fn serial_card(&self) -> bool {
        self.serial_card
    }

    /// Queue bytes for the serial card to receive. Returns `false` when no
    /// card is fitted or no ROM is loaded.
    pub fn queue_serial_input(&mut self, bytes: &[u8]) -> bool {
        self.machine
            .as_mut()
            .is_some_and(|machine| machine.queue_serial_input(bytes))
    }

    /// Drain the bytes the Oric has sent through the serial card.
    pub fn drain_serial_output(&mut self) -> Vec<u8> {
        self.machine
            .as_mut()
            .map(Oric::drain_serial_output)
            .unwrap_or_default()
    }

    /// Drive the serial card's modem-status inputs, `true` meaning asserted.
    /// Returns `false` when no card is fitted or no ROM is loaded.
    pub fn set_serial_modem_inputs(&mut self, cts: bool, dsr: bool, dcd: bool) -> bool {
        self.machine
            .as_mut()
            .is_some_and(|machine| machine.set_serial_modem_inputs(cts, dsr, dcd))
    }

    pub(crate) fn set_time(&mut self, time: MachineTime) {
        self.time = time;
    }

    /// Install a machine restored from a snapshot, re-deriving the host RGBA
    /// framebuffer from its live state. Replaces the cold-boot rebuild on the
    /// restore path so the resumed machine keeps its CPU/VIA/PSG/RAM state.
    ///
    /// The Oric framebuffer is a fixed `FB_WIDTH × FB_HEIGHT`, allocated once
    /// in `blank`; `rebuild_machine` never resizes it, so neither does this —
    /// it only refills the RGBA buffer from the restored machine's pixels.
    pub(crate) fn set_machine(&mut self, machine: Option<Oric>) {
        if let Some(machine) = &machine {
            self.serial_card = machine.has_serial_port();
            // The save carries its own ROM, unless an expansion has hidden it.
            let rom: Vec<u8> = (0xC000..=0xFFFF).map(|addr| machine.peek(addr)).collect();
            if let Some(keyboard) = Keyboard::from_rom(&rom) {
                self.keyboard = keyboard;
            }
        }
        self.machine = machine;
        self.update_rgba_framebuffer();
    }

    fn rebuild_machine(&mut self) {
        let Some(bios) = self.bios_bytes.clone() else {
            self.machine = None;
            return;
        };
        let mut machine = Oric::new(bios, self.model);
        if let Some(bytes) = &self.tape_bytes {
            machine.insert_tape(bytes.clone());
        }
        machine.set_serial_card(self.serial_card);
        self.machine = Some(machine);
        self.update_rgba_framebuffer();
    }

    fn update_rgba_framebuffer(&mut self) {
        let Some(machine) = self.machine.as_ref() else {
            self.rgba_framebuffer.fill(0);
            return;
        };
        // ARGB words to RGBA bytes.
        let (rgba, _) = self.rgba_framebuffer.as_chunks_mut::<4>();
        for (&pixel, bytes) in machine.framebuffer().iter().zip(rgba) {
            *bytes = pixel.rotate_left(8).to_be_bytes();
        }
    }
}

impl emu198x_shell::FamilyRuntime for OricRuntime {
    type Model = Model;

    fn variant_ids() -> &'static [&'static str] {
        &Model::VARIANT_IDS
    }

    fn model_from_id(id: &str) -> Option<Model> {
        Model::from_variant_id(id)
    }

    fn variant_id(model: Model) -> &'static str {
        model.variant_id()
    }

    fn profile_for(model: Model) -> MachineProfile {
        profile_for(model)
    }

    fn known_firmware(model: Model) -> &'static [emu198x_shell::KnownFirmware] {
        crate::known_firmware::known_firmware(model)
    }

    fn rom_convention() -> emu198x_shell::RomConvention {
        emu198x_shell::RomConvention {
            env_var: Some("EMU198X_ORIC_ROM_DIR"),
            dirs: &["oric"],
        }
    }

    fn firmware_sources(model: Model) -> Vec<emu198x_shell::FirmwareSource> {
        model.firmware_sources()
    }

    fn from_firmware(model: Model, firmware: &FirmwareSet<'_>) -> Result<Self, MachineError> {
        Self::from_firmware(model, firmware)
    }

    fn native_frame_ticks(&self) -> u64 {
        self.model.frame_ticks()
    }
}

impl OricRuntime {
    fn run_window(
        &mut self,
        target: MachineTime,
        one_frame: bool,
        host: &mut HostIo<'_>,
    ) -> Result<RunResult, MachineError> {
        if self.machine.is_none() {
            return Ok(RunResult::new(self.time, StopReason::WaitingForInput));
        }
        let mut modifier_just_pressed = false;
        for event in host.input_events {
            let Some(machine) = self.machine.as_mut() else {
                break;
            };
            if let InputEvent::Key {
                name,
                pressed: true,
            } = event
                && let Some(cell) = self.keyboard.cell(name)
            {
                if is_modifier(cell) {
                    modifier_just_pressed = true;
                } else if std::mem::take(&mut modifier_just_pressed) {
                    let start = machine.cpu_cycles();
                    while machine.cpu_cycles() - start < MODIFIER_LEAD_CYCLES {
                        machine.step_instruction();
                    }
                    let ticks = machine.cpu_cycles() - start;
                    self.time = self.time.saturating_add(ticks);
                }
            }
            apply_input_event(machine, &self.keyboard, &mut self.controller_cache, event);
        }
        while self.time < target {
            let ticks = self
                .machine
                .as_mut()
                .expect("machine checked above")
                .run_frame();
            self.time = self.time.saturating_add(ticks);
            self.update_rgba_framebuffer();
            host.frame_sink.push_frame(FramePacket {
                signal: None,
                timestamp: self.time,
                format: PixelFormat::Rgba8888,
                width: FB_WIDTH,
                height: FB_HEIGHT,
                palette: None,
                pixels: &self.rgba_framebuffer,
            })?;
            let audio = self
                .machine
                .as_mut()
                .expect("machine checked above")
                .take_audio_buffer();
            host.audio_sink.push_audio(AudioPacket {
                timestamp: self.time,
                sample_rate: AUDIO_SAMPLE_RATE,
                channels: 1,
                samples: &audio,
            })?;
            if one_frame {
                break;
            }
        }
        Ok(RunResult::new(self.time, StopReason::ReachedTarget))
    }
}

impl MachineCore for OricRuntime {
    fn set_machine<Q: emu198x_shell::SessionQueryProvider<Self>>(
        session: &mut emu198x_shell::HeadlessSession<Self, Q>,
        machine: &str,
    ) -> Result<emu198x_shell::VariantSwitched, emu198x_shell::LoaderError> {
        emu198x_shell::swap_variant(session, machine)
    }

    fn profile(&self) -> &MachineProfile {
        &self.profile
    }
    fn time(&self) -> MachineTime {
        self.time
    }
    fn reset(&mut self, _kind: ResetKind) {
        self.rebuild_machine();
        self.time = MachineTime::default();
    }
    fn load_media(&mut self, media: &MediaSet<'_>) -> Result<(), MachineError> {
        for image in &media.images {
            let slot = image.slot.as_ref();
            match image.kind {
                MediaKind::Tape if slot == "tape-1" => {
                    format198x_tangerine_oric_tap::decode(image.bytes).map_err(|reason| {
                        MachineError::InvalidMedia {
                            slot: slot.to_owned(),
                            reason: reason.to_string(),
                        }
                    })?;
                    let bytes = image.bytes.to_vec();
                    if let Some(machine) = self.machine.as_mut() {
                        machine.insert_tape(bytes.clone());
                    }
                    self.tape_bytes = Some(bytes);
                }
                _ => {
                    return Err(MachineError::UnknownMediaSlot {
                        slot: slot.to_owned(),
                    });
                }
            }
        }
        Ok(())
    }
    fn export_media(&self, slot: &str, format: &str) -> Result<Vec<u8>, MachineError> {
        if slot != "tape-1" {
            return Err(MachineError::UnknownMediaSlot {
                slot: slot.to_owned(),
            });
        }
        if format != "tap" {
            return Err(MachineError::InvalidRequest {
                reason: format!("Oric cassette export requires tap, got {format}"),
            });
        }
        let machine = self.machine().ok_or_else(|| MachineError::InvalidRequest {
            reason: "Oric cassette export requires a running machine".into(),
        })?;
        crate::recording::export_tap(machine.tape_recording())
            .map_err(|reason| MachineError::InvalidRequest { reason })
    }

    fn run_frame(&mut self, host: &mut HostIo<'_>) -> Result<RunResult, MachineError> {
        self.run_window(MachineTime::new(u64::MAX), true, host)
    }

    fn run_until(
        &mut self,
        target: MachineTime,
        host: &mut HostIo<'_>,
    ) -> Result<RunResult, MachineError> {
        self.run_window(target, false, host)
    }

    fn snapshot(&self) -> Result<Vec<u8>, MachineError> {
        snapshot::encode(self)
    }
    fn restore(&mut self, bytes: &[u8]) -> Result<(), MachineError> {
        snapshot::decode(self, bytes)
    }
    fn command(&mut self, command: &ControlCommand) -> Result<(), MachineError> {
        Err(MachineError::UnsupportedOperation {
            operation: command.operation_name(),
        })
    }
    /// Six pixels per 1 MHz character, forty characters a line. Sixty-four
    /// cycles at that rate is exactly PAL's 64 µs line, which is the check
    /// that the six is right.
    fn display(&self) -> Option<Display> {
        Display::television_for_region(self.profile().region, PIXEL_CLOCK_HZ, PIXEL_CLOCK_HZ)
    }

    fn capabilities(&self) -> CapabilitySet {
        self.profile.capabilities.clone()
    }
    emu198x_shell::debug_target_hooks!();

    fn keyboard_target(&self) -> Option<&dyn emu198x_shell::KeyboardTarget> {
        self.machine
            .is_some()
            .then_some(&self.keyboard as &dyn emu198x_shell::KeyboardTarget)
    }

    fn watch_target(&self) -> Option<&dyn emu198x_shell::WatchTarget> {
        self.machine
            .is_some()
            .then_some(self as &dyn emu198x_shell::WatchTarget)
    }
    fn watch_target_mut(&mut self) -> Option<&mut dyn emu198x_shell::WatchTarget> {
        if self.machine.is_some() {
            Some(self as &mut dyn emu198x_shell::WatchTarget)
        } else {
            None
        }
    }
}

emu198x_shell::impl_6502_debug_primitives!(OricRuntime);

// AY register-write watch. The Oric has no memory-write watch, so only the AY
// surface is implemented; the shared `watch_ay_*` tools drive it.
impl emu198x_shell::WatchTarget for OricRuntime {
    fn supports_ay_watch(&self) -> bool {
        true
    }

    fn start_ay_watch(&mut self) -> Result<u32, emu198x_shell::WatchError> {
        match self.machine.as_mut() {
            Some(m) => Ok(m.start_ay_write_watch()),
            None => Err(emu198x_shell::WatchError::Unsupported),
        }
    }

    fn clear_ay_watch(&mut self) -> (bool, u32) {
        let Some(m) = self.machine.as_mut() else {
            return (false, 0);
        };
        let captured = m.ay_write_watch_records().map_or(0, |r| r.len() as u32);
        let had_watch = m.ay_write_watch_records().is_some();
        m.stop_ay_write_watch();
        (had_watch, captured)
    }

    fn ay_watch_records(&self) -> Option<Vec<emu198x_shell::WatchAyRecord>> {
        self.machine
            .as_ref()?
            .ay_write_watch_records()
            .map(|records| {
                records
                    .iter()
                    .map(|r| emu198x_shell::WatchAyRecord {
                        pc: u32::from(r.pc),
                        register: r.register,
                        value: r.value,
                    })
                    .collect()
            })
    }
}
