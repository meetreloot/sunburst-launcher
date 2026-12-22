# Changelog

The section of a version is copied to its GitHub release notes.

## 0.0.4

> **About 0.1.0:** that version number was published by mistake. It should have been **0.0.3f1**. The correct order is 0.0.3 → 0.0.3f1 (released as 0.1.0) → 0.0.4.
>
> **If you have 0.1.0, install 0.0.4 manually** over it: the launcher treats 0.1.0 as the newer version and will not offer this update. Your settings are kept.

### New

- Window can be resized by dragging any edge or corner
- Complete Russian translation: errors, file dialog, tooltips and installer. The language is chosen from Windows on the first launch
- The version under the game title is now labelled as the launcher version
- Game auto-detection looks in common folders and runs again if the game file disappears
- `assets.zip` with all launcher assets is attached to every release
- MIT license file

### Fixed

- Self-update did not work at all: every HTTPS request failed
- Update could hang forever on a stalled connection
- Portable version installed a second copy instead of updating itself
- Update errors were hidden behind the update window
- "Path set" was shown even when the game file was missing
- Games that require administrator rights did not start
- Portable version closed silently when WebView2 was missing
- "Play" lost its translation after a failed launch
- Settings did not fit into a small window
- Hidden buttons could be pressed from the keyboard
- Window size and position were lost when closing a minimized window

### Next: 0.0.5

The launcher will be able to download the latest version of the game and update it when a new one comes out.

### По-русски

> **О версии 0.1.0:** этот номер появился по ошибке, версия должна была называться **0.0.3f1**. Правильный порядок: 0.0.3 → 0.0.3f1 (вышла как 0.1.0) → 0.0.4.
>
> **Если у вас стоит 0.1.0, установите 0.0.4 вручную** поверх неё: лаунчер считает 0.1.0 более новой и сам обновление не предложит. Настройки сохранятся.

**Новое**

- Размер окна меняется за любой край и угол
- Полный русский перевод: ошибки, выбор файла, подсказки и установщик. При первом запуске язык берётся из Windows
- Под названием игры подписано, что это версия лаунчера
- Автопоиск ищет игру в обычных папках и запускается снова, если файл игры пропал
- В каждом релизе есть `assets.zip` со всеми ассетами лаунчера
- Добавлена лицензия MIT

**Исправлено**

- Самообновление не работало совсем: все HTTPS-запросы завершались ошибкой
- Обновление могло зависнуть навсегда при плохой связи
- Portable-версия ставила вторую копию вместо обновления самой себя
- Ошибки обновления были не видны за окном обновления
- «Путь указан» показывался, даже если файла игры нет
- Игра, которой нужны права администратора, не запускалась
- Portable-версия молча закрывалась, если нет WebView2
- Кнопка «Играть» теряла перевод после неудачного запуска
- Настройки не помещались в маленькое окно
- Скрытые кнопки можно было нажать с клавиатуры
- Размер и позиция окна терялись, если закрыть его свёрнутым

**Дальше: 0.0.5**

Лаунчер сможет скачивать последнюю версию игры и обновлять её при выходе новой.

## 0.0.3f1

Published as 0.1.0 by mistake: self-update, game auto-detection, English and Russian UI, saved window position, signed releases.

## 0.0.3

First public release.
