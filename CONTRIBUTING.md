# Як ми працюємо з кодом (Git Flow для Klavko)

## Гілки

| Гілка | Що в ній | Звідки | Куди мержиться | Живе |
|---|---|---|---|---|
| `main` | Тільки випущені версії. Кожен коміт має тег `vX.Y.Z` | — | — | завжди |
| `develop` | Інтеграція: тут збирається наступна версія | — | — | завжди |
| `feature/<коротко>` | Нова функція | `develop` | `develop` (squash) | дні |
| `fix/<коротко>` | Виправлення бага, знайденого під час розробки | `develop` | `develop` (squash) | години–дні |
| `chore/…`, `docs/…`, `refactor/…` | Технічне: збірка, документація, рефактор | `develop` | `develop` (squash) | години |
| `release/X.Y.Z` | Підготовка релізу: версія, тестування, дрібні фікси | `develop` | `main` (merge commit) | дні |
| `hotfix/X.Y.Z` | Терміновий фікс уже випущеної версії | `main` | `main` (merge commit) | години |

Після кожного merge у `main` вносимо зміни з `main` назад у `develop` (**back-merge**), щоб
фікси з release і hotfix не загубились.

```
main     ──●───────────────────────●────────────●──
           v0.1.0                 v0.2.0  ↑     v0.2.1
            \                     ↗   \   hotfix/0.2.1
develop     ──●───●───●───●──────●─────●───────────●──
               \ ↗ \     ↗  \   ↗ back-merge     back-merge
        feature/x   fix/y   release/0.2.0
```

## Правила (GitHub їх контролює)

- У `main` і `develop` **ніхто не пушить напряму**, навіть власник. Зміни потрапляють туди лише через Pull Request.
- PR можна змержити лише тоді, коли пройшов CI (`rust` і `macos-app`).
- Гілки `main` і `develop` не можна видалити або переписати force-push'ем.
- Теги `v*` не можна пересунути або видалити: релізні теги незмінні.
- Після merge гілка PR видаляється автоматично.

## Версії — SemVer `MAJOR.MINOR.PATCH`

- `PATCH` (0.2.**1**) — лише виправлення, нічого нового. Типово hotfix.
- `MINOR` (0.**3**.0) — нові функції, старе працює як раніше. Типовий реліз.
- `MAJOR` (**1**.0.0) — несумісні зміни, наприклад формат конфігу.
- Поки версія `0.x`, проєкт вважається нестабільним. `1.0.0` випускаємо, коли застосунок готовий для щоденного користування.

Версія записана в двох місцях: у `Cargo.toml` (`[workspace.package]`) та в
`macos/Resources/Info.plist`. Змінюй її тільки через `scripts/bump-version.sh X.Y.Z`,
а CI перевіряє, що обидва місця збігаються.

## Повідомлення комітів і назви PR — Conventional Commits

```
<тип>(<область>): <що зроблено, наказовий спосіб>

feat(core): convert last word between layouts
fix(macos): restore clipboard after selection conversion
chore(ci): cache cargo registry
```

Типи: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `chore`, `ci`, `build`.
Області: `core`, `ffi`, `macos`, `windows`, `ci`, `release`.

Merge у `develop` ми робимо squash'ем, тому **назва PR стає назвою коміту**. Пиши її за тим самим правилом.
Release notes на GitHub генеруються саме з назв PR.

## Як зробити…

### Нову функцію або фікс
```bash
git switch develop && git pull
git switch -c feature/manual-convert        # або fix/caps-lock-on-paste
# ...пишеш код, комітиш скільки завгодно...
make test lint
git push -u origin feature/manual-convert
gh pr create --base develop --fill
# CI зелений → Squash and merge
```

### Реліз
```bash
git switch develop && git pull
git switch -c release/0.2.0
scripts/bump-version.sh 0.2.0
git commit -am "chore(release): 0.2.0"
git push -u origin release/0.2.0
# Тестуєш збірку. Дрібні фікси комітиш прямо в цю гілку.
# Нові функції сюди не додаються.
gh pr create --base main --title "Release 0.2.0" --body "..."
# CI зелений → Create a merge commit (НЕ squash)
```
Після merge у `main` GitHub Actions **сам** ставить тег `v0.2.0`, збирає `Klavko.app` і
публікує GitHub Release з архівом і release notes. Тег вручну ставити не треба.

Потім back-merge:
```bash
gh pr create --base develop --head main --title "chore: back-merge main after 0.2.0"
# CI зелений → Create a merge commit
```

### Hotfix
```bash
git switch main && git pull
git switch -c hotfix/0.2.1
# фікс + scripts/bump-version.sh 0.2.1
gh pr create --base main --title "Hotfix 0.2.1"
# merge commit → автоматичний тег і реліз → back-merge у develop
```

## Чому merge-стратегії різні

- **Squash у `develop`.** Одна функція стає одним комітом. Історія `develop` читається як
  список змін, а проміжні коміти на кшталт «wip» і «fix typo» до неї не потрапляють.
- **Merge commit у `main`.** Так `main` і `develop` залишаються спорідненими
  в історії git. Якби ми squash'или реліз, кожен back-merge давав би конфлікти,
  бо git вважав би ці зміни різними.
