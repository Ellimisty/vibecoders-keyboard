use std::mem::size_of;

use windows::Win32::Foundation::GetLastError;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_RETURN, VK_TAB,
};

const INPUT_CHUNK_LEN: usize = 128;

pub fn inject_text(text: &str) -> Result<(), String> {
    let inputs = build_input_events(text);
    for chunk in inputs.chunks(INPUT_CHUNK_LEN) {
        let expected = chunk.len();
        let sent = unsafe { SendInput(chunk, size_of::<INPUT>() as i32) } as usize;
        if sent != expected {
            let last_error = unsafe { GetLastError() }.0;
            return Err(format!(
                "SendInput injected {sent}/{expected} events; Win32 last error {last_error}"
            ));
        }
    }
    Ok(())
}

pub fn build_input_events(text: &str) -> Vec<INPUT> {
    let mut events = Vec::with_capacity(text.len().saturating_mul(2));
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                push_virtual_key(&mut events, VK_RETURN);
            }
            '\n' => push_virtual_key(&mut events, VK_RETURN),
            '\t' => push_virtual_key(&mut events, VK_TAB),
            _ => {
                let mut encoded = [0u16; 2];
                for unit in ch.encode_utf16(&mut encoded) {
                    push_unicode_unit(&mut events, *unit);
                }
            }
        }
    }

    events
}

fn push_unicode_unit(events: &mut Vec<INPUT>, unit: u16) {
    events.push(keyboard_input(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
    events.push(keyboard_input(
        VIRTUAL_KEY(0),
        unit,
        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
    ));
}

fn push_virtual_key(events: &mut Vec<INPUT>, key: VIRTUAL_KEY) {
    events.push(keyboard_input(key, 0, KEYBD_EVENT_FLAGS(0)));
    events.push(keyboard_input(key, 0, KEYEVENTF_KEYUP));
}

fn keyboard_input(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyboard_event(input: &INPUT) -> KEYBDINPUT {
        unsafe { input.Anonymous.ki }
    }

    #[test]
    fn builds_keydown_and_keyup_for_plain_text() {
        let events = build_input_events("A");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].r#type, INPUT_KEYBOARD);
        assert_eq!(keyboard_event(&events[0]).wScan, 'A' as u16);
        assert_eq!(keyboard_event(&events[0]).dwFlags, KEYEVENTF_UNICODE);
        assert_eq!(
            keyboard_event(&events[1]).dwFlags,
            KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
        );
    }

    #[test]
    fn normalizes_crlf_to_one_enter_keypress() {
        let events = build_input_events("a\r\nb\nc");
        let enter_count = events
            .iter()
            .map(keyboard_event)
            .filter(|event| event.wVk == VK_RETURN && event.dwFlags == KEYBD_EVENT_FLAGS(0))
            .count();
        assert_eq!(enter_count, 2);
    }

    #[test]
    fn emits_utf16_surrogate_pairs_in_order() {
        let events = build_input_events("😀");
        assert_eq!(events.len(), 4);
        let units: Vec<u16> = events
            .iter()
            .map(|event| keyboard_event(event).wScan)
            .collect();
        assert_eq!(units, vec![0xD83D, 0xD83D, 0xDE00, 0xDE00]);
    }
}
