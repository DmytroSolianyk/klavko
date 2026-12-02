# Розповсюдження Klavko: канали, вимоги, метадані

## 1. Чи можна в Mac App Store? Коротко: ні, і це нормально

Apple вимагає, щоб кожен застосунок у Mac App Store працював в **App Sandbox**.
Головну функцію Klavko неможливо реалізувати всередині пісочниці:

| Що потрібно Klavko | У sandbox |
|---|---|
| Бачити натискання клавіш (`CGEventTap`, listen-only) | ✅ можна, з дозволом Input Monitoring |
| Стерти слово й надрукувати виправлене (`CGEventPost`) | ❌ потрібен Accessibility, а sandbox-застосункам його не видають |
| Прочитати виділений текст в іншій програмі | ❌ те саме: потрібен Accessibility або емуляція Cmd+C |

Без Accessibility застосунок лише бачить помилку, але не може її виправити. З цієї ж причини
Punto Switcher та аналоги розповсюджуються поза App Store.

Повністю виключати App Store не варто, але реалістично в пісочниці можна випустити хіба що
урізану версію: перетворення буфера обміну без автовиправлення. Сенсу в ній мало.

## 2. Наш канал: GitHub Releases + Developer ID + Homebrew

| Крок | Що дає | Потрібно |
|---|---|---|
| **GitHub Releases** (вже налаштовано) | архів `.zip` автоматично з'являється після кожного релізу | — |
| **Підпис Developer ID + Hardened Runtime** | macOS знає, хто розробник | активний Apple Developer Program (99 $/рік) |
| **Нотаризація** (`notarytool`) | Gatekeeper відкриває застосунок без попереджень | те саме |
| **DMG** з посиланням на «Програми» | звичне встановлення перетягуванням | — |
| **Homebrew cask** (`brew install --cask klavko`) | встановлення й оновлення однією командою | свій tap або PR у homebrew-cask, коли проєкт стане популярнішим |
| **Автооновлення** (Sparkle) | застосунок сам перевіряє наявність нових версій | ⚠️ це мережевий запит: потрібні зміни в PRIVACY.md і окрема кнопка «вимкнути» |

Поки членство Apple Developer Program неактивне, ми публікуємо ad-hoc підписані збірки.
Користувачі відкривають їх через правий клік → «Відкрити». Для перших версій цього достатньо.

## 3. Що Apple просить заповнити (App Store Connect)

Ці самі тексти знадобляться для GitHub, Homebrew, сайту та каталогів на кшталт MacUpdate,
тому вони зібрані тут. Ліміти символів — з App Store Connect.

### Ідентичність застосунку

| Поле | Значення |
|---|---|
| Name (≤30) | **Klavko** |
| Bundle ID | `io.github.dmytrosolianyk.klavko` |
| SKU | `klavko-macos` |
| Primary category | Utilities |
| Secondary category | Productivity |
| Copyright | © 2026 Dmytro Solianyk |
| Ліцензія коду | MIT |
| Мінімальна macOS | 14.0 Sonoma |
| Вікове обмеження | 4+ |
| Шифрування (export compliance) | не використовується: `ITSAppUsesNonExemptEncryption = NO` |

### Тексти

**Subtitle (≤30)**
- EN: `Fix wrong keyboard layout`
- UK: `Виправляє розкладку клавіатури`

**Promotional text (≤170)**
- EN: `Typed "ghbdsn" instead of "привіт"? Klavko notices the wrong layout, retypes the word and switches the layout for you. Free, open source, fully offline.`
- UK: `Набрали «ghbdsn» замість «привіт»? Klavko помітить неправильну розкладку, передрукує слово й сам перемкне мову. Безкоштовно, з відкритим кодом і без інтернету.`

**Description (≤4000)**: EN

```
Klavko fixes text typed in the wrong keyboard layout — automatically.

Start typing "ghbdsn" with the English layout on, and Klavko turns it into "привіт" and
switches your layout to Ukrainian. No more retyping whole sentences.

FEATURES
• Automatic correction for English, Ukrainian and Russian
• Fix the last word, several words or the selection with one hotkey
• Undo any correction with Backspace
• Fix accidental Caps Lock: пРИВІТ → Привіт
• Change case and transliterate selected text
• Exceptions for words and apps; password fields are always ignored
• Snippets, clipboard history, paste as plain text
• Lives quietly in the menu bar

PRIVATE BY DESIGN
Everything happens on your Mac. Klavko makes no network connections, keeps no logs of what
you type and collects no data. It is open source under the MIT license.
```

**Description**: UK

```
Klavko автоматично виправляє текст, набраний не в тій розкладці.

Почніть набирати «ghbdsn» з англійською розкладкою — Klavko перетворить це на «привіт»
і сам перемкне розкладку на українську. Більше не треба передруковувати цілі речення.

МОЖЛИВОСТІ
• Автовиправлення для англійської, української та російської
• Виправлення останнього слова, кількох слів чи виділеного тексту однією клавішею
• Скасування будь-якого виправлення клавішею Backspace
• Виправлення випадкового Caps Lock: пРИВІТ → Привіт
• Зміна регістру й транслітерація виділеного тексту
• Винятки для слів і програм; поля паролів ігноруються завжди
• Сніпети, історія буфера обміну, вставка без форматування
• Тихо працює в рядку меню

ПРИВАТНІСТЬ
Усе відбувається на вашому Mac. Klavko не підключається до мережі, не записує те, що ви
набираєте, і не збирає жодних даних. Відкритий код під ліцензією MIT.
```

**Keywords (≤100, через кому без пробілів)**
- EN: `keyboard,layout,switcher,language,typing,ukrainian,cyrillic,autocorrect,transliteration`
- UK: `клавіатура,розкладка,перемикач,мова,українська,кирилиця,автозаміна,транслітерація`

### URL-и

| Поле | Значення |
|---|---|
| Support URL | https://github.com/DmytroSolianyk/klavko/issues |
| Marketing URL | https://github.com/DmytroSolianyk/klavko |
| Privacy Policy URL | https://github.com/DmytroSolianyk/klavko/blob/main/PRIVACY.md |

### App Privacy («nutrition label»)

**Data Not Collected.** Це відповідає PRIVACY.md. Якщо колись з'явиться будь-який мережевий
запит, наприклад перевірка оновлень, цю відповідь доведеться переглянути.

### Медіа (зробити ближче до 1.0)

- [ ] **Іконка застосунку**: 1024×1024, з неї генерується `AppIcon.icns`. Поки її немає.
- [ ] **Скриншоти**: 1–10 штук у 16:10, наприклад 2880×1800 або 1440×900. Варто показати меню,
      налаштування і «до/після» виправлення.
- [ ] Опційно **App Preview**: відео 15–30 с.

### Для рев'юера Apple (Review notes)
Пояснити, навіщо потрібні Accessibility та Input Monitoring, і дати покрокову інструкцію
перевірки. Для App Store це неактуально (див. розділ 1), але ці ж пояснення
знадобляться для онбордингу в самому застосунку.

## 4. Атрибути в самому застосунку (вже є)

- `Info.plist`: ім'я, Bundle ID, версія, копірайт, категорія, мови (en, uk), `LSUIElement`.
- Меню → **About Klavko**: стандартна панель macOS з версією застосунку та ядра, копірайтом,
  коротким описом і посиланням на GitHub.
- `README.md` (EN + UA), `LICENSE` (MIT), `PRIVACY.md`, `SECURITY.md`, шаблони issues.
