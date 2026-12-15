# Void Launcher

Современный, быстрый и кастомизируемый десктопный лаунчер Minecraft на базе **Tauri v2**, **Rust** и **Vanilla JS / CSS**.

> Лёгкий нативный клиент (~6.6 МБ в portable-сборке) с поддержкой 5 макетов интерфейса, объединённым каталогом Modrinth + CurseForge, 3D-просмотром скинов и встроенной диагностикой сбоев.

---

## Скриншоты

### Misty Stage (главный экран)
![Misty Stage](docs/screenshots/misty_stage.png)

### Темы и макеты интерфейса
| CyberNoir HUD | Void Bento |
| :---: | :---: |
| ![CyberNoir HUD](docs/screenshots/cyber_noir.png) | ![Void Bento](docs/screenshots/void_bento.png) |

| Console Deck | Настройки и выбор тем |
| :---: | :---: |
| ![Console Deck](docs/screenshots/console_deck.png) | ![Настройки](docs/screenshots/misty_settings.png) |

### Каталог модов и 3D-скины
| Modrinth + CurseForge | 3D-просмотрщик скинов |
| :---: | :---: |
| ![Каталог модов](docs/screenshots/misty_mods_list.png) | ![3D-скины](docs/screenshots/misty_skin.png) |

---

## Ключевые возможности

### Дизайн и интерфейс
- **5 режимов макета и тем оформления:**
  - **Misty Stage** — полноэкранная сцена с живой телеметрией и фоном из скриншотов активной сборки.
  - **CyberNoir HUD** — тёмный тактический интерфейс со скошенными углами и правым доком навигации.
  - **Void Bento** — светлая тема с Bento-сеткой сборок и парящей нижней панелью.
  - **Console Deck** — компактный консольный режим навигации.
  - **Misty Stage Custom** — пользовательский фон (JPG/PNG/WebP/GIF) с автоматическим подбором цветовой палитры.
- Плавные анимации на базе **Material 3 Expressive** motion-токенов и кастомный безрамочный заголовок окна.

### Управление сборками и контентом
- **Modrinth + CurseForge в одном окне:** поиск и установка модов, модпаков, шейдеров и ресурспаков с фильтрацией под версию Minecraft и загрузчик (`Vanilla`, `Fabric`, `Forge`, `NeoForge`).
- **Импорт и экспорт:** поддержка `.mrpack` и CurseForge `.zip`, перенос `options.txt` между сборками, проверка целостности файлов.
- **Drag & Drop:** перетаскивание архивов сборок, `.jar`-модов, шейдеров и ресурспаков прямо в окно лаунчера.

### Аккаунты, 3D-скины и отладка
- **Авторизация:** Microsoft / Xbox Live (OAuth Device Code flow), Ely.by и Offline-профили.
- **3D-просмотрщик скинов:** интерактивная модель (Classic Steve / Slim Alex), анимации (стойка, ходьба, бег), переключение плаща и загрузка локальных `.png` скинов.
- **Live-консоль и Crash Doctor:** фильтрация логов JVM (`WARN` / `ERROR`), анализ краш-репортов с поиском проблемных модов и быстрая загрузка на `mclo.gs`.
- **Кастомный установщик и деинсталлятор:** собственные Tauri-приложения для установки и удаления в едином визуальном стиле лаунчера.

---

## Технологический стек

- **Core / Backend:** Rust, Tauri v2 (`src-tauri`, `src-installer`, `src-uninstaller`)
- **Frontend / UI:** Semantic HTML5, Modern CSS3