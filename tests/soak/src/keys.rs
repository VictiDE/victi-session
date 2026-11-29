//! Linux input codes the soak presses.

pub const ESC: u32 = 1;
pub const MINUS: u32 = 12;
pub const EQUAL: u32 = 13;
pub const BACKSPACE: u32 = 14;
pub const TAB: u32 = 15;
pub const Q: u32 = 16;
pub const LEFTBRACE: u32 = 26;
pub const RIGHTBRACE: u32 = 27;
pub const ENTER: u32 = 28;
pub const LEFTCTRL: u32 = 29;
pub const D: u32 = 32;
pub const F: u32 = 33;
pub const L: u32 = 38;
pub const LEFTSHIFT: u32 = 42;
pub const B: u32 = 48;
pub const N: u32 = 49;
pub const M: u32 = 50;
pub const DOT: u32 = 52;
pub const LEFTALT: u32 = 56;
pub const SPACE: u32 = 57;
pub const UP: u32 = 103;
pub const PAGEUP: u32 = 104;
pub const LEFT: u32 = 105;
pub const RIGHT: u32 = 106;
pub const DOWN: u32 = 108;
pub const PAGEDOWN: u32 = 109;
pub const LEFTMETA: u32 = 125;

pub const BTN_LEFT: u32 = 0x110;
pub const BTN_RIGHT: u32 = 0x111;

/// The key for a digit 1..9.
pub fn digit(n: u32) -> u32 {
    assert!((1..=9).contains(&n));
    n + 1
}

/// The key of a character on a US keyboard, and whether Shift is needed.
pub fn char_code(c: char) -> Option<(u32, bool)> {
    const ROWS: [(&str, u32); 3] = [("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)];
    let lower = c.to_ascii_lowercase();
    if let Some(code) = ROWS
        .iter()
        .find_map(|(row, first)| row.find(lower).map(|i| first + i as u32))
    {
        return Some((code, c.is_ascii_uppercase()));
    }
    match c {
        '1'..='9' => Some((c as u32 - '0' as u32 + 1, false)),
        '0' => Some((11, false)),
        ' ' => Some((SPACE, false)),
        '-' => Some((MINUS, false)),
        '.' => Some((DOT, false)),
        _ => None,
    }
}

/// Every modifier, for letting go of them all after a failed step.
pub const MODIFIERS: [u32; 7] = [LEFTMETA, LEFTALT, LEFTSHIFT, LEFTCTRL, 54, 97, 100];
