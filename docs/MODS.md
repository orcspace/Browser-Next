# Моды QBrowser

Мод меняет **что угодно** в браузере: расположение панелей, цвета, размеры, скрытие элементов,
новые кнопки и команды, а также стили и скрипты отдельных сайтов.

Мод — это папка в `mods/` рядом с `QBrowser.exe`:

```
mods/
  my-mod/
    mod.toml      ← описание и настройки мода (обязателен)
    ui.css        ← стили интерфейса браузера
    ui.js         ← скрипт интерфейса браузера
    content.css   ← стили для сайтов из `matches`
    content.js    ← скрипт для сайтов из `matches`
```

Любой из файлов, кроме `mod.toml`, необязателен. Включать, выключать и настраивать моды можно
в **Настройки → Моды**. После правки файлов нажмите там же «Перезагрузить моды».
Готовые примеры лежат в `mods-examples/` — скопируйте нужную папку в `mods/`.

## mod.toml

```toml
name = "Compact Tabs"
description = "Плотный список вкладок"
version = "1.0"
author = "you"
# Для content.css / content.js: на каких сайтах работать. Пусто — на всех.
matches = ["https://www.youtube.com/*", "*://*.reddit.com/*"]

# Настройки, которые появятся в окне настроек.
[[preferences]]
key = "height"
label = "Высота вкладки"
type = "number"        # checkbox | text | number | color | select
default = 28

[[preferences]]
key = "position"
label = "Положение"
type = "select"
options = ["left", "right"]
default = "left"
```

Значения настроек хранятся в `qbrowser.toml`, в секции `[mod_prefs]`:
`"compact-tabs.height" = 32`.

## Как менять интерфейс (ui.css)

Весь интерфейс — обычный HTML. У каждого элемента постоянный `id` или класс:

| Элемент | Селектор |
|---|---|
| Всё окно | `#app` (классы `.collapsed`, `.fullscreen`, `.maximized`, `.overlaid`, `.has-page`) |
| Боковая панель | `#sidebar` |
| Верхняя строка панели | `#toolbar`, кнопки окна `#window-controls` (Mac) / `#window-controls-win` (Windows), навигация `#nav-buttons` |
| Адресная строка | `#urlbar`, `#url-text`, `#url-secure` |
| Закреплённые плитки | `#pinned`, плитка `.tile` (`.active`, `.unloaded`) |
| Кнопка «Новая вкладка» | `#new-tab` |
| Список вкладок | `#tabs`, вкладка `.row.tab` (`.active`, `.unloaded`), `.ico`, `.label`, `.close` |
| Нижняя панель | `#bottombar`, `#btn-settings`, `#btn-extensions`, `#mod-buttons`, `#btn-collapse` |
| Область страницы | `#content` |
| Поиск (Ctrl+T) | `#palette`, `#p-bar`, `#p-input`, `#p-engine`, `#p-results`, `.result` (`.sel`) |
| Настройки | `#settings`, `#s-nav`, `#s-body` |
| Меню, уведомление | `#menu`, `#toast` |

**Страница сайта всегда встаёт ровно в прямоугольник `#content`** (и берёт его `border-radius`).
Поэтому раскладку можно менять одним CSS: панель справа, сверху, плавающей —
сайт подстроится сам.

```css
/* Панель справа */
#app { flex-direction: row-reverse; }

/* Без кнопок окна и без адресной строки */
#window-controls, #urlbar { display: none; }
```

Переменные темы (берутся из конфига, их можно переопределить):

| Переменная | Значение |
|---|---|
| `--gap` | единый отступ: края окна, между панелью и страницей, между блоками |
| `--r`, `--r-in` | скругление страницы и внутренних элементов (вкладки, плитки, кнопки) |
| `--inset` | внутренний отступ текста |
| `--row-h`, `--btn` | высота вкладки и размер кнопки |
| `--accent`, `--accent-soft`, `--accent-text` | акцентный цвет, его мягкий фон и цвет текста на нём |
| `--bg`, `--bg-solid`, `--text`, `--muted`, `--faint`, `--hover`, `--active`, `--line`, `--panel` | цвета |
| `--sidebar-w`, `--sidebar-collapsed-w`, `--font` | ширина панели и шрифт |

Текущая тема: `html[data-style="transparent"]` или `html[data-style="dark"]`,
кнопки окна: `html[data-controls="mac"]` или `html[data-controls="windows"]`.

Настройки модов доступны в CSS:

```css
.row.tab { height: calc(var(--mod-compact-tabs-height) * 1px); }
html[data-mod-compact-tabs-position="right"] #app { flex-direction: row-reverse; }
```

Имя: `--mod-<папка>-<ключ>` / `data-mod-<папка>-<ключ>` (строчными буквами, `_` и прочие
символы заменяются на `-`).

## Как добавлять поведение (ui.js)

В `ui.js` доступны `MOD` (имя папки), `pref(key)` (значение настройки) и объект `QB`:

| API | Что делает |
|---|---|
| `QB.state` | `{ tabs, active, config, meta, layout }` — текущее состояние |
| `QB.on(type, fn)` | подписка на события: `tabs`, `config`, `meta`, `layout`, `palette`, `action`, … |
| `QB.open(url, newTab = true)` | открыть адрес |
| `QB.action(name)` | выполнить действие: `new_tab`, `close_tab`, `pin_tab`, `toggle_sidebar`, `fullscreen`, `next_tab`, … |
| `QB.addCommand({ title, hint, icon, run })` | команда в палитре (Ctrl+Shift+P или `>` в поиске) |
| `QB.addButton({ id, title, icon, svg, onClick, where })` | кнопка в `bottombar` или `toolbar` |
| `QB.toast(text)` | уведомление |
| `QB.openPalette(mode, text)` | открыть поиск (`new`, `current`, `command`) |
| `QB.openSettings(page)` | открыть настройки |
| `QB.showMenu(x, y, items)` | контекстное меню `[{ icon, label, run }]` |
| `QB.setConfig(section, key, value)` | изменить `qbrowser.toml` |
| `QB.send(cmd, data)` | низкоуровневая команда ядру |
| `QB.relayout()` | пересчитать положение страницы после своих изменений DOM |
| `QB.icons`, `QB.icon(name, size)` | встроенные иконки Lucide |

Свои горячие клавиши: добавьте в `[keys]` конфига `my_action = "Ctrl+Shift+K"` и обработайте:

```js
QB.on("action", (m) => { if (m.name === "my_action") QB.toast("Привет!"); });
```

## Моды для сайтов (content.css / content.js)

Подключаются на сайтах из `matches` (шаблоны с `*`) при открытии вкладки.
`content.js` выполняется в начале загрузки страницы — для работы с DOM используйте
`document.addEventListener("DOMContentLoaded", …)`.

```css
/* mods/youtube-clean/content.css */
ytd-reel-shelf-renderer { display: none !important; }
```
