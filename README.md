# Klavko

**Typed in the wrong keyboard layout? Klavko fixes it.**
A free, open-source keyboard layout switcher for macOS, with an experimental Windows build.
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

All hotkeys can be changed in *Settings… → Hotkeys* (click one, then press a key with ⌃, ⌥ or ⌘,
or tap a modifier twice).

### Clipboard

Klavko keeps the last 20 copied texts **in memory only** (never on disk; texts that password
managers mark as secret are skipped). Press ⌃⌥V for a menu under the text cursor: pick an item
with 1…0, or paste the current clipboard as plain text, with its layout fixed or transliterated.
The menu bar *Clipboard* submenu has the same history, *Fix Layout in Clipboard* and
*Transliterate Clipboard*.

### Settings

Menu bar → *Settings…* (⌘,):

- **General**: auto-correction and its sensitivity (*Cautious* — dictionary words only,
  *Normal*, *Eager* — catches more, errs a little more), Caps Lock fixes, sounds,
  the layout indicator next to the text cursor, clipboard history, launch at login.
- **Languages**: which layout pairs to convert between.
- **Hotkeys**: change any hotkey.
- **Snippets**: type an abbreviation and a space, and Klavko replaces it with the text
  (`;sig` → your signature). It works in any layout; Backspace right after undoes it.
- **Exceptions**: words never converted and apps where Klavko is off.

## Privacy

Klavko has to see your keystrokes to do its job, so privacy is a hard requirement:
**everything runs locally, nothing is sent anywhere, no typed text is ever written to disk.**
The app makes no network connections on its own: it asks GitHub for updates only when you click *Check for Updates…* or turn on *Check for updates automatically* (off by default). Details: [PRIVACY.md](PRIVACY.md).

## Install

Download `Klavko-X.Y.Z-macos.dmg` from [Releases](https://github.com/DmytroSolianyk/klavko/releases),
open it and drag `Klavko.app` onto the `Applications` folder. (A `.zip` with the same app is there too.)

Builds are not notarized, so on first launch macOS will block the app. Click **Done**, then go to
*System Settings → Privacy & Security*, scroll down and click **Open Anyway** next to Klavko.
(On macOS 14 right-clicking `Klavko.app` → **Open** also works.)

Klavko then asks for two permissions in *System Settings → Privacy & Security*:

| Permission | Why |
|---|---|
| **Input Monitoring** | to see which keys you press |
| **Accessibility** | to retype a corrected word and switch the layout |

**Updates.** *Check for Updates…* (in the menu and in Settings → General) downloads the new version,
checks its signature, replaces the app and restarts it; the permissions stay. Turn on
*Check for updates automatically* to be told once a day. Versions before 0.4.0 cannot update
themselves: install 0.4.0 from the DMG once (quit Klavko first).

**Windows (experimental).** Download `Klavko-win-x64-Setup.exe` (or `Klavko-win-arm64-Setup.exe`) from
[Releases](https://github.com/DmytroSolianyk/klavko/releases) and run it: Klavko installs for your user
(no admin rights), adds itself to the Start menu and starts in the tray. It updates itself the same way
as on macOS, and *Settings → Apps* removes it. Setup is not signed, so SmartScreen may warn: click
**More info** → **Run anyway**. If you prefer no installer, the `.zip` has `klavko.exe` to run from any
folder (it only points you to the download page when there is an update).
This build has passed automated tests only.

Requirements: macOS 14 Sonoma or newer, Apple Silicon or Intel.

## Build from source

```bash
# Rust (https://rustup.rs) and Xcode Command Line Tools are required
scripts/create-dev-cert.sh   # once: local signing identity, so macOS keeps permissions across rebuilds
make run      # build build/Klavko.app and launch it
make install  # build and copy it to /Applications, then launch it
make dmg      # build build/Klavko-X.Y.Z-macos.dmg
make test     # Rust tests
make lint     # rustfmt + clippy
```

Add `UNIVERSAL=1` to build for both Apple Silicon and Intel (needs
`rustup target add aarch64-apple-darwin x86_64-apple-darwin`). `make icon` redraws the app icon.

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
Klavko — безкоштовний перемикач розкладки клавіатури з відкритим кодом. Для macOS, а також експериментальна збірка для Windows.
Набираєш `ghbdsn`, а Klavko сам перетворює це на `привіт` і перемикає розкладку.

> **Статус: рання розробка (0.x).** На macOS вже працюють автовиправлення, скасування через
> Backspace, гарячі клавіші (Shift Shift — останнє слово, Option Option — виділений текст;
> на виділеному тексті: ⌃⌥C — регістр, ⌃⌥I — інвертувати регістр, ⌃⌥L — транслітерація,
> ⌃⌥G — пошук у Google, ⌃⌥T — переклад; ⌃⌥V — історія буфера обміну та вставка без
> форматування, з виправленою розкладкою або транслітерацією), сніпети, виправлення Caps Lock, пауза й вимкнення
> для окремих програм, вікно налаштувань (чутливість, мовні пари, гарячі клавіші, сніпети,
> винятки), автозапуск та індикатор розкладки біля курсора. Решта функцій додається
> поетапно (див. [PLAN.md](PLAN.md)).

**Можливості (заплановано до версії 1.0):**
- автоматичне виправлення слів, набраних не в тій розкладці (EN ↔ UA ↔ RU);
- виправлення гарячою клавішею: останнього слова, кількох слів або виділеного тексту;
- миттєве скасування виправлення клавішею Backspace;
- виправлення Caps Lock і регістру, транслітерація за стандартом КМУ;
- винятки для слів і програм; поля паролів Klavko ігнорує завжди;
- сніпети, історія буфера обміну, вставка без форматування;
- іконка в menu bar, звуки, автозапуск, пауза.

**Приватність.** Klavko бачить натискання клавіш, тому вся обробка відбувається тільки на твоєму Mac.
Застосунок нічого не надсилає в мережу сам: оновлення він шукає на GitHub лише тоді, коли ти натиснеш «Check for Updates…» або ввімкнеш щоденну перевірку (за замовчуванням вимкнена). Набраний текст на диск не записується ([PRIVACY.md](PRIVACY.md)).

**Встановлення.** Завантаж `Klavko-X.Y.Z-macos.dmg` з [Releases](https://github.com/DmytroSolianyk/klavko/releases),
відкрий його й перетягни `Klavko.app` на теку «Програми». Збірки не нотаризовані, тому під час першого запуску
macOS заблокує застосунок: натисни «Готово», відкрий *Системні параметри → Приватність і безпека* і внизу
натисни «Усе одно відкрити». Потім дозволь Klavko доступ у *Системні параметри → Приватність і безпека*:
«Моніторинг вводу» потрібен, щоб бачити натискання клавіш, а «Універсальний доступ» — щоб передрукувати слово
й перемкнути розкладку.

**Оновлення.** «Check for Updates…» (у меню й у Settings → General) завантажує нову версію, перевіряє її
підпис, замінює застосунок і перезапускає його; дозволи зберігаються. Версії до 0.4.0 так не вміють:
один раз постав 0.4.0 з DMG (спершу закрий Klavko).

**Windows (експериментально).** Завантаж `Klavko-win-x64-Setup.exe` (або `Klavko-win-arm64-Setup.exe`) з
[Releases](https://github.com/DmytroSolianyk/klavko/releases) і запусти: Klavko встановиться для твого
користувача (без прав адміністратора), з'явиться в меню «Пуск» і в треї та оновлюватиметься сам, як і на macOS.
Видалити — у *Параметри → Програми*. Setup не підписаний, тож SmartScreen може попередити: «Докладніше» →
«Усе одно запустити». Без встановлення можна запускати `klavko.exe` з `.zip` (тоді про оновлення він лише
підкаже сторінку завантаження). Збірку перевірено лише автоматичними тестами.

Ліцензія коду: [MIT](LICENSE) © 2026 Dmytro Solianyk. Вбудовані словники (`core/data/`) створено
на основі FrequencyWords / OpenSubtitles 2018, вони поширюються під ліцензією CC BY-SA 4.0.
