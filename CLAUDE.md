# Klavko

Аналог Punto Switcher: Rust-ядро (`core/`), UniFFI-біндинги (`ffi/`), оболонка для macOS на Swift (`macos/`),
пізніше оболонка для Windows. Повний план і етапи — у `PLAN.md`.

## Команди
- `make test` — тести Rust; `make lint` — rustfmt + clippy (`-D warnings`)
- `make check` — зібрати `build/Klavko.app` і перевірити виклик Rust зі Swift
- `make run` — зібрати й запустити застосунок

## Git workflow — обов'язково
Правила описано в `CONTRIBUTING.md`. Для будь-якої git-операції (почати задачу, PR, реліз, hotfix,
back-merge) використовуй скіл `flow`.

- Ніколи не комітити й не пушити напряму в `main` чи `develop`: GitHub це відхилить.
- Нова робота: гілка `feature/…`, `fix/…`, `chore/…`, `docs/…` або `refactor/…` від свіжого `develop`, потім PR у `develop`.
- Назва PR і повідомлення комітів пишуться за Conventional Commits англійською: `feat(core): …`.
- Версію змінювати лише через `scripts/bump-version.sh` і лише в гілках `release/*` або `hotfix/*`.
- Тег вручну не ставити: його ставить workflow `Release` після merge у `main`.
- Мержити PR лише після явного дозволу користувача.
