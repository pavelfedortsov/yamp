# YAMP · Лёгкий плеер для Яндекс Музыки в стиле Winamp

**В нашем замере в простое YAMP использовал в 8,8 раза меньше оперативной памяти и в 6,4 раза меньше процессорного времени, чем официальный клиент Яндекс Музыки.** [Результаты и методика](#память-и-cpu)

Плеер написан на Rust без Electron. Весь интерфейс — от кнопок и строк плейлиста до 11 музыкальных визуализаций — рисуется на **GPU через Metal**. Звук воспроизводит AVFoundation, а спектр рассчитывается на CPU в отдельном потоке.

**Помните, как залипали на прыгающие столбики Winamp?** Теперь они танцуют под «Мою волну». Включите любимый трек и нажмите `Shift+F` — на экране останется только визуализация. Клавиша `V` переключает эффекты.

**[Скачать для macOS · Apple Silicon](https://github.com/pavelfedortsov/yamp/releases/latest/download/YAMP-macOS.dmg)** · [Установка](#установка) · [Управление](#управление) · [Все релизы](https://github.com/pavelfedortsov/yamp/releases)

<p align="center">
  <img src="screenshots/preview.png" width="370" alt="Классический спектр и поиск">
  <img src="screenshots/orbit.png" width="370" alt="Кольцевой спектр Orbit">
</p>

> **English:** A lightweight, Winamp-inspired Yandex Music player for Apple Silicon. Metal renders the entire UI on the GPU, from playlist rows to 11 music-reactive visualizers. Built with Rust and Rune UI, without Electron. [Download & release notes](https://github.com/pavelfedortsov/yamp/releases/latest).

YAMP использует [Rune UI](https://github.com/anomalyco/rune) и неофициальный клиент Яндекс Музыки [yamu](https://github.com/okhsunrog/yamu).

## Память и CPU

Оба плеера запускали на одном Mac с Apple M3. Окно открыто, музыка на паузе или не запущена.

| Приложение | Память, медиана | CPU, среднее | Процессы |
| --- | ---: | ---: | ---: |
| **YAMP 0.1.0** | **43,1 МиБ** | **0,73 %** | **1** |
| Яндекс Музыка 5.133.2 (Electron) | 379,8 МиБ | 4,66 % | 6 |

<details>
<summary>Как измеряли</summary>

Apple M3, macOS 26.6.2. Запускали приложения по очереди. Через 20 секунд после запуска снимали показатели раз в секунду в течение 30 секунд. Воспроизведение не запускали.

Для каждого приложения учитывали основной процесс и его дочерние процессы, включая помощники Electron. Память — медиана суммы `ri_phys_footprint` по процессам. CPU — средняя загрузка по приросту пользовательского и системного процессорного времени, где 100% соответствует одному ядру. Источник данных — `proc_pid_rusage`.

Это один замер в простое. Во время воспроизведения, анализа звука и анимации нагрузка меняется.

</details>

## Визуализации FX

`V` и `Shift+V` переключают эффекты, `F` разворачивает дисплей на ширину плеера.

**На весь экран:** нажмите зелёную кнопку окна macOS или `Shift+F`. Работают все эффекты, пауза (`Space`), переключение треков (`N` / `P`), громкость (`↑` / `↓`) и перемотка (`←` / `→`). Клик или `Esc` возвращает плеер с прежним размером дисплея и состоянием плейлиста.

**Помните Cubic Player для DOS?** Нажмите `Q`, чтобы включить вращающийся куб. Следующие нажатия переключают четыре режима: `CUBIC` → `DOTS` → `TRACKER` → `PHASE`.

![Четыре визуализации по мотивам Cubic Player](screenshots/cubic.png)

Скриншоты плеера в полном разрешении: [CUBIC](screenshots/cubic-player.png) · [DOTS](screenshots/dots-player.png) · [TRACKER](screenshots/tracker-player.png) · [PHASE](screenshots/phase-player.png)

![Шесть режимов FX в развёрнутом виде](screenshots/effects.png)

**NOEL** — новогодний режим. Нажмите `Shift+V` из `CLASSIC`, чтобы зажечь гирлянды на ёлке.

![NOEL — салют над заснеженным лесом](screenshots/noel.png)

[Оформление и все 11 режимов FX](docs/appearance.md)

## Скриншоты

| Liked | Вход по коду |
| --- | --- |
| ![Liked](screenshots/liked.png) | ![Device sign-in](screenshots/login.png) |

**My Vibe** — вкладка персональных станций Яндекс Радио (Rotor): «Моя волна», 18 настроений и 11 занятий, включая «на работе», «дома», «в зале» и «спокойное»:

| Пресеты My Vibe | Активная станция |
| --- | --- |
| ![My Vibe lobby](screenshots/vibe.png) | ![My Vibe station](screenshots/vibe-station.png) |

Плейлист сворачивается одной кнопкой — остаётся компактный плеер, который продолжает играть:

<img src="screenshots/folded.png" width="460" alt="Плейлист свёрнут">

Все скриншоты сделаны в офлайн-демо. Для полных треков и «Моей волны» нужен аккаунт с подпиской. Без входа доступны поиск и превью.

> Неофициальный проект. Не связан с Яндексом и Nullsoft; API приватный и может меняться. Используйте для личного ознакомления и соблюдайте условия сервиса.

## Возможности

- **Поиск по каталогу Яндекс Музыки** без входа — результаты появляются сразу, треки можно слушать в качестве 30-секундных превью (`smart_preview`).
- **Вход через Яндекс OAuth Device Flow** — код показывается прямо в окне, браузер открывается автоматически. После входа доступны полные треки и вкладка **Liked**.
- **My Vibe (Яндекс Rotor)** — третья вкладка плейлиста (`MY VIBE`, клавиша `3`): большая кнопка **МОЯ ВОЛНА**, 11 занятий («НА РАБОТЕ», «ДОМА», «В ЗАЛЕ», «В ДОРОГЕ», «ЗА РУЛЁМ», «КОНЦЕНТРАЦИЯ», «ВЕЧЕРИНКА», «ПРОСЫПАЮСЬ», «БЕГ», «ЗАСЫПАЮ», «СВИДАНИЕ») и все 18 настроений Яндекса во главе со «СПОКОЙНОЕ». Станция бесконечная: когда порция из 5 треков подходит к концу, следующая подгружается в фоне и дописывается в плейлист; кнопка **СМЕНИТЬ** возвращает к выбору пресета. Гостям вкладка предлагает войти.
- **Воспроизведение**: перемотка, случайный порядок, повтор трека или всей очереди. Нажмите `E`, чтобы свернуть плейлист.
- **Горячие клавиши и медиа-клавиши**: `Space`, `←`/`→`, `↑`/`↓`, `N`/`P`, `M`, `S`, `R`, `1`/`2`, `/`, `L`, а также аппаратные Play/Pause/Next/Previous.
- **Запоминание настроек**: громкость, mute, `SHUFFLE`, `REPEAT`, эффект `FX`, размер дисплея и последняя открытая вкладка (`SEARCH` / `LIKED` / `MY VIBE`) сохраняются в `settings.json` и восстанавливаются при следующем запуске. Изменения пишутся сразу после действия (перетаскивание громкости — по отпускании).
- **Локальный кэш аудио**: скачанные треки (MP3 / AAC / FLAC) сохраняются в кэш, повторный запуск мгновенный.
- **Офлайн-демо**: `cargo run -- --demo` показывает интерфейс на встроенных данных без сети и без аккаунта (без реального аудио).

## Неофициальные API и библиотеки

| Проект | Что даёт | Ссылка |
| --- | --- | --- |
| **yamu** (Rust, MIT/Apache-2.0) | Асинхронный клиент `api.music.yandex.net`: поиск, лайки, `account/status`, OAuth Device Flow, подписанный запрос `get-file-info`, CDN-стримы, AES-CTR-дешифрование, локальное хранилище токена | [github.com/okhsunrog/yamu](https://github.com/okhsunrog/yamu) · [crates.io/crates/yamu](https://crates.io/crates/yamu) |
| **Rune** (Rust, MIT) | Нативный GPU-рендеринг, layout, текст, весны, элементы и аудио-плеер `Player` | [github.com/anomalyco/rune](https://github.com/anomalyco/rune) |

Yamu — самый свежий и полноценный Rust-клиент на момент разработки. Среди альтернатив на GitHub: [MarshalX/yandex-music-api](https://github.com/MarshalX/yandex-music-api) (Python), [K1llMan/Yandex.Music.Api](https://github.com/K1llMan/Yandex.Music.Api) (.NET), [yamusic-tui](https://github.com/DECE2183/yamusic-tui) (Go TUI-клиент).

### Как YAMP работает с API

1. **Гость**: `search` → `get-file-info` (заголовок `x-yandex-music-multi-auth-user-id: 0`) → сервер возвращает `smart_preview` MP3 и подписанные CDN-URL → файл кладётся в кэш → `rune::Player::audio(path)`.
2. **Вход**: `oauth.yandex.ru/device/code` → пользователь подтверждает код на `ya.ru/device` → `oauth.yandex.ru/token` → `account/status` → пара access/refresh-токенов сохраняется в `yamu` credential store (`default`, права `0600`). При необходимости токен обновляется автоматически при следующем запуске.
3. **Полные треки**: `get-file-info` с OAuth-токеном и `user_id` → `normal`-качество (AAC/MP3), при наличии шифрования поток расшифровывается AES-CTR на лету.
4. **Лайки**: `users/{uid}/likes/tracks` → `tracks` батчами → до 150 треков в плейлист.
5. **Обложки**: `coverUri` с размером `200x200` → JPEG декодируется в фоне (`image`) → `Pixels` для LCD.
6. **My Vibe**: `rotor/station/{kind}:{tag}/tracks?settings2=true` (`user:onyourwave`, `mood:*`, `activity:*`) → порция из 4–5 треков. Для продолжения цепочки Rotor принимает в параметре `queue` **ID первого трека предыдущей порции** (не `batchId` — он предназначен только для playback-feedback и даёт `400`). Rotor перекрывает соседние порции, поэтому YAMP дописывает только треки с новыми ID. Набор станций и теги взяты из `rotor/stations/list?language=ru`; у «ДОМА» используется станция `mood:relaxed` («Отдыхаю»), так как отдельной `activity:home` у Яндекса нет.

## Безопасность и токены

Аудит `yamu 0.1.2` (crates.io, sha1 `674adf86…`, сверяется по checksum из `Cargo.lock`) и кода YAMP:

- **Пароль Яндекса не попадает в приложение.** Вход идёт только через OAuth Device Flow: пароль вводится на сайте Яндекса, YAMP получает лишь access/refresh-токен.
- **Куда уходит токен.** В `yamu` заголовок `Authorization: OAuth …` добавляется единственным методом `request_url` и только к запросам на `https://api.music.yandex.net/` (поиск, лайки, `account/status`, `get-file-info`, станции Rotor для My Vibe). Загрузка аудио (`open_audio_stream`) и обложек в YAMP использует отдельные HTTP-клиенты **без** заголовка авторизации, поэтому CDN и сторонние хосты токен не видят.
- **TLS и редиректы.** `reqwest` собран с `rustls` и `rustls-platform-verifier` (системное хранилище сертификатов macOS). При cross-host / cross-scheme редиректе `Authorization` удаляется; `base_url` OAuth и API в YAMP не переопределяются.
- **Хранение.** Токены лежат в `~/Library/Application Support/yandex-music-rs/profiles/default.json` (права `0600`, каталоги `0700`, при чтении права проверяются, запись атомарная). `yamu` не пишет токены в логи: `Debug` для `Client`, `DeviceAuth`, `DeviceCode`, `OAuthToken` и `Credentials` редактирует секреты, `Credentials` затирает строки при `Drop` (`zeroize`).
- **Логи и телеметрия.** YAMP не логирует токены, не показывает их в UI, не отправляет аналитику и не использует встроенный браузер/WebView. Внешне открывается только `https://ya.ru/device` через `Tx::open_url_redacted`. Одноразовый `user_code` устройственного входа показывается в окне и копируется в буфер обмена, чтобы его можно было вставить на странице Яндекса; это не токен доступа.
- **Отмена входа и выход.** `Cancel` и `SIGN OUT` инвалидируют pending-OAuth-поток и удаляют файл профиля; отменённый вход не может позже сохранить токен в фоне. `SIGN OUT` удаляет локальную копию, но не отзывает токен на стороне Яндекса — при подозрении на утечку отзовите доступ приложения в настройках Яндекс ID.

Что остаётся за пределами защиты приложения:

- Файл с токеном **не зашифрован** (Keychain не используется): вредоносный процесс, запущенный от того же пользователя macOS, или root/Full Disk Access может его прочитать; копия может попасть в резервную копию. Это стандартное ограничение CLI-подобного хранилища `yamu`.
- Токен некоторое время находится в памяти процесса (в `yamu::Client` и временных строках) без принудительного затирания при `Drop`; его может прочитать отладчик/дамп памяти с теми же правами.
- Как и любое сетевое приложение, YAMP доверяет системным корневым сертификатам и системному прокси; скомпрометированная ОС или MITM-сертификат в доверенных могут перехватить трафик.
- Проведён ручной аудит исходников `yamu 0.1.2` и кода YAMP; полный аудит Rune и всех транзитивных крейтов не выполнялся, автоматический `cargo audit` не запускался.

## Запуск

Требуется macOS (проверено на Apple Silicon, macOS 26) и Rust `1.99.1` — версия закреплена в `rust-toolchain.toml` и устанавливается `rustup` автоматически.

> Первая сборка Rune из git занимает заметное время (компилируется около 70 крейтов фреймворка); последующие пересборки YAMP длятся считанные секунды. Готовый `target/` уже содержит собранный debug-бинарник.

```bash
# 1. Обычный запуск (нужна сеть; гостевой режим работает сразу)
cargo run

# 2. Рекомендуется для плавного воспроизведения и быстрого старта
cargo run --release

# 3. Офлайн-демо интерфейса (без сети, аккаунта и звука)
cargo run -- --demo
```

При первом запуске приложение ищет сохранённый профиль `yamu` или переменную окружения `YANDEX_MUSIC_TOKEN`. Если их нет, открывается гостевой режим: можно искать и слушать превью. Для полного доступа нажмите **SIGN IN** (кнопка аккаунта в заголовке главного окна или вкладка **LIKED**), откройте `ya.ru/device` и введите код из окна.

> **Код авторизации не приходит по SMS, почте или push.** Яндекс генерирует его и передаёт самому приложению YAMP: после нажатия **SIGN IN** вернитесь в окно YAMP (вкладка LIKED) — там появится крупный зелёный код вида `K7Q4-92MX`. Он также автоматически копируется в буфер обмена и остаётся в окне до истечения срока; кнопка **COPY CODE** копирует его повторно. Вставьте код на странице `ya.ru/device` и нажмите «Отправить» — YAMP сам завершит вход.

### Переменные окружения

- `YANDEX_MUSIC_TOKEN` — готовый OAuth-токен Яндекс Музыки (имеет приоритет над сохранённым профилем).

Кэш аудио находится в `~/Library/Caches/dev.yamp.YAMP/audio` (macOS), настройки — в `~/Library/Application Support/dev.yamp.YAMP/settings.json`. Файл настроек не содержит токенов или других секретов; при его отсутствии или повреждении используются значения по умолчанию (громкость 78 %, без mute/shuffle/repeat, вкладка Search). В `--demo`, тестах и headless-снимках (`--snap`) файл не читается и не изменяется.

## Установка

Готовая сборка **`YAMP-macOS.dmg`** лежит на странице [Releases](https://github.com/pavelfedortsov/yamp/releases/latest): откройте образ и перетащите `YAMP.app` в «Программы». Шрифты и графика встроены в исполняемый файл, больше ничего не нужно.

- **Apple Silicon (arm64)**. Минимальная версия в параметрах сборки — macOS 11. Проверено на macOS 26.
- Приложение подписано ad-hoc, без нотариального заверения Apple. Сверьте результат `shasum -a 256 ~/Downloads/YAMP-macOS.dmg` с SHA-256 в релизе. Если macOS блокирует первый запуск, убедитесь, что доверяете источнику, и разрешите открытие YAMP в «Системных настройках» → «Конфиденциальность и безопасность».

Собрать приложение самостоятельно:

```bash
./scripts/bundle_macos.sh                 # package target/debug/yamp -> dist/YAMP.app
./scripts/bundle_macos.sh --release       # build and package the release binary
./scripts/bundle_macos.sh --release --install  # additionally replace /Applications/YAMP.app
```

Скрипт создаёт `dist/YAMP.app` (бинарник, `Info.plist` и иконка), подписывает его ad-hoc и по флагу `--install` копирует в `/Applications/YAMP.app`, обновляя запись в LaunchServices.

## Управление

| Действие | Мышь | Клавиатура |
| --- | --- | --- |
| Play / Pause | кнопки `PLAY` / `PAUSE`, клик по активной строке | `Space` |
| Stop (пауза и в начало) | кнопка `STOP` | — |
| Следующий / предыдущий | `NEXT` / `PREV` | `N` / `P` |
| Перемотка ±5 с | клик или перетаскивание полосы | `←` / `→` |
| Громкость | ползунок и кнопка динамика | `↑` / `↓`, `M` — mute |
| Shuffle | `SHUFFLE` | `S` |
| Repeat `OFF/ALL/ONE` | `REPEAT` | `R` |
| Следующий / предыдущий эффект | клик по дисплею, `FX` или стрелкам рядом с ним | `V` / `Shift+V` |
| Переключение между четырьмя режимами Cubic Player | | `Q` |
| Развернуть / свернуть визуализацию | кнопка с уголками справа от `FX` | `F`, `Esc` — свернуть |
| Визуализация на весь экран | зелёная кнопка окна macOS, клик по визуализации для выхода | `Shift+F`, `Esc` — выйти |
| Свернуть / развернуть плейлист | `−` / `+` справа в заголовке `YAMP PLAYLIST` | `E` |
| Вкладки Search / Liked / My Vibe | `SEARCH` / `LIKED` / `MY VIBE` | `1` / `2` / `3` |
| Фокус в поиск | клик по полю | `/` |
| Войти | `SIGN IN` / `L` | `L` |
| Меню аккаунта | клик по кнопке аккаунта | `Esc` — закрыть |

Свернув плейлист, можно продолжать слушать музыку и переключать треки. Окно уменьшается до плеера и заголовка плейлиста. Состояние сохраняется в `playlist_collapsed`. Клавиши `1`, `2`, `3` и `/` снова раскрывают плейлист. Однобуквенные команды работают вне поля поиска.

## Проверка и скриншоты

Rune умеет рендерить приложение headless — без окна и дисплея:

```bash
# Основной экран (офлайн-сцена); --chrome рисует на месте нативных traffic lights
cargo run -- --scene demo --snap screenshots/preview.png --scale 2 --chrome

# Вкладка Liked
cargo run -- --scene liked --snap screenshots/liked.png --scale 2 --chrome

# Экран входа с кодом устройства
cargo run -- --scene login --snap screenshots/login.png --scale 2 --chrome

# Меню аккаунта поверх плеера
cargo run -- --scene menu --snap screenshots/menu.png --scale 2 --chrome

# My Vibe: лобби пресетов, активная станция и приглашение войти для гостя
cargo run -- --scene vibe --snap screenshots/vibe.png --scale 2 --chrome
cargo run -- --scene vibe-station --snap screenshots/vibe-station.png --scale 2 --chrome
cargo run -- --scene vibe-guest --snap screenshots/vibe-guest.png --scale 2 --chrome

# Эффекты на всю ширину: classic, aurora, prism, orbit, scope, ridges, cubic, dots, tracker, phase, noel
cargo run -- --scene demo --snap screenshots/orbit.png --script scripts/snap-effects.json --at mark:orbit --scale 2 --chrome

# Тесты UI, анализатора, настроек и транспорта (без сети)
cargo test --bin yamp

# Дополнительно: декодирование и перемотка на локальных аудиофайлах
YAMP_TEST_AUDIO="$HOME/Library/Caches/dev.yamp.YAMP/audio" cargo test --bin yamp local_audio_formats -- --ignored --nocapture

# Живые проверки неофициального API (сеть): поиск, превью, обложка, device code,
# сквозной сценарий «гость → поиск → клик по треку → превью играет в Rune Player»,
# все 30 пресетов My Vibe + продолжение цепочки Rotor (нужен сохранённый профиль или
# YANDEX_MUSIC_TOKEN) и сквозной сценарий «Моя волна → воспроизведение → автодогрузка»
cargo test --bin yamp -- --ignored live_ --nocapture
```

Сцены: `demo`, `liked`, `login`, `guest`, `menu`, `vibe`, `vibe-station`, `vibe-guest`, `default`. В live-режиме (`cargo run`) приложение стартует с поиска `Daft Punk Discovery`; сцена `demo` использует офлайн-фикстуру с процедурными обложками, а `vibe` / `vibe-station` — офлайн-фикстуру станции (реальные запросы к Rotor идут только в live-режиме и в `--ignored` тестах).

Скрипты `scripts/snap-*.json` описывают серию нажатий по времени (`tap` по ключу элемента, `mark` — точка снимка). Так сняты таблица эффектов и компактный режим:

```bash
cargo run -- --scene demo --snap screenshots/orbit.png --script scripts/snap-effects.json --at mark:orbit --scale 2 --chrome
cargo run -- --scene demo --snap screenshots/folded.png --script scripts/snap-folded.json --at mark:folded --scale 2 --chrome
```

Снимки с реальным аккаунтом в репозиторий не входят: в окне видны имя профиля и персональные рекомендации.

## Структура проекта

```
src/
  main.rs      AppSpec, шрифты, сцены, горячие клавиши, тесты
  state.rs     всё состояние и переходы: поиск, OAuth-сценарий, My Vibe, транспорт, плейлист, кэш обложек
  view.rs      весь интерфейс на Rune (два классических окна, LCD, спектр, ползунки, плейлист, My Vibe, вход)
  worker.rs    фоновый tokio-поток: yamu, станции Rotor, загрузка аудио/обложек, AES-CTR, событийный канал
  model.rs     TrackItem, состояния, пресеты My Vibe, форматирование времени, офлайн-фикстуры
  settings.rs  сохранение и восстановление настроек плеера и визуализации
  analyzer.rs  фоновое декодирование, FFT, осциллограмма и история спектра
  visualizer.rs    режимы FX, входные данные шейдера и демо-сигнал
  visualizer.wgsl  11 эффектов для GPU
  graphics.rs  векторные иконки, резервный LED-спектр, процедурные обложки для демо
  theme.rs     палитра Base Skin, типографика, геометрия
assets/fonts/  DSEG7 Classic Bold (SIL OFL 1.1) и текст лицензии
assets/        AppIcon.icns и icon-1024.png — иконка приложения
packaging/     Info.plist для macOS-бандла
scripts/       bundle_macos.sh — сборка YAMP.app и установка в /Applications; snap-vibe-live.json — сценарий live-снимка
```

UI-поток никогда не блокируется: `worker::spawn` поднимает tokio runtime в отдельном потоке, команды идут через `tokio::sync::mpsc`, события — через `std::sync::mpsc`, а `Waker` Rune будит `poll` для перерисовки. Аудиофайлы и обложки декодируются в фоне; на UI-потоке остаются только `Player`, `Pixels` и `Shape`.

## Лицензии

Код YAMP — MIT. Сторонние компоненты: Rune (MIT), yamu (MIT OR Apache-2.0), Symphonia (MPL-2.0), RustFFT (MIT OR Apache-2.0), DSEG7 Classic (SIL OFL 1.1). Текст лицензии шрифта — в `assets/fonts/OFL-DSEG.txt`. Arial — системный шрифт macOS и в репозиторий не входит.
