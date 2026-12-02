import Carbon

/// macOS virtual key codes.
enum VK {
    static let returnKey: Int64 = 36
    static let tab: Int64 = 48
    static let space: Int64 = 49
    static let delete: Int64 = 51 // Backspace
    static let escape: Int64 = 53
    static let keypadEnter: Int64 = 76
    static let forwardDelete: Int64 = 117
    static let c: CGKeyCode = 8
    static let v: CGKeyCode = 9

    /// Keys that move the cursor: the engine must forget the current word.
    static let navigation: Set<Int64> = [53, 115, 116, 117, 119, 121, 123, 124, 125, 126]
}

/// Character keys: macOS virtual key code → W3C `KeyboardEvent.code`.
let characterKeyCodes: [(CGKeyCode, String)] = [
    (50, "Backquote"), (18, "Digit1"), (19, "Digit2"), (20, "Digit3"), (21, "Digit4"),
    (23, "Digit5"), (22, "Digit6"), (26, "Digit7"), (28, "Digit8"), (25, "Digit9"),
    (29, "Digit0"), (27, "Minus"), (24, "Equal"),
    (12, "KeyQ"), (13, "KeyW"), (14, "KeyE"), (15, "KeyR"), (17, "KeyT"), (16, "KeyY"),
    (32, "KeyU"), (34, "KeyI"), (31, "KeyO"), (35, "KeyP"), (33, "BracketLeft"),
    (30, "BracketRight"), (42, "Backslash"),
    (0, "KeyA"), (1, "KeyS"), (2, "KeyD"), (3, "KeyF"), (5, "KeyG"), (4, "KeyH"),
    (38, "KeyJ"), (40, "KeyK"), (37, "KeyL"), (41, "Semicolon"), (39, "Quote"),
    (6, "KeyZ"), (7, "KeyX"), (8, "KeyC"), (9, "KeyV"), (11, "KeyB"), (45, "KeyN"),
    (46, "KeyM"), (43, "Comma"), (47, "Period"), (44, "Slash"),
    (10, "IntlBackslash"),
]
