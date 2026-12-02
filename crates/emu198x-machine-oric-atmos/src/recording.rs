//! Timed cassette output at the VIA pins. Disk and tape formats belong to the runtime.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Signal {
    Undriven,
    Low,
    High,
}

/// An uninterrupted PB7 level sampled with the cassette motor on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TapeRun {
    signal: Signal,
    cycles: u64,
}

impl TapeRun {
    /// The driven level, or `None` while the VIA pin is configured as an input.
    #[must_use]
    pub fn level(self) -> Option<bool> {
        match self.signal {
            Signal::Undriven => None,
            Signal::Low => Some(false),
            Signal::High => Some(true),
        }
    }

    /// Duration measured in machine CPU cycles.
    #[must_use]
    pub fn cycles(self) -> u64 {
        self.cycles
    }
}

/// Cassette recording state. Runs in distinct motor windows are never joined.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TapeRecording {
    active: Vec<TapeRun>,
    completed: Vec<Vec<TapeRun>>,
}

impl TapeRecording {
    /// The current motor window, including the partially elapsed last run.
    #[must_use]
    pub fn active(&self) -> &[TapeRun] {
        &self.active
    }

    /// Completed motor windows that contained a change on PB7.
    #[must_use]
    pub fn completed(&self) -> &[Vec<TapeRun>] {
        &self.completed
    }

    pub(crate) fn sample(&mut self, motor: bool, pb7: Option<bool>) {
        if !motor {
            if self.active.len() > 1 {
                self.completed.push(std::mem::take(&mut self.active));
            } else {
                // CLOAD and other relay-only operations can leave PB7 idle.
                self.active.clear();
            }
            return;
        }
        let signal = match pb7 {
            Some(false) => Signal::Low,
            Some(true) => Signal::High,
            None => Signal::Undriven,
        };
        if let Some(run) = self.active.last_mut()
            && run.signal == signal
        {
            run.cycles = run.cycles.saturating_add(1);
        } else {
            self.active.push(TapeRun { signal, cycles: 1 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motor_windows_preserve_direction_and_partial_runs() {
        let mut recording = TapeRecording::default();
        recording.sample(false, Some(true));
        recording.sample(true, Some(false));
        recording.sample(true, Some(false));
        recording.sample(true, None);
        recording.sample(true, Some(true));
        assert_eq!(recording.active()[2].cycles(), 1);
        recording.sample(false, Some(false));
        recording.sample(true, None);
        recording.sample(false, Some(true));
        recording.sample(true, Some(true));
        assert_eq!(recording.completed().len(), 1);
        let runs: Vec<_> = recording.completed()[0]
            .iter()
            .map(|run| (run.level(), run.cycles()))
            .collect();
        assert_eq!(runs, [(Some(false), 2), (None, 1), (Some(true), 1)]);
        assert_eq!(recording.active()[0].level(), Some(true));
    }
}
