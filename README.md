# Klavko

**Typed in the wrong keyboard layout? Klavko fixes it.**
A free, open-source keyboard layout switcher for macOS (Windows coming later).
You type `ghbdsn`, Klavko turns it into `привіт` and switches the layout for you.

[🇺🇦 Українською](#українською) · [Releases](https://github.com/DmytroSolianyk/klavko/releases) · [Privacy](PRIVACY.md) · [License: MIT](LICENSE)

> **Status: early development (0.x).** On macOS, auto-correction, Backspace undo, the
> hotkeys below, Caps Lock fixes, snippets, pause and per-app disabling already work.
> The rest is being added stage by stage — see [PLAN.md](PLAN.md).

### Hotkeys (macOS)

| Keys | Action |
|---|---|
| Shift Shift | Convert the last word (or the word being typed) to the other layout |
| Option Option | Convert the selected text — select a whole phrase to fix several words |
| Backspace right after a fix | Undo it |
| ⌃⌥V | Clipboard menu: history (1…0 to paste), paste as plain text, with fixed layout, transliterated |
| ⌃⌥C | Change case of the selection: lower → Title → UPPER |
| ⌃⌥I | Invert case of the selection: `пРИВІТ` → `Привіт` |
| ⌃⌥L | Transliterate the selection: `Київ` ↔ `Kyiv` |
| ⌃⌥G | Search the selection in Google (opens your browser) |
| ⌃⌥T | Translate the selection in Google Translate (opens your browser) |

Hotkeys become configurable in a settings window later (stage 7).

### Clipboard

Klavko keeps the last 20 copied texts **in memory only** (never on disk; texts that password
managers mark as secret are skipped). Press ⌃⌥V for a menu at the mouse pointer: pick an item
with 1…0, or paste the current clipboard as plain text, with its layout fixed or transliterated.
The menu bar *Clipboard* submenu has the same history, *Fix Layout in Clipboard*,
*Transliterate Clipboard* and a switch to turn history off.

### Snippets

Until the settings window arrives, snippets live in the settings file: menu bar →
*Snippets → Edit Settings File…*, add them to `"snippets"`, then choose *Reload Settings*.

```json
"snippets" : {
  ";sig" : "Best regards,\nYour Name",
  ";mail" : "you@example.com"
}
```

Type the abbreviation and a space: Klavko replaces it with the text. The abbreviation works in any
layout (`;sig` typed with the Ukrainian layout on is `жішп`), and Backspace right after undoes it.

## Features (planned for 1.0)

- **Auto-correction while typing**: detects words typed in the wrong layout (EN ↔ UA ↔ RU),
  retypes them and switches the system layout.
- **Manual fix by hotkey**: last word, several words or the selected text.
- **Instant undo**: press Backspace right after a correction.
- **Caps Lock & case fixes**: `пРИВІТ` → `Привіт`, `ПРивіт` → `Привіт`, change case of a selection.
- **Transliteration**: `привіт` → `pryvit` (Ukrainian national standard) and back.
- **Exceptions**: words and apps Klavko should never touch. Password fields are always ignored.
- **Snippets**: type an abbreviation and Klavko expands it to a phrase.
- **Clipboard tools**: history, layout fix or transliteration of the clipboard, paste as plain text.
- **Menu bar app**: current layout indicator, sounds, launch at login, a pause button.

## Privacy

Klavko has to see your keystrokes to do its job, so privacy is a hard requirement:
**everything runs locally, nothing is sent anywhere, no typed text is ever written to disk.**
The app makes no network connections at all. Details: [PRIVACY.md](PRIVACY.md).

## Install

Download `Klavko-X.Y.Z-macos.zip` from [Releases](https://github.com/DmytroSolianyk/klavko/releases),
unzip it and move `Klavko.app` to `/Applications`.

Builds are not notarized yet, so on first launch macOS will block the app. To open it,
right-click `Klavko.app` → **Open**, or go to *System Settings → Privacy & Security → Open Anyway*.

Klavko then asks for two permissions in *System Settings → Privacy & Security*:

| Permission | Why |
|---|---|
| **Input Monitoring** | to see which keys you press |
| **Accessibility** | to retype a corrected word and switch the layout |

Requirements: macOS 14 Sonoma or newer, Apple Silicon or Intel.

## Build from source

```bash
# Rust (https://rustup.rs) and Xcode Command Line Tools are required
scripts/create-dev-cert.sh   # once: local signing identity, so macOS keeps permissions across rebuilds
make run      # build build/Klavko.app and launch it
make test     # Rust tests
make lint     # rustfmt + clippy
```

Architecture: a platform-independent Rust core (`core/`) with UniFFI bindings (`ffi/`)
and a thin native Swift shell (`macos/`). See [PLAN.md](PLAN.md).

## Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/DmytroSolianyk/klavko/issues).
The branching model and commit conventions are in [CONTRIBUTING.md](CONTRIBUTING.md).
Security issues: see [SECURITY.md](SECURITY.md).

## License

Code: [MIT](LICENSE) © 2026 Dmytro Solianyk.

Built-in word lists (`core/data/`) are derived from
[FrequencyWords](https://github.com/hermitdave/FrequencyWords) / OpenSubtitles 2018
and licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/);
see [core/data/README.md](core/data/README.md).

---

## Українською

**Набрали текст не в тій розкладці? Klavko це виправить.**
Klavko — безкоштовний перемикач розкладки клавіатури з відкритим кодом. Спершу для macOS, згодом для Windows.
Набираєш `ghbdsn`, а Klavko сам перетворює це на `привіт` і перемикає розкладку.

> **Статус: рання розробка (0.x).** На macOS вже працюють автовиправлення, скасування через
> Backspace, гарячі клавіші (Shift Shift — останнє слово, Option Option — виділений текст;
> на виділеному тексті: ⌃⌥C — регістр, ⌃⌥I — інвертувати регістр, ⌃⌥L — транслітерація,
> ⌃⌥G — пошук у Google, ⌃⌥T — переклад; ⌃⌥V — історія буфера обміну та вставка без
> форматування, з виправленою розкладкою або транслітерацією), сніпети, виправлення Caps Lock, пауза й вимкнення
> для окремих програм. Решта функцій додається поетапно (див. [PLAN.md](PLAN.md)).

**Можливості (заплановано до версії 1.0):**
- автоматичне виправлення слів, набраних не в тій розкладці (EN ↔ UA ↔ RU);
- виправлення гарячою клавішею: останнього слова, кількох слів або виділеного тексту;
- миттєве скасування виправлення клавішею Backspace;
- виправлення Caps Lock і регістру, транслітерація за стандартом КМУ;
- винятки для слів і програм; поля паролів Klavko ігнорує завжди;
- сніпети, історія буфера обміну, вставка без форматування;
- іконка в menu bar, звуки, автозапуск, пауза.

**Приватність.** Klavko бачить натискання клавіш, тому вся обробка відбувається тільки на твоєму Mac.
Застосунок нічого не надсилає в мережу і не записує набраний текст на диск ([PRIVACY.md](PRIVACY.md)).

**Встановлення.** Завантаж архів з [Releases](https://github.com/DmytroSolianyk/klavko/releases), розпакуй
і перенеси `Klavko.app` у «Програми». Збірки поки не нотаризовані, тому під час першого запуску відкривай застосунок
через правий клік → «Відкрити». Потім дозволь Klavko доступ у *Системні параметри → Приватність і безпека*:
«Моніторинг вводу» потрібен, щоб бачити натискання клавіш, а «Універсальний доступ» — щоб передрукувати слово
й перемкнути розкладку.

Ліцензія коду: [MIT](LICENSE) © 2026 Dmytro Solianyk. Вбудовані словники (`core/data/`) створено
на основі FrequencyWords / OpenSubtitles 2018, вони поширюються під ліцензією CC BY-SA 4.0.
