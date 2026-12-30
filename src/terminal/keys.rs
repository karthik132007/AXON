use super::*;
pub fn paste(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace(['\x1b', '\x03'], "").replace("\r\n", "\n");
    if bracketed {
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.replace('\n', "\r").into_bytes()
    }
}
pub fn encode(k: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    let m = k.modifiers;
    #[cfg(target_os = "macos")]
    if m.platform {
        return None;
    }
    let key = k.key.as_str();
    let modifier = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    let special = match key {
        "up" => "A",
        "down" => "B",
        "right" => "C",
        "left" => "D",
        "home" => "H",
        "end" => "F",
        "f1" => "P",
        "f2" => "Q",
        "f3" => "R",
        "f4" => "S",
        _ => "",
    };
    if !special.is_empty() {
        return Some(
            if modifier != 1 {
                format!("\x1b[1;{modifier}{special}")
            } else if mode.contains(TermMode::APP_CURSOR) || key.starts_with('f') {
                format!("\x1bO{special}")
            } else {
                format!("\x1b[{special}")
            }
            .into_bytes(),
        );
    }
    let number = match key {
        "insert" => 2,
        "delete" => 3,
        "pageup" => 5,
        "pagedown" => 6,
        "f5" => 15,
        "f6" => 17,
        "f7" => 18,
        "f8" => 19,
        "f9" => 20,
        "f10" => 21,
        "f11" => 23,
        "f12" => 24,
        _ => 0,
    };
    if number != 0 {
        return Some(
            if modifier == 1 {
                format!("\x1b[{number}~")
            } else {
                format!("\x1b[{number};{modifier}~")
            }
            .into_bytes(),
        );
    }
    let mut out = if m.alt { vec![27] } else { vec![] };
    match key {
        "enter" => out.push(13),
        "escape" => out.push(27),
        "backspace" => out.push(if m.control { 8 } else { 127 }),
        "tab" if m.shift => out.extend(b"\x1b[Z"),
        "tab" => out.push(9),
        "space" => out.push(if m.control { 0 } else { 32 }),
        _ if m.control && key.len() == 1 => {
            let code = key.as_bytes()[0].to_ascii_uppercase();
            out.push(match code {
                b'@'..=b'_' => code & 31,
                b'2' => 0,
                b'3'..=b'7' => code - 24,
                b'8' | b'?' => 127,
                b'/' => 31,
                _ => return None,
            });
        }
        _ if m.control => return None,
        _ => {
            if let Some(ch) = &k.key_char {
                out.extend(ch.as_bytes())
            } else if key.chars().count() == 1 {
                if m.shift {
                    out.extend(key.to_uppercase().as_bytes())
                } else {
                    out.extend(key.as_bytes())
                }
            } else {
                return None;
            }
        }
    }
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::{Keystroke, TermMode, encode, paste};
    #[cfg(target_os = "macos")]
    #[test]
    fn command_shortcuts_never_type_into_the_shell() {
        for key in ["cmd-c", "cmd-v", "cmd-s"] {
            assert_eq!(
                encode(&Keystroke::parse(key).unwrap(), TermMode::NONE),
                None
            );
        }
    }

    #[test]
    fn shell_interactions() {
        for (k, expected) in [
            ("ctrl-c", "\x03"),
            ("ctrl-d", "\x04"),
            ("up", "\x1b[A"),
            ("ctrl-left", "\x1b[1;5D"),
            ("alt-b", "\x1bb"),
            ("tab", "\t"),
        ] {
            assert_eq!(
                encode(&Keystroke::parse(k).unwrap(), TermMode::NONE).unwrap(),
                expected.as_bytes()
            )
        }
        assert_eq!(
            encode(&Keystroke::parse("up").unwrap(), TermMode::APP_CURSOR).unwrap(),
            b"\x1bOA"
        );
        assert_eq!(paste("a\r\nb\x1b", true), b"\x1b[200~a\nb\x1b[201~");
    }
}
