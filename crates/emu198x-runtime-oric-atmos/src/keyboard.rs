//! What each key types, read from the fitted ROM.
//!
//! The ROM turns a matrix cell into a character with two tables of 64 bytes,
//! plain then shifted, indexed by `row * 8 + column`. The listing in LINSAC's
//! *The Oric-1 Companion* reads BASIC 1.0's at `$FF70`. BASIC 1.1 keeps its
//! own at `$FF78`, and the ROMs sold for other keyboards fill them
//! differently: the UK BASIC 1.1 has `"` on shift-2 and `@` on
//! shift-apostrophe, where the standard ROMs have them the other way round.
//! So the table comes from the ROM itself, found by its control keys.

use emu198x_shell::{KeyTiming, KeyboardTarget, STANDARD_KEY_TIMING};

const CELLS: usize = 64;

/// The keys every table agrees on: space, the cursor keys, ESC, DEL and
/// RETURN. Together they find the table in a ROM.
const LANDMARKS: [(usize, u8); 8] = [
    (4, b' '),
    (28, 0x0B),
    (41, 0x1B),
    (44, 0x08),
    (45, 0x7F),
    (47, 0x0D),
    (52, 0x0A),
    (60, 0x09),
];

/// BASIC 1.0 and the standard BASIC 1.1 hold this same table. It serves a ROM
/// with no table of its own. Bit 7 marks a letter, which follows CAPS LOCK.
const STANDARD: [u8; 2 * CELLS] = *b"\
7\xEA\xED\xEB \xF5\xF98\
\xEE\xF469,\xE9\xE8\xEC\
5\xF2\xE2;.\xEF\xE70\
\xF6\xE64-\x0B\xF0\xE5/\
\0\0\0\0\0\0\0\0\
1\x1B\xFA\0\x08\x7F\xE1\r\
\xF8\xF12\\\n]\xF3\0\
3\xE4\xE3'\t[\xF7=\
&JMK UY*\
NT^(<IHL\
%RB:>OG)\
VF$_\x0BPE?\
\0\0\0\0\0\0\0\0\
!\x1BZ\0\x08\x7FA\r\
XQ@|\n}S\0\
#DC\"\t{W+";

/// Each character key's name and cell. Row 4 is the modifiers, so a table's
/// entries there are not keys.
///
/// The cell (3,5) has no key on a standard Oric, and its ROMs give it no
/// character. The UK ROM has `\` there and `#` at (3,6), the standard `\`
/// key, so [`Keyboard::cell`] reads those two names from the table. The name
/// here is the one that always means the cell.
const KEYS: [(&str, usize, u8); 48] = [
    ("a", 6, 5),
    ("b", 2, 2),
    ("c", 2, 7),
    ("d", 1, 7),
    ("e", 6, 3),
    ("f", 1, 3),
    ("g", 6, 2),
    ("h", 6, 1),
    ("i", 5, 1),
    ("j", 1, 0),
    ("k", 3, 0),
    ("l", 7, 1),
    ("m", 2, 0),
    ("n", 0, 1),
    ("o", 5, 2),
    ("p", 5, 3),
    ("q", 1, 6),
    ("r", 1, 2),
    ("s", 6, 6),
    ("t", 1, 1),
    ("u", 5, 0),
    ("v", 0, 3),
    ("w", 6, 7),
    ("x", 0, 6),
    ("y", 6, 0),
    ("z", 2, 5),
    ("0", 7, 2),
    ("1", 0, 5),
    ("2", 2, 6),
    ("3", 0, 7),
    ("4", 2, 3),
    ("5", 0, 2),
    ("6", 2, 1),
    ("7", 0, 0),
    ("8", 7, 0),
    ("9", 3, 1),
    (",", 4, 1),
    (".", 4, 2),
    (";", 3, 2),
    ("-", 3, 3),
    ("'", 3, 7),
    ("/", 7, 3),
    ("=", 7, 7),
    ("[", 5, 7),
    ("]", 5, 6),
    ("space", 4, 0),
    (BY_RETURN, 3, 6),
    (BY_SHIFT, 3, 5),
];

const BY_RETURN: &str = "key-3-6";
const BY_SHIFT: &str = "key-3-5";

fn index(col: usize, row: u8) -> usize {
    usize::from(row) * 8 + col
}

/// Whether a cell is SHIFT or CTRL: row 4 holds nothing else.
pub(crate) fn is_modifier((_, row): (usize, u8)) -> bool {
    row == 4
}

/// What the fitted ROM makes of the matrix.
pub(crate) struct Keyboard {
    table: [u8; 2 * CELLS],
}

impl Default for Keyboard {
    fn default() -> Self {
        Self { table: STANDARD }
    }
}

impl Keyboard {
    /// Read the table out of a ROM image, or `None` if it holds none.
    pub(crate) fn from_rom(rom: &[u8]) -> Option<Self> {
        rom.array_windows().find_map(|table: &[u8; 2 * CELLS]| {
            LANDMARKS
                .iter()
                .all(|&(at, code)| table[at] == code && table[at + CELLS] == code)
                .then_some(Self { table: *table })
        })
    }

    /// The `(column, row)` a key name presses.
    pub(crate) fn cell(&self, name: &str) -> Option<(usize, u8)> {
        let name = name.to_ascii_lowercase();
        let name = match name.as_str() {
            " " => "space",
            "comma" => ",",
            "period" | "stop" => ".",
            // `:` is shift-`;`, a legend and not a key, so it has no name.
            "semicolon" => ";",
            "minus" => "-",
            "quote" | "apostrophe" => "'",
            "slash" => "/",
            "equals" | "equal" => "=",
            "leftbracket" | "openbracket" => "[",
            "rightbracket" | "closebracket" => "]",
            // The standard key, unless this ROM has `\` on the other one.
            "\\" | "backslash" if self.table[index(3, 5)] == b'\\' => BY_SHIFT,
            "\\" | "backslash" => BY_RETURN,
            // Shift-3 on the standard ROMs, so no key of theirs is called this.
            "#" | "hash" if self.table[index(3, 6)] == b'#' => BY_RETURN,
            name => name,
        };
        if let Some(&(_, col, row)) = KEYS.iter().find(|(key, _, _)| *key == name) {
            return Some((col, row));
        }
        Some(match name {
            "return" | "enter" => (7, 5),
            "shift" | "lshift" => (4, 4),
            "rshift" => (7, 4),
            "ctrl" | "control" => (2, 4),
            "delete" | "del" | "backspace" | "bs" => (5, 5),
            "left" | "arrowleft" => (4, 5),
            "right" | "arrowright" => (4, 7),
            "up" | "arrowup" => (4, 3),
            "down" | "arrowdown" => (4, 6),
            _ => return None,
        })
    }
}

/// The code the Oric gives a character, or `None` if it has none. From *The
/// Oric Atmos Handbook* (1984), Appendix 4, p. 230, which has `£`, `©` and a
/// chequered block where ASCII has `_`, `` ` `` and `~`.
fn oric_code(ch: char) -> Option<u8> {
    match ch {
        '£' => Some(95),
        '©' => Some(96),
        '_' | '`' | '~' => None,
        // A letter takes its bare key and comes out in the case CAPS LOCK sets.
        ' '..='~' => Some(ch.to_ascii_uppercase() as u8),
        _ => None,
    }
}

impl KeyboardTarget for Keyboard {
    fn key_name_is_valid(&self, name: &str) -> bool {
        self.cell(name).is_some()
    }

    fn key_names_hint(&self) -> &'static str {
        "A-Z, 0-9, Space, Enter (plus this machine's other named keys)"
    }

    fn keys_for_char(&self, ch: char) -> Option<Vec<String>> {
        if matches!(ch, '\n' | '\r') {
            return Some(vec!["enter".to_owned()]);
        }
        let code = oric_code(ch)?;
        let (plain, shifted) = self.table.split_at(CELLS);
        let key = |table: &[u8]| {
            KEYS.iter()
                .find(|&&(_, col, row)| {
                    (table[index(col, row)] & 0x7F).to_ascii_uppercase() == code
                })
                .map(|(name, _, _)| (*name).to_owned())
        };
        if let Some(name) = key(plain) {
            return Some(vec![name]);
        }
        Some(vec!["shift".to_owned(), key(shifted)?])
    }

    fn key_timing(&self) -> KeyTiming {
        STANDARD_KEY_TIMING
    }
}

/// A ROM holding `table` where BASIC 1.1 keeps it.
#[cfg(test)]
fn rom(table: &[u8; 2 * CELLS]) -> Vec<u8> {
    let mut rom = vec![0xEA; 0x4000];
    rom[0x3F78..0x3FF8].copy_from_slice(table);
    rom
}

/// A ROM with the UK BASIC 1.1's keys.
#[cfg(test)]
pub(crate) fn uk_rom() -> Vec<u8> {
    let mut table = STANDARD;
    for (col, row, plain, shifted) in [
        (2, 6, b'2', b'"'),
        (0, 7, b'3', b'_'),
        (3, 7, b'\'', b'@'),
        (3, 6, b'#', b'~'),
        (3, 5, b'\\', b'|'),
    ] {
        table[index(col, row)] = plain;
        table[index(col, row) + CELLS] = shifted;
    }
    rom(&table)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uk() -> Keyboard {
        Keyboard::from_rom(&uk_rom()).expect("the table is in the ROM")
    }

    fn typed(keyboard: &Keyboard, ch: char) -> Option<Vec<(usize, u8)>> {
        keyboard.keys_for_char(ch).map(|names| {
            names
                .iter()
                .map(|name| keyboard.cell(name).expect("every name it gives is a key"))
                .collect()
        })
    }

    const SHIFT: (usize, u8) = (4, 4);

    #[test]
    fn maps_ground_truthed_cells() {
        // Verified by typing HELLO against the real Oric ROM.
        let keyboard = Keyboard::default();
        assert_eq!(keyboard.cell("h"), Some((6, 1)));
        assert_eq!(keyboard.cell("e"), Some((6, 3)));
        assert_eq!(keyboard.cell("l"), Some((7, 1)));
        assert_eq!(keyboard.cell("o"), Some((5, 2)));
        assert_eq!(keyboard.cell("return"), Some((7, 5)));
        assert_eq!(keyboard.cell("SPACE"), Some((4, 0))); // case-insensitive
        assert_eq!(keyboard.cell("f1"), None);
    }

    /// `:` used to share the `;` cell, so asking for a colon typed a
    /// semicolon. It is shift-`;`, a legend and not a key.
    #[test]
    fn colon_is_not_a_bare_keycap() {
        let keyboard = Keyboard::default();
        assert_eq!(keyboard.cell(";"), Some((3, 2)));
        assert_eq!(keyboard.cell(":"), None);
        assert_eq!(keyboard.cell("colon"), None);
    }

    /// The standard keyboard has `\` at (3,6) and no `#` key. The UK ROM has
    /// `#` there and puts `\` on a key of its own.
    #[test]
    fn backslash_and_hash_follow_the_rom() {
        for name in ["\\", "backslash"] {
            assert_eq!(Keyboard::default().cell(name), Some((3, 6)));
            assert_eq!(uk().cell(name), Some((3, 5)));
        }
        for name in ["#", "hash"] {
            assert_eq!(Keyboard::default().cell(name), None);
            assert_eq!(uk().cell(name), Some((3, 6)));
        }
    }

    #[test]
    fn the_rom_decides_where_the_moved_symbols_are() {
        let standard = Keyboard::from_rom(&rom(&STANDARD)).expect("table");
        for (ch, standard_cell, uk_cell) in [
            ('"', (3, 7), (2, 6)),
            ('@', (2, 6), (3, 7)),
            ('|', (3, 6), (3, 5)),
        ] {
            assert_eq!(typed(&standard, ch), Some(vec![SHIFT, standard_cell]));
            assert_eq!(typed(&uk(), ch), Some(vec![SHIFT, uk_cell]));
        }
        assert_eq!(typed(&standard, '#'), Some(vec![SHIFT, (0, 7)]));
        assert_eq!(typed(&uk(), '#'), Some(vec![(3, 6)]));
    }

    /// Every character the machine has a key for, and a refusal for the rest.
    #[test]
    fn the_standard_keyboard_types_all_but_three_ascii_characters() {
        let keyboard = Keyboard::default();
        let refused: String = (' '..='~')
            .filter(|&ch| typed(&keyboard, ch).is_none())
            .collect();
        assert_eq!(refused, "_`~");
        assert_eq!(typed(&keyboard, '£'), Some(vec![SHIFT, (3, 3)]));
        assert_eq!(typed(&keyboard, '©'), None, "no key has it");
        assert_eq!(typed(&keyboard, 'é'), None);
        assert_eq!(typed(&keyboard, '\n'), Some(vec![(7, 5)]));
    }

    #[test]
    fn a_rom_without_a_table_leaves_the_standard_one() {
        assert!(Keyboard::from_rom(&[0; 0x4000]).is_none());
        assert!(Keyboard::from_rom(&[]).is_none());
    }
}
