//! Convert a completed Oric ROM recording to the ordinary TAP representation.

use emu198x_machine_oric_atmos::{TapeRecording, TapeRun};
use format198x_tangerine_oric_tap::{decode, encode};

const SHORT: u64 = 210;
const LONG: u64 = 418;

#[derive(Clone, Copy)]
enum Speed {
    Fast,
    Slow,
}

impl Speed {
    fn bit(self, remaining: &mut &[u64]) -> Option<bool> {
        let mark = *remaining.first()? == SHORT;
        let expected: &[u64] = match (self, mark) {
            (Self::Fast, true) => &[SHORT; 2],
            (Self::Fast, false) => &[LONG, SHORT],
            (Self::Slow, true) => &[SHORT; 16],
            (Self::Slow, false) => &[LONG; 8],
        };
        *remaining = remaining.strip_prefix(expected)?;
        Some(mark)
    }

    fn byte(self, remaining: &mut &[u64]) -> Option<u8> {
        if self.bit(remaining)? {
            return None;
        }
        let mut byte = 0;
        for shift in 0..8 {
            byte |= u8::from(self.bit(remaining)?) << shift;
        }
        let odd = byte.count_ones() % 2 == 1;
        if self.bit(remaining)? == odd {
            return None;
        }
        for _ in 0..3 {
            if !self.bit(remaining)? {
                return None;
            }
        }
        Some(byte)
    }
}

fn decode_frames(mut pulses: &[u64]) -> Option<Vec<u8>> {
    // Both modes start each byte with a space. A fast space changes from
    // long to short after one interval. A slow space has eight long intervals.
    let first_start = pulses.iter().position(|&cycles| cycles != SHORT)?;
    let speed = if pulses.get(first_start + 1) == Some(&LONG) {
        Speed::Slow
    } else {
        Speed::Fast
    };
    let mut bytes = Vec::new();
    while let Some(start) = pulses.iter().position(|&cycles| cycles != SHORT) {
        // Ignore idle marks between framed bytes, including the header gap.
        pulses = &pulses[start..];
        bytes.push(speed.byte(&mut pulses)?);
    }
    Some(bytes)
}

fn intervals(runs: &[TapeRun]) -> Option<Vec<u64>> {
    // Only the intervals between two edges are full pulses. A change to/from
    // an undriven pin is not a tape edge and cannot form an ordinary frame.
    if runs.iter().any(|run| run.level().is_none()) {
        return None;
    }
    let complete = runs.get(1..runs.len().checked_sub(1)?)?;
    Some(complete.iter().map(|run| run.cycles()).collect())
}

pub(crate) fn export_tap(recording: &TapeRecording) -> Result<Vec<u8>, String> {
    if !recording.active().is_empty() {
        return Err("cassette motor is still running".into());
    }
    if recording.completed().is_empty() {
        return Err("no cassette recording is available".into());
    }
    let mut files = Vec::new();
    for (index, window) in recording.completed().iter().enumerate() {
        let fail = |reason: &str| format!("cassette recording {}: {reason}", index + 1);
        let bytes = intervals(window)
            .and_then(|pulses| decode_frames(&pulses))
            .ok_or_else(|| fail("signal does not have supported Oric ROM framing"))?;
        let decoded = decode(&bytes).map_err(|reason| fail(&reason.to_string()))?;
        if decoded.iter().any(|file| file.kind().is_none()) {
            return Err(fail("unsupported Oric TAP file type"));
        }
        files.extend(decoded);
    }
    encode(&files).map_err(|reason| reason.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framed_bytes_require_parity_and_stop_bits_in_both_modes() {
        for (space, mark) in [
            ([LONG, SHORT].as_slice(), &[SHORT; 2][..]),
            (&[LONG; 8], &[SHORT; 16]),
        ] {
            // $01 has odd parity already. Its parity bit is zero.
            let mut frame = [space, mark].concat();
            frame.extend(space.repeat(8));
            frame.extend(mark.repeat(3));
            assert_eq!(decode_frames(&frame), Some(vec![1]));
            assert_eq!(decode_frames(&frame[..frame.len() - 1]), None);
            frame[space.len() + mark.len()] = 15;
            assert_eq!(decode_frames(&frame), None);

            let mut invalid_parity = [space, mark].concat();
            invalid_parity.extend(space.repeat(7));
            invalid_parity.extend(mark.repeat(4));
            assert_eq!(decode_frames(&invalid_parity), None);
        }
        assert_eq!(decode_frames(&[SHORT; 40]), None);
    }
}
