//! What the shell sends to the system to carry out an engine [`Action`].

use klavko_core::Action;

/// One step of carrying out an action, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Press Backspace this many times.
    Backspace(usize),
    /// Type text as Unicode key events (`KEYEVENTF_UNICODE`), one UTF-16 unit each.
    Type(Vec<u16>),
    /// Press Enter (a typed `\n`) or Tab (`\t`): as Unicode characters
    /// many apps would not treat them as those keys.
    Enter,
    Tab,
    /// Switch the active window to this layout id.
    SwitchLayout(String),
    /// Turn Caps Lock off.
    CapsLockOff,
}

/// The steps for an action: Caps Lock first (so the typed text is not affected),
/// then delete, type, and switch the layout last.
pub fn steps(action: &Action) -> Vec<Step> {
    let mut out = Vec::new();
    if action.caps_lock_off {
        out.push(Step::CapsLockOff);
    }
    if action.delete > 0 {
        out.push(Step::Backspace(action.delete));
    }
    let mut run = String::new();
    for c in action.insert.chars() {
        let key = match c {
            '\n' => Step::Enter,
            '\t' => Step::Tab,
            _ => {
                run.push(c);
                continue;
            }
        };
        if !run.is_empty() {
            out.push(Step::Type(run.encode_utf16().collect()));
            run.clear();
        }
        out.push(key);
    }
    if !run.is_empty() {
        out.push(Step::Type(run.encode_utf16().collect()));
    }
    if let Some(id) = &action.switch_to {
        out.push(Step::SwitchLayout(id.clone()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use klavko_core::ActionKind;

    fn action(delete: usize, insert: &str) -> Action {
        Action {
            kind: ActionKind::AutoConvert,
            consume_key: true,
            delete,
            insert: insert.into(),
            switch_to: Some("uk".into()),
            caps_lock_off: false,
            learned_exception: None,
        }
    }

    #[test]
    fn order_of_steps() {
        let mut a = action(6, "привіт ");
        a.caps_lock_off = true;
        assert_eq!(
            steps(&a),
            vec![
                Step::CapsLockOff,
                Step::Backspace(6),
                Step::Type("привіт ".encode_utf16().collect()),
                Step::SwitchLayout("uk".into()),
            ]
        );
    }

    #[test]
    fn enter_and_tab_are_keys() {
        let s = steps(&action(3, "ok\n"));
        assert_eq!(s[1], Step::Type("ok".encode_utf16().collect()));
        assert_eq!(s[2], Step::Enter);
        let s = steps(&action(0, "\ta"));
        assert_eq!(s[0], Step::Tab);
    }

    #[test]
    fn surrogate_pairs() {
        let s = steps(&action(0, "😀"));
        assert_eq!(s[0], Step::Type(vec![0xD83D, 0xDE00]));
    }
}
