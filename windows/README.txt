Klavko for Windows (experimental)
=================================

Klavko fixes text typed in the wrong keyboard layout: "ghbdsn" becomes
"привіт". Free and open source: https://github.com/DmytroSolianyk/klavko

This Windows build has passed automated tests only and has not been
checked by hand yet. Please report problems on GitHub.

Run
- Unzip the folder anywhere (for example, into Documents) and run klavko.exe.
  Klavko lives in the tray, next to the clock.
- This copy does not update itself: "Check for Updates..." only opens the
  download page. Klavko-win-x64-Setup.exe installs a copy that does.
- The exe is not signed yet, so SmartScreen may warn you:
  click "More info" -> "Run anyway".
- Settings: right-click the tray icon -> Settings...
  "Start with Windows" is in the same menu.

Default hotkeys
- Shift Shift      convert the last word
- Ctrl Ctrl        convert the selected text
- Ctrl+Alt+V       clipboard history
- Ctrl+Alt+C / I   change case / invert case of the selection
- Ctrl+Alt+L       transliterate the selection
- Ctrl+Alt+G / T   search / translate the selection with Google
  (all of them can be changed in Settings -> Hotkeys)

Known limits
- Klavko cannot see keys in windows that run as administrator.
- Games with anti-cheat may dislike simulated input: add them to
  Settings -> Exceptions -> Apps.

Privacy
- No network requests, no telemetry. Typed text is not logged or saved.
- Settings are stored in %APPDATA%\Klavko\config.json.

Uninstall
- Turn off "Start with Windows", quit Klavko from the tray menu, then delete
  this folder and %APPDATA%\Klavko.

----------------------------------------------------------------------

Klavko для Windows (експериментальна збірка)
============================================

Klavko виправляє текст, набраний не в тій розкладці: «ghbdsn» стає
«привіт». Безкоштовний і з відкритим кодом:
https://github.com/DmytroSolianyk/klavko

Цю збірку перевірено лише автоматичними тестами, вручну — ще ні.
Про проблеми пишіть на GitHub.

Запуск
- Розпакуйте теку будь-куди (наприклад, у «Документи») і запустіть
  klavko.exe. Інсталятора немає. Klavko живе в треї, біля годинника.
- Exe ще не підписаний, тож SmartScreen може попередити:
  «Докладніше» -> «Усе одно запустити».
- Налаштування: права кнопка на значку в треї -> Settings...
  Там же «Start with Windows».

Гарячі клавіші за замовчуванням
- Shift Shift      виправити останнє слово
- Ctrl Ctrl        виправити виділений текст
- Ctrl+Alt+V       історія буфера обміну
- Ctrl+Alt+C / I   змінити / інвертувати регістр виділеного
- Ctrl+Alt+L       транслітерувати виділене
- Ctrl+Alt+G / T   знайти / перекласти виділене в Google
  (усі можна змінити в Settings -> Hotkeys)

Обмеження
- У вікнах, запущених від адміністратора, Klavko не бачить натискань.
- Ігри з античитом можуть не любити імітоване введення: додайте їх у
  Settings -> Exceptions -> Apps.

Приватність
- Жодних мережевих запитів і телеметрії. Набраний текст не логується
  й не зберігається.
- Налаштування — у %APPDATA%\Klavko\config.json.

Видалення
- Вимкніть «Start with Windows», вийдіть із Klavko через меню в треї,
  потім видаліть цю теку і %APPDATA%\Klavko.
