//! Программа (`TProgram` / `TApplication`): корень дерева представлений,
//! главный цикл событий, модальное выполнение диалогов, меню.
//!
//! ```no_run
//! use tvision::*;
//!
//! struct App;
//! impl AppHandler for App {
//!     fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
//!         if ev.command() == Some(cm::NEW) {
//!             let w = Window::new(Rect::new(5, 3, 45, 15), "Окно", 1);
//!             app.insert_window(w);
//!             ev.clear();
//!         }
//!     }
//! }
//!
//! fn main() -> std::io::Result<()> {
//!     let menu = Menu::new().submenu("~F~ile", Menu::new().item_key("~N~ew", cm::NEW, kb::F2, "F2"));
//!     let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Exit", kb::ALT_X, cm::QUIT)])];
//!     let mut app = Program::with_terminal(Some(menu), Some(status))?;
//!     app.run(&mut App);
//!     Ok(())
//! }
//! ```

use std::time::{Duration, Instant};

use crate::color::{palettes, Attr};
use crate::drawbuf::ScreenBuffer;
use crate::event::{cm, Event, Info, Message, MouseEvent};
use crate::geometry::{Point, Rect};
use crate::group::Group;
use crate::platform::{default_backend, Backend, RawEvent};
use crate::view::{sf, Ctx, DrawCtx, Phase, Request, View, ViewId};
use crate::widgets::desktop::Desktop;
use crate::widgets::menu::{Menu, MenuBar, MenuOutcome, MenuSession};
use crate::widgets::statusline::{StatusDef, StatusLine};
use crate::widgets::window::wf;
use crate::widgets::{layout_toasts, Toast, ToastLevel, Tooltip, DEFAULT_TOOLTIP_COLOR, DEFAULT_TOOLTIP_DELAY};
use std::collections::HashMap;

mod dispatch;
mod draw;
mod input;
mod notify;
#[cfg(test)]
mod redraw_tests;
mod run;

/// Обработчик событий приложения — то, что в C++ было переопределённым
/// `TApplication::handleEvent` и `idle`. Получает доступ ко всей программе,
/// поэтому отсюда можно открывать диалоги (`exec_view`) и окна.
pub trait AppHandler {
    /// Событие, которое не обработали представления (обычно — команды меню).
    fn handle_event(&mut self, _app: &mut Program, _ev: &mut Event) {}
    /// Вызывается, когда событий нет (`idle`).
    fn idle(&mut self, _app: &mut Program) {}
}

/// Обработчик «ничего не делать».
pub struct NoHandler;
impl AppHandler for NoHandler {}

/// Интервал двойного щелчка по умолчанию (`doubleDelay`).
pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// Обработчик событий, не обработанных модальным окном (см. [`Program::modal_hook`]).
pub type ModalHook = Box<dyn FnMut(&mut Program, &mut Event)>;
/// Функция простоя модального цикла: может вернуть команду завершения.
type IdleFn<'a> = &'a mut dyn FnMut(&mut Program, ViewId) -> Option<u16>;

pub struct Program {
    /// Корневая группа: рабочий стол, строка состояния, строка меню.
    pub group: Group,
    /// Контекст событий (очередь, команды, буфер обмена...).
    pub ctx: Ctx,
    backend: Box<dyn Backend>,
    proxy: crate::EventProxy,
    proxy_events: std::sync::mpsc::Receiver<Event>,
    proxy_streak: usize,
    screen: ScreenBuffer,
    last_redraw: Option<Instant>,
    idle_redraw_interval: Option<Duration>,
    /// Палитра приложения: по умолчанию [`palettes::GRUVBOX`]; классическая
    /// цветная — [`palettes::APP_COLOR`], а также ч/б и монохромная.
    /// Палитру можно менять во время работы (см. [`crate::ColorDialog`]).
    pub palette: Vec<Attr>,
    pub desktop_id: ViewId,
    pub menu_bar_id: Option<ViewId>,
    pub status_line_id: Option<ViewId>,
    /// Открытое меню.
    menu: Option<MenuSession>,
    /// Модальные представления (вершина — текущее).
    modal_stack: Vec<ViewId>,
    // Состояние мыши для превращения «сырых» событий в нажатия/отпускания.
    mouse_buttons: u8,
    last_mouse: MouseEvent,
    last_click: Option<(Instant, Point)>,
    running: bool,
    /// Интервал двойного щелчка (`TEventQueue::doubleDelay`).
    pub double_delay: Duration,
    /// Поменять местами левую и правую кнопки мыши (`TEventQueue::mouseReverse`).
    pub reverse_buttons: bool,
    /// Представление, которому показываются все события (как `printEvent`
    /// в `tvdemo`): у него вызывается `View::monitor_event`.
    pub event_monitor: Option<ViewId>,
    /// Обработчик событий, которые не обработало модальное окно (во время
    /// `exec_view` обычный [`AppHandler`] не вызывается). Через него можно,
    /// например, показывать справку по F1 или открывать вложенные диалоги
    /// по командам кнопок модального окна.
    pub modal_hook: Option<ModalHook>,
    /// Показанные уведомления (см. [`Program::notify`]).
    toasts: Vec<Toast>,
    /// Подсказки, заданные через [`Program::set_tooltip`].
    tooltips: HashMap<ViewId, String>,
    /// Сколько держать мышь неподвижно до показа подсказки.
    pub tooltip_delay: Duration,
    /// Цвет подсказок.
    pub tooltip_color: Attr,
    /// Где и с какого момента мышь стоит на месте.
    hover: Option<(Point, Instant)>,
}

impl Program {
    /// Создаёт программу в настоящем терминале.
    ///
    /// Палитра — [`palettes::GRUVBOX`]; если терминал умеет только 16
    /// цветов ([`crate::color::color_mode`]), — классическая
    /// [`palettes::APP_COLOR`]: в 16 цветах оттенки gruvbox сливаются.
    pub fn with_terminal(menu: Option<Menu>, status: Option<Vec<StatusDef>>) -> std::io::Result<Self> {
        let mut app = Program::new(default_backend()?, menu, status);
        if crate::color::color_mode() == crate::color::ColorMode::Ansi16 {
            app.palette = palettes::APP_COLOR.to_vec();
        }
        // Тема из переменной окружения TVISION_THEME (путь к .tvtheme).
        // Ошибку не показываем — программа просто остаётся в своих цветах;
        // проверить файл можно через `load_theme`.
        if let Ok(path) = std::env::var(crate::theme::THEME_ENV) {
            if let Ok(t) = crate::theme::Theme::load(&path) {
                app.set_theme(&t);
            }
        }
        Ok(app)
    }

    /// Подключить тему: палитра приложения меняется сразу, со следующей
    /// перерисовки.
    pub fn set_theme(&mut self, theme: &crate::theme::Theme) {
        self.palette = theme.palette.clone();
        self.request_redraw();
    }

    /// Прочитать тему из файла `.tvtheme` и подключить.
    pub fn load_theme(&mut self, path: impl AsRef<std::path::Path>) -> Result<crate::theme::Theme, String> {
        let t = crate::theme::Theme::load(path)?;
        self.set_theme(&t);
        Ok(t)
    }

    /// Создаёт программу с заданным терминалом (например, `HeadlessBackend` для тестов).
    /// Аналог конструктора `TProgram` с `initMenuBar`, `initStatusLine`, `initDesktop`.
    pub fn new(backend: Box<dyn Backend>, menu: Option<Menu>, status: Option<Vec<StatusDef>>) -> Self {
        let size = backend.size();
        let (proxy, proxy_events) = crate::EventProxy::channel(backend.waker());
        let mut group = Group::new(Rect::new(0, 0, size.x, size.y));
        group.vs.state = sf::VISIBLE | sf::SELECTED | sf::FOCUSED | sf::ACTIVE | sf::MODAL | sf::EXPOSED;

        let top = if menu.is_some() { 1 } else { 0 };
        let bottom = if status.is_some() { size.y - 1 } else { size.y };

        let desktop_id = group.add(Desktop::new(Rect::new(0, top, size.x, bottom)));
        let status_line_id = status.map(|defs| group.add(StatusLine::new(Rect::new(0, size.y - 1, size.x, size.y), defs)));
        let menu_bar_id = menu.map(|m| group.add(MenuBar::new(Rect::new(0, 0, size.x, 1), m)));

        let mut ctx = Ctx::new();
        ctx.screen_size = size;
        if backend.system_clipboard() {
            ctx.clipboard = crate::platform::clipboard::Clipboard::system();
        }
        // Команды окон запрещены, пока нет активного окна (`initCommands`).
        for c in [cm::ZOOM, cm::CLOSE, cm::RESIZE, cm::NEXT, cm::PREV] {
            ctx.disable_command(c);
        }

        Program {
            group,
            ctx,
            backend,
            proxy,
            proxy_events,
            proxy_streak: 0,
            screen: ScreenBuffer::new(size.x.max(1) as usize, size.y.max(1) as usize),
            last_redraw: None,
            idle_redraw_interval: None,
            palette: palettes::GRUVBOX.to_vec(),
            desktop_id,
            menu_bar_id,
            status_line_id,
            menu: None,
            modal_stack: Vec::new(),
            mouse_buttons: 0,
            last_mouse: MouseEvent::default(),
            last_click: None,
            running: true,
            double_delay: DOUBLE_CLICK,
            reverse_buttons: false,
            event_monitor: None,
            modal_hook: None,
            toasts: Vec::new(),
            tooltips: HashMap::new(),
            tooltip_delay: DEFAULT_TOOLTIP_DELAY,
            tooltip_color: DEFAULT_TOOLTIP_COLOR,
            hover: None,
        }
    }

    // ------------------------------------------------------------------
    // Доступ к частям программы
    // ------------------------------------------------------------------

    pub fn desktop(&self) -> &Desktop {
        self.group.find::<Desktop>(self.desktop_id).expect("рабочий стол")
    }

    pub fn desktop_mut(&mut self) -> &mut Desktop {
        let id = self.desktop_id;
        self.group.find_mut::<Desktop>(id).expect("рабочий стол")
    }

    pub fn menu_bar_mut(&mut self) -> Option<&mut MenuBar> {
        let id = self.menu_bar_id?;
        self.group.find_mut::<MenuBar>(id)
    }

    pub fn status_line_mut(&mut self) -> Option<&mut StatusLine> {
        let id = self.status_line_id?;
        self.group.find_mut::<StatusLine>(id)
    }

    /// Найти представление в любом месте дерева по id и типу.
    pub fn find<T: View>(&self, id: ViewId) -> Option<&T> {
        self.group.find::<T>(id)
    }

    pub fn find_mut<T: View>(&mut self, id: ViewId) -> Option<&mut T> {
        self.group.find_mut::<T>(id)
    }

    fn desktop_index(&self) -> usize {
        self.group.index_of(self.desktop_id).expect("рабочий стол")
    }

    /// Текущий контекст справки (`getHelpCtx`): у представления в фокусе.
    pub fn help_ctx(&self) -> u16 {
        self.group.help_ctx()
    }

    /// Вставить окно на рабочий стол (`insertWindow`). Возвращает id окна.
    pub fn insert_window<T: View>(&mut self, w: T) -> ViewId {
        self.insert_window_boxed(Box::new(w))
    }

    pub fn insert_window_boxed(&mut self, mut w: Box<dyn View>) -> ViewId {
        if !w.valid(cm::VALID, &mut self.ctx) {
            return 0;
        }
        let id = w.vs().id;
        let di = self.desktop_index();
        {
            let desk = desk_of(&mut self.group, di);
            desk.insert(w);
            // Новое окно — текущее, остальным разошлём смену фокуса.
            self.ctx.depth = 1;
            desk.select_id(id, &mut self.ctx);
        }
        self.sync_view(id);
        self.request_redraw();
        id
    }

    /// Рассылает внутрь представления `cm::COMMAND_SET_CHANGED`, чтобы его
    /// элементы обновили своё состояние (доступность кнопок, полосы прокрутки).
    fn sync_view(&mut self, id: ViewId) {
        let di = self.desktop_index();
        let desk = desk_of(&mut self.group, di);
        if let Some(i) = desk.index_of(id) {
            self.ctx.depth = 1;
            self.ctx.owner_sizes = vec![self.ctx.screen_size];
            let mut e = Event::Broadcast(Message::new(cm::COMMAND_SET_CHANGED));
            desk.dispatch(i, &mut e, &mut self.ctx);
            if let Some(g) = desk.children[i].as_group_mut() {
                self.ctx.depth = 2;
                g.announce_focus(&mut self.ctx);
            }
            self.ctx.owner_sizes.clear();
        }
        self.ctx.depth = 0;
    }

    // Команды (`enableCommand` и т.п.)
    pub fn enable_command(&mut self, cmd: u16) {
        self.ctx.enable_command(cmd)
    }
    pub fn disable_command(&mut self, cmd: u16) {
        self.ctx.disable_command(cmd)
    }
    pub fn command_enabled(&self, cmd: u16) -> bool {
        self.ctx.command_enabled(cmd)
    }

    /// Поставить событие в очередь.
    pub fn put_event(&mut self, ev: Event) {
        self.ctx.put_event(ev);
    }

    /// Отправитель событий из фоновых потоков. После уничтожения Program
    /// отправка возвращает `TrySendError::Disconnected`.
    pub fn event_proxy(&self) -> crate::EventProxy {
        self.proxy.clone()
    }

    /// Выход в оболочку ОС (`TApplication::dosShell`): терминал возвращается
    /// в обычный режим, запускается командный интерпретатор (`$SHELL` или
    /// `cmd.exe`), после выхода из него программа продолжает работу.
    pub fn dos_shell(&mut self, banner: &str) {
        #[cfg(windows)]
        let shell = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".into());
        #[cfg(not(windows))]
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        self.suspended(|| {
            println!("{}", banner);
            let _ = std::process::Command::new(shell).status();
        });
    }

    /// Выполнить `f`, временно вернув терминал в обычный режим — например,
    /// запустить интерактивную программу (редактор, `less`). После возврата
    /// экран перерисовывается целиком.
    ///
    /// ```ignore
    /// app.suspended(|| std::process::Command::new("vim").arg(path).status());
    /// ```
    pub fn suspended<R>(&mut self, f: impl FnOnce() -> R) -> R {
        self.backend.suspend();
        let r = f();
        self.backend.resume();
        let s = self.backend.size();
        self.resize(s);
        r
    }

    /// Передать фокус представлению `id`: оно и все его владельцы
    /// становятся текущими (как `ctx.focus(id)` изнутри представления).
    pub fn focus(&mut self, id: ViewId) {
        self.ctx.focus(id);
        self.process_requests();
    }

    /// Завершить главный цикл.
    pub fn quit(&mut self) {
        self.running = false;
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Последний нарисованный кадр в виде текста (удобно для тестов).
    pub fn screen_text(&self) -> String {
        self.screen.to_text()
    }

    pub fn screen(&self) -> &ScreenBuffer {
        &self.screen
    }
}

/// Группа рабочего стола по её индексу `di` среди детей программы.
/// Принимает только `group`, чтобы рядом можно было пользоваться `self.ctx`.
fn desk_of(group: &mut Group, di: usize) -> &mut Group {
    group.children[di].as_group_mut().expect("рабочий стол — группа")
}
