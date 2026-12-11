# Privacy Policy — Klavko

_Last updated: 2026-12-11_

Klavko is a keyboard layout switcher. To detect words typed in the wrong layout it must
observe your keystrokes. This document states exactly what happens with that data.

## Summary

**Klavko does not collect, store, transmit or sell any personal data.**

## Details

- **Keystrokes** are processed in memory, only to recognise the word currently being typed.
  The buffer holds at most the current word (and the last correction, so it can be undone)
  and is cleared when you click, switch apps or finish typing. Typed text is never logged
  or written to disk.
- **Password fields** are ignored. When macOS reports a secure input field, Klavko does not receive
  keystrokes at all. On Windows, Klavko checks whether the focused field is a password field
  (the Win32 password style and the UI Automation "is password" property) and ignores keystrokes there.
- **Clipboard** is read when you use a clipboard feature (converting a selection, paste as plain text)
  and, while *Clipboard → Keep History* is on (the default), whenever you copy text, to keep the
  last 20 copied texts. This history is kept in memory only and is lost when Klavko quits. It skips
  items that password managers mark as concealed or transient, and nothing is recorded while Klavko
  is paused or in an app where it is disabled. Turning history off clears it.
- **Settings** (enabled languages, hotkeys, your exception list, excluded apps, snippets) are
  stored locally in `~/Library/Application Support/Klavko/` on macOS and in `%APPDATA%\Klavko\`
  on Windows. Delete this folder to remove them. *Start with Windows* adds one value, `Klavko`,
  under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`; turning it off removes it.
- **Network**: Klavko makes no network connections on its own. No analytics, telemetry, crash
  reporting or advertising. Two things happen only when you ask:
  - **Updates**: when you click *Check for Updates…*, or once a day if you turn on *Check for updates
    automatically* in Settings (off by default), Klavko asks GitHub for the latest release: on macOS
    it reads `github.com/DmytroSolianyk/klavko/releases/latest/download/appcast.xml` (Sparkle), on
    Windows the release list of the same repository (Velopack, or the public GitHub API for a copy
    run from the zip). GitHub sees your IP address and the request; nothing about you or your typing
    is sent. If you accept a newer version, Klavko downloads it from that GitHub release, checks its
    signature and installs it.
  - The "search / translate selection" hotkeys open your default browser with the selected text.
- **Third parties**: none. No data is shared with anyone.

## Permissions

| macOS permission | Used for |
|---|---|
| Input Monitoring | Observing key presses to detect the wrong layout |
| Accessibility | Retyping the corrected word, reading the selection, switching layout, finding where the text cursor is (its position only, to place the layout indicator and the clipboard menu) |

You can revoke both at any time in *System Settings → Privacy & Security*.

On Windows no permission prompt exists: Klavko uses a low-level keyboard hook (to see key presses),
`SendInput` (to retype a word) and UI Automation (to recognise password fields). The same rules
apply as on macOS: keystrokes stay in memory, only for the current word. Clipboard history is
fed by the system clipboard notification and also skips items that apps exclude from clipboard
monitoring or from Windows clipboard history.

## Verifying

Klavko is open source ([MIT](LICENSE)). You can audit the code or build it yourself:
https://github.com/DmytroSolianyk/klavko

## Contact

Questions: [GitHub Issues](https://github.com/DmytroSolianyk/klavko/issues).

---

### Українською (коротко)

Klavko не збирає, не зберігає, не передає і не продає жодних персональних даних. Натискання клавіш
обробляються лише в пам'яті й тільки для поточного слова, на диск вони не записуються. Поля паролів
застосунок ігнорує. Історія буфера обміну (останні 20 скопійованих текстів) зберігається тільки
в пам'яті, без паролів із менеджерів паролів, і вимикається в меню Clipboard → Keep History.
Налаштування лежать локально: на macOS у `~/Library/Application Support/Klavko/`, на Windows у `%APPDATA%\Klavko\`. Аналітики, телеметрії й автоматичних мережевих запитів немає. Оновлення Klavko шукає на GitHub лише тоді, коли ти натискаєш «Check for Updates…», або раз на день, якщо ти сам увімкнеш автоматичну перевірку (за замовчуванням вимкнена). GitHub бачить лише IP і сам запит; нову версію Klavko завантажує з релізу на GitHub і встановлює лише з твоєї згоди, перевіривши підпис.
