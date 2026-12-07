# Klavko

Аналог Punto Switcher: Rust-ядро (`core/`), UniFFI-біндинги (`ffi/`), оболонка для macOS на Swift (`macos/`),
пізніше оболонка для Windows. Повний план і етапи — у `PLAN.md`.

## Команди
- `make test` — тести Rust; `make lint` — rustfmt + clippy (`-D warnings`)
- `make lint-windows` — clippy для Windows-оболонки (`windows/`) прямо на Mac; запускати й тести не вийде, їх ганяє CI-job `windows`
- `make check` — зібрати `build/Klavko.app`, запустити `--version` і `--self-test` (двигун через Swift-біндинги)
- `build/Klavko.app/Contents/MacOS/Klavko --diagnose` — показати розкладки системи і прогнати фіксовані приклади через двигун
- `make run` — зібрати й запустити застосунок; `make install` — поставити в `/Applications`
- `make dmg` — зібрати `build/Klavko-X.Y.Z-macos.dmg`; `UNIVERSAL=1` — для Apple Silicon і Intel; `make icon` — перемалювати іконку
- `scripts/create-dev-cert.sh` — одноразово створити локальний сертифікат «Klavko Dev». Makefile підписує ним збірку, тож дозволи macOS переживають перезбірки (у CI збірка підписується ad-hoc)

## Git workflow — обов'язково
Правила описано в `CONTRIBUTING.md`. Для будь-якої git-операції (почати задачу, PR, реліз, hotfix,
back-merge) використовуй скіл `flow`.

- Ніколи не комітити й не пушити напряму в `main` чи `develop`: GitHub це відхилить.
- Нова робота: гілка `feature/…`, `fix/…`, `chore/…`, `docs/…` або `refactor/…` від свіжого `develop`, потім PR у `develop`.
- Назва PR і повідомлення комітів пишуться за Conventional Commits англійською: `feat(core): …`.
- Версію змінювати лише через `scripts/bump-version.sh` і лише в гілках `release/*` або `hotfix/*`.
- Тег вручну не ставити: його ставить workflow `Release` після merge у `main`.
- Мержити PR лише після явного дозволу користувача.

## Приватність — обіцянки з PRIVACY.md, порушувати не можна
- Набраний текст не логувати й не записувати на диск. У буфері тримати максимум поточне слово й останнє виправлення.
- Жодних мережевих запитів, аналітики, телеметрії чи перевірки оновлень без зміни PRIVACY.md і без згоди користувача.
- Історію буфера обміну тримати лише в пам'яті.
- Якщо зміна зачіпає ці пункти, спершу онови PRIVACY.md і повідом про це користувача.
