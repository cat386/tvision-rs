# tvision-rs

**Русский:** [README.ru.md](README.ru.md)

A Rust port of the **Turbo Vision** text UI library ([magiblot/tvision](https://github.com/magiblot/tvision)), originally written in C++.

* **No external crate dependencies** — terminal I/O is implemented inside the library, like the original `source/platform`;
* **Linux / macOS / BSD** (termios + ANSI) and **Windows 10+** (Console API + VT sequences);
* Mouse, Unicode (Cyrillic, wide characters; cursor and editing by whole grapheme clusters — Unicode 17, UAX #29);
* 16-color palettes from the original, **256 xterm colors** (`color::attr256`, themes, 256-color picker in `ColorDialog`) and **TrueColor** — 24-bit RGB with fallback to 256 and 16 colors (`color::rgb`);
* Default theme: [gruvbox](https://github.com/morhetz/gruvbox) (`color::palettes::GRUVBOX`; classic `APP_COLOR` is used on 16-color terminals);
* Source comments are mostly in Russian; UI strings can be switched with `locale::set_language`.

## Installation

Add the crates.io package with `cargo add cat386-tvision`. Import the library
as `tvision`, for example `use tvision::*;`.

## Documentation

The **[user guide](docs/guide/README.md)** ([single PDF](https://github.com/cat386/tvision-rs/blob/main/docs/tvision-rs-guide.pdf)) is written in Russian: seventeen lessons from a blank program to JSON/SQLite/CSV apps, Qt-style layouts, the TVCreator form designer, themes, application settings, and the property inspector — each with a runnable example (`cargo run --example learn_…` for lessons 1–8).

Broader topic chapters live under [`docs/`](docs/README.md): quick start, architecture, events, custom views, windows, menus, dialogs and controls, validation, the editor, standard dialogs, colors, platform, locale, testing, porting from C++/Pascal, constants, file panels, `TreeView`, a [source map](docs/19-sources.md) of every file under `src/`, plus [Unicode graphemes](docs/unicode.md), [EventProxy](docs/event-proxy.md), [editor highlighting and diagnostics](docs/editor-syntax.md), [TimePicker and DurationEdit](docs/time-fields.md), [TrueColor](docs/truecolor.md) and the [interactive terminal](docs/interactive-terminal.md). Per-type API reference: `cargo doc --open`.

## Running examples

[Widget examples and usage scenarios (Russian)](docs/examples.md). The [bar widgets example](examples/bar_widgets.rs) embeds controls in both the menu and status line. The [menu guide](docs/06-menus.md#однострочные-контейнеры) shows how to update a status label from either Apply button.

```
cargo run --example hello   # port of hello.cpp
cargo run --example demo    # windows, menu, dialog with all controls, list, context menu
cargo run --example tvedit  # port of tvedit: multi-window file editor
cargo run --example tvhc -- examples/demohelp.txt hc.rs   # help compiler check + HC_* constants
cargo run --example progress  # progress bars: copy, background thread, all bar styles
cargo run --example json_parse  # JSON in editor: validate, jump to error, format, minify
cargo run --example json_table -- examples/data/books.json  # JSON file in a table: sort, record dialog
cargo run --example json_load   # large JSON load in a thread with ProgressBar and cancel
cargo run --example table   # table: virtual million rows, edit, sort, dialog
cargo run --example table_cell_widgets  # cell widgets, popup editors, details pane (F4)
cargo run --example table_proxy  # reusable filter/sort proxy, source-row mapping and editing
cargo run --example tree_table   # tree with columns: expand/collapse, sibling sorting, cell editing
cargo run --example log_view     # bounded structured log: severity, search filter, pause/follow
cargo run --example colors  # 256 colors: xterm palette, gruvbox/classic themes, ColorDialog, 16 vs 256 mode
cargo run --example truecolor     # RGB gradient; F2 auto, F3 RGB, F4 256, F5 16 colors
cargo run --example unicode       # grapheme clusters in Editor and InputLine: emoji, flags, combining marks
cargo run --example event_proxy   # a background thread posts messages to LogView via EventProxy
cargo run --example editor_syntax # Rust highlighting and diagnostics in the editor
cargo run --example time_fields   # time-of-day and duration fields: TimePicker, DurationEdit
cargo run --example new_widgets   # Switch, SegmentedControl, Badge, SearchField and other new widgets
cargo run --example bar_widgets   # gauge, counter and button in the menu bar and status line
cargo run --example input_controls # Combo, InputLong, multi-state checks, Memo: input and results
cargo run --example wizard         # form wizard: validation, back, finish and cancel
cargo run --example lines_and_text # Line, themed colored text, resizable HBox/VBox
cargo run --example interactive_terminal  # shell in a window: PTY on Linux, ConPTY on Windows
cargo run --example learn_01_hello   # … learn_08_todo — programs for the tutorial lessons
cargo run --example guide_contacts  # tutorial app: table, validated dialog, files
cargo run --example mvc_contacts    # same on MVC scaffolding: JSON records (or SQLite: --features sqlite -- file.db)
cargo run --example mvc_todo        # tasks: custom model commands (F5 done), summary in title
cargo run --example mvc_books       # books: custom window, status line, Ctrl+F search, F9 stats
cargo run --example mvc_csv         # warehouse in CSV: custom Storage impl
cargo run --example sqlite_query --features sqlite  # SQL console: query on top, table below
cargo run --example sql_contacts --features sqlite  # tvision::sql: search, cell editing, Ctrl+S saves in a transaction
cargo run --example sql_console --features sqlite   # tvision::sql: SQL console, file database read in a background thread
cargo run --example json_settings   # app settings in JSON: defaults, preserve unknown keys
cargo run --example layout_demo     # Qt-style layouts: HBox, VBox, Grid, Form, stretches — no manual coords
cargo run --example themes          # themes from themes/: menu, F3 preview picker
cargo run --example treeview  # TreeView: lazy FS tree, edit, JSON, checkboxes
cargo run --example lfm     # dual-panel file manager (lfm-inspired): tabs, F5/F6/F8 + progress, PowerCLI
cargo run --example three_panes  # window split by joined Line separators: tree, table, input line
cargo run --example tabs         # TabView: settings dialog with tabs, disabled tab, TAB_CHANGED
cargo run --example splitter     # Splitter: panes resized with mouse/keys, min sizes, joined lines
cargo run --example command_palette  # CommandPalette: Ctrl+P fuzzy search over menu commands, custom palette
cargo run --example gallery      # Slider, DatePicker, autocomplete, password, charts, spinner, breadcrumbs, toasts, tooltips, timers, HexView, DiffView
cargo run --example propgrid     # inspector: PropertyGrid, Toolbar, SpinBox, wizard (guide lesson 17)
cargo run --example app_settings # standard Settings dialog, settings file next to the executable
cargo run --example markdown -- README.md  # MarkdownViewer: F3 opens a file
cargo run --example tvdemo  # full tvdemo port: calculator, calendar, puzzle, ASCII, file viewer…
cargo test --all-targets    # all tests, including tvdemo example tests
cargo test --all-targets --features sqlite  # plus SQLite (system libsqlite3 required)
cargo test -p tvcreator     # TVCreator form designer
cargo test -p tvtheme       # theme editor
cargo test                  # headless terminal tests
```

The **[Qwen Agent](examples/qwen-agent/README.md)** example is a chat UI for Qwen via Model Studio API: conversation list, message history, multi-line input, connection settings. Requires `curl` and `DASHSCOPE_API_KEY`. From the repo root:

    cargo run --release --manifest-path examples/qwen-agent/Cargo.toml

The [torrent client](examples/torrent-client/README.md) example is a download list, log, and dialogs on tvision. librqbit performs the transfer; it is a separate package, so the library stays dependency-free. The first build is slow.

    cargo run --manifest-path examples/torrent-client/Cargo.toml

## Ported from C++

| C++ (tvision) | Rust (this crate) |
|---------------|-------------------|
| `TPoint`, `TRect` | `Point`, `Rect` |
| `TDrawBuffer`, `TScreenCell` | `DrawBuffer`, `Cell`, `ScreenBuffer` |
| `TEvent`, `kbXXX`, `cmXXX` | `Event`, `KeyEvent`, modules `kb`, `cm` |
| `TView` | trait `View` + `ViewState` |
| `TGroup` | `Group` |
| `TProgram`, `TApplication` | `Program` + trait `AppHandler` |
| `TDesktop`, `TBackground` | `Desktop`, `Background` (pattern, cascade) |
| `TWindow`, `TFrame` | `Window`, `Frame` |
| `TMenuBar`, `TMenuBox`, `TMenuPopup` | `MenuBar`, `MenuSession`, `Menu`, `MenuItem` |
| `TStatusLine`, `TStatusDef`, `TStatusItem` | `StatusLine`, `StatusDef`, `StatusItem` |
| `TDialog` | `Dialog` |
| `TButton` | `Button` |
| `TStaticText`, `TLabel` | `StaticText`, `Label` |
| `TInputLine` | `InputLine` (selection, clipboard, validators) |
| `TCheckBoxes`, `TRadioButtons` | `Cluster::check_boxes`, `Cluster::radio_buttons` |
| `TScrollBar` | `ScrollBar` |
| `TListViewer`, `TListBox` | `ListBox` (multi-column) |
| — (extension) | `Table` — data model, edit, sort, frozen columns |
| — (extension) | `ProgressBar`; `Program::exec_dialog_idle` — modal UI + background work |
| — (extension) | `TreeView` — lazy load, tri-state checks, quick search, in-place edit |
| — (extension) | `FilePanel`, `DualPanel`, `fileops` — file panels (lfm-style) and threaded ops |
| — (extension) | `TimePicker`, `DurationEdit` — time of day and HH:MM:SS duration |
| — (extension) | `InteractiveTerminal`, `pty::PtySession` — a real shell in a window (Linux PTY, Windows ConPTY) |
| — (extension) | `EventProxy` — events from background threads with UI wake-up |
| `messageBox`, `inputBox` | `message_box`, `message_box_rect`, `input_box` |
| `platform/*` | `platform::{unix, windows, ansi}` |
| `TValidator`, … | trait `Validator`, `PictureValidator`, `FilterValidator`, `RangeValidator`, `StringLookupValidator` |
| `THistory`, `THistoryWindow`, `historyAdd` | `History`, `HistoryWindow`, `history_add` |
| `TScroller`, `TTerminal` | `Scroller`, `Terminal` |
| `TEditor`, `TMemo`, `TFileEditor` | `Editor`, `Memo`, `FileEditor` (undo stack, find/replace) |
| `TEditWindow`, `TIndicator` | `EditWindow`, `Indicator` |
| `TFileDialog`, `TFileList`, `TFileInfoPane` | `FileDialog`, `FileList`, `FileInfoPane` |
| `TChDirDialog`, `TDirListBox` | `ChDirDialog`, `DirListBox` |
| `TOutlineViewer`, `TOutline`, `TNode` | `Outline`, `Node` |
| `TColorDialog`, … | `ColorDialog`, `ColorSelector`, `ColorDisplay`, `ColorGroup`, `ColorItem` |
| `TMonoSelector` | `MonoColorSelector`, `MonoColorDialog` |
| — (extension) | `Wizard`, `WizardDialog` — stepped dialog with Back / Next / Finish |
| — (extension) | `PropertyGrid` — name/value inspector (text, bool, enum); `cm::PROPGRID_*` |
| — (extension) | `SpinBox` — numeric up/down field; `cm::SPINBOX_CHANGED` |
| — (extension) | `Toolbar` — one-line row of commands (for editors / TV Studio) |
| — (extension) | `Gauge`, `Rating` — level bar with thresholds; star rating (`cm::RATING_CHANGED`) |
| — (extension) | `Switch`, `SegmentedControl` — on/off switch and segmented choice |
| — (extension) | `Badge`, `SearchField`, `FilePickerField` — status chip, search box, path picker |
| — (extension) | `ValidationSummary`, `Hyperlink`, `Timeline`, `Accordion` — form errors, link, event list, sections |
| — (extension) | `BarWidgets` — compact controls in the menu bar and status line |
| `THelpFile`, … | `HelpFile`, `HelpTopic`, `HelpViewer`, `HelpWindow` |
| `tvhc` tool | `tvhc` example (check + `HC_*` constants) |
| `TMultiCheckBoxes` | `Cluster::multi_check_boxes` |
| `TInputLong`, `TColoredText`, `TCombo` | `InputLong`, `StaticText::colored`, `Combo` |
| `TColorAttr`, `TColorXTerm` | `Attr` (`u64`): BIOS, 256 xterm colors and TrueColor |

## Data: JSON, SQLite, MVC

Extensions beyond original Turbo Vision:

* `tvision::json` — parse/write JSON (line/column errors, parse progress for progress bars);
* `tvision::sqlite` — SQLite via system `libsqlite3` (feature flag `sqlite`):
  `cat386-tvision = { version = "0.5", features = ["sqlite"] }`;
* `tvision::sql` — database layer modelled on Qt SQL (same `sqlite` feature): `Database`, `Query` with `?`/`:name` parameters, typed `Row::get`, `Transaction` with savepoints, `SqlQueryModel` / `SqlTableModel` for `Table`, `QueryJob` for background reads, pluggable `Driver`;
* `tvision::mvc` — model, table window, controller: define `Schema` / `Field`, get table + edit dialog with validation and per-change persistence to JSON or SQLite (`open_storage` picks backend by file extension). Lessons: [11. MVC](docs/guide/11-mvc.md), [12. Recipes](docs/guide/12-data-recipes.md) (Russian).

Still **zero external crates**.

## Qt-style layouts

Module `tvision::layout`: `HBox`, `VBox`, `Grid`, `Form`, stretches (`stretch`, `Spacer`), size policies (`Fixed`, `Preferred`, `Expanding`, …), margins and spacing. Widgets use `Rect::default()`; `Window::set_layout` places and reflows them on resize; `adjust_size` sizes the window to content. Custom views implement `size_hint` and `size_policy`. Lesson: [13. Layouts](docs/guide/13-layouts.md).

## TVCreator — form designer

[`tools/tvcreator`](tools/tvcreator/README.md) is a Qt Creator / Designer–style IDE: widget palette, object tree, live canvas, property editor, undo, preview. Forms are `.tvui` (JSON) and codegen to Rust (like `.ui` + `uic`): struct with widget ids and a `create()` that builds the window with layouts.

```text
cargo run -p tvcreator                                     # IDE
cargo run -p tvcreator -- tools/tvcreator/forms/login.tvui # open sample
cargo run -p tvcreator -- --gen form.tvui -o form.rs       # codegen only
cargo run -p tvcreator -- --gen-include form.tvui -o include.rs  # for include!
cargo run -p tvcreator --example generated_forms           # forms in an app
```

Lesson: [14. TVCreator](docs/guide/14-tvcreator.md).

## TV Studio

**[TV Studio](https://github.com/cat386/tvstudio)** — a full visual IDE for tvision-rs (Turbo Pascal / Delphi style): paint forms with the mouse, edit the application tree and menus, generate Rust, edit code in the built-in editor, build and run from the IDE. Projects are stored in `.tvsp` files — see the [Qwen agent project file](examples/qwen-agent/qwen-agent.tvsp) for an example. TV Creator above is a focused `.tvui` designer and codegen tool; TV Studio adds the whole project workflow (workspace, build integration, forms, and sources in one environment).

## Themes and tvtheme

A theme is the app palette (135 entries) in a `.tvtheme` file.
[`tools/tvtheme`](tools/tvtheme/README.md) edits it with live preview: color groups, 16- and 256-color grids, undo, Rust export. In apps: `app.load_theme("theme.tvtheme")`, `theme::choose_theme` for interactive pick, or env `TVISION_THEME`. Samples in `themes/`.

```text
cargo run -p tvtheme -- themes/sea.tvtheme                     # editor
TVISION_THEME=themes/matrix.tvtheme cargo run --example themes # theme without code
```

Lesson: [15. Themes](docs/guide/15-themes.md).

### Application settings

`tvision::settings` provides a standard Settings dialog (theme with live preview, terminal colors, desktop pattern, language, window layout at startup, mouse) and a `<program>.settings.json` file **next to the executable**. Load at startup, capture window positions on exit:

```rust,ignore
let path = Settings::default_path();
let mut settings = Settings::load_or_default(&path);
settings.apply_language();
let mut app = Program::with_terminal(Some(menu()), Some(status()))?;
settings.apply(&mut app).ok();
open_windows(&mut app);
settings.restore_windows(&mut app);
app.run(&mut handler);
settings.capture_windows(&app);
settings.save(&path).ok();
```

Example: `cargo run --example app_settings`. Lesson: [16. Settings](docs/guide/16-settings.md).

## Not yet ported

* `TStreamable` / resource streams;
* non–UTF-8 encodings in the editor (such a file opens with invalid bytes replaced by `�`, but the editor refuses to overwrite it — use Save As).

## System clipboard

`Ctx::clipboard` talks to the OS clipboard (input lines and editor: Ctrl+Ins / Shift+Ins / Shift+Del):

| OS | Mechanism |
|----|-----------|
| Windows | WinAPI `CF_UNICODETEXT` |
| macOS | `pbcopy` / `pbpaste` |
| Linux / BSD, Wayland | `wl-copy` / `wl-paste` |
| Linux / BSD, X11 | `xclip` or `xsel` |
| none of the above (e.g. SSH) | copy via terminal OSC 52; paste from internal fallback buffer |

## tvdemo

`examples/tvdemo/` ports the full demo: ≡ menu (Alt+Space), About, Puzzle, Calendar, ASCII table, Calculator, Event Viewer (Alt+0), file viewer, change directory, DOS shell, mouse/color/pattern settings, desktop save/restore, clock and memory meter, F1 context help from `demohelp.txt`. Differences: “Video mode” switches palettes (color / B&W / mono), not 25/43 rows; desktop state is a simple text format, not `TStreamable` streams.

Library additions for this demo: `Program::dos_shell`, `double_delay`, `reverse_buttons`, `event_monitor` + `View::monitor_event`, `Ctx::with_program`, `Desktop::set_pattern`, `platform::time`, `Menu::submenu_key`, `Menu::help`.

## Help files

Help sources use the `tvhc` text format (`examples/demohelp.txt`) — no binary `.hlp`:

```rust
let help = Rc::new(HelpFile::parse(include_str!("demohelp.txt"))?);
let ctx = app.help_ctx();
app.exec_dialog(HelpWindow::new(help.clone(), ctx));
```

`Program::palette` is a plain `Vec<Attr>` (`Attr` = `u64`: BIOS, 256 xterm colors and TrueColor); `ColorDialog` edits it. Persist it as a `.tvtheme` file (`theme::Theme`, `app.load_theme`) or however you like.

## Modal dialogs from views

In C++, views called `owner->execView(dialog)` or `messageBox(...)` from `handleEvent`. Here use `ctx.exec(Box::new(dialog), Some(self.vs.id), tag)`; the result arrives in `View::exec_result(tag, cmd, view, ctx)`. Used for validator prompts, history window, “Save changes?”, editor find/replace. `View::valid(cmd, ctx)` receives `Ctx` too.

## Main difference from C++

C++ views hold an `owner` pointer and call it directly (`setCurrent`, `message`, `destroy`). Rust views **do not know their owner**: they enqueue requests on `Ctx` (`ctx.select(id)`, `ctx.message(cmd, info)`, `ctx.close(id)`), and the owner handles them after `handle_event` returns. Modal dialogs are usually started from `AppHandler`: `let (cmd, dlg) = app.exec_dialog(dlg);`.

## Minimal example

```rust
use tvision::*;

struct App;
impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if ev.command() == Some(cm::NEW) {
            message_box(app, "\x03Hello!", mf::INFORMATION | mf::OK_BUTTON);
            ev.clear();
        }
    }
}

fn main() -> std::io::Result<()> {
    let menu = Menu::new().submenu("~F~ile", Menu::new()
        .item_key("~H~ello", cm::NEW, kb::F2, "F2")
        .item_key("E~x~it", cm::QUIT, kb::ALT_X, "Alt-X"));
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt-X~ Exit", kb::ALT_X, cm::QUIT)])];
    Program::with_terminal(Some(menu), Some(status))?.run(&mut App);
    Ok(())
}
```

Hotkeys work across keyboard layouts: on Windows, Alt+letter arrives as the physical key’s Latin letter; menus, labels, buttons, and clusters match hotkeys using QWERTY ↔ ЙЦУКЕН pairs. Built-in library strings (message boxes, file dialogs) can be shown in Russian with `locale::set_language(locale::Language::Ru)`.

### Agent Harness

[Full agent example](examples/agent-harness/README.md): Qwen / OpenAI-compatible API chat, tools for files, shell, web, Playwright, Windows UI Automation, action confirmations, SQLite run log.

```bash
cargo run --manifest-path examples/agent-harness/Cargo.toml
```

### Markdown viewer

`MarkdownViewer` renders Markdown with wrapping, vertical scroll, and styling for headings, quotes, lists, code, and links.

```bash
cargo run --example markdown -- README.md
```

Without a path, a built-in demo document opens. F3 opens a `.md` file (UTF-8, up to 4 MiB); arrows and PgUp/PgDn scroll; Home/End jump to ends; the window is resizable and reflows text.

```rust
use tvision::*;
let mut window = Window::new(Rect::new(0, 0, 80, 24), "Document", 0);
let scroll = window.standard_scroll_bar(true);
let viewer = MarkdownViewer::new(Rect::new(1, 1, 79, 23), "# Title\n**Markdown** text", Some(scroll));
window.add(viewer);
```

`set_markdown(&str)` replaces the document and resets scroll; `markdown()` returns source after stripping control characters. Supported subset: ATX headings, lists, block quotes, fenced code, horizontal rules, basic emphasis, inline links (URL shown next to label). Not supported: nested inline markup, tables, setext headings, reference links; HTML/images are not executed; links are not opened.
