//! Контекст обработки событий (`Ctx`): фазы, запросы к программе, команды, таймеры.

use super::*;

/// Фаза обработки фокусного события (`phase` у `TGroup`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    /// Событие получают представления с `of::PRE_PROCESS`.
    PreProcess,
    /// Событие получает текущее (выбранное) представление.
    #[default]
    Focused,
    /// Событие получают представления с `of::POST_PROCESS`.
    PostProcess,
}

/// Сообщение владельцу. Это то, что в C++ делалось вызовами методов `owner`.
#[derive(Debug)]
pub(crate) enum Msg {
    /// `message(owner, evBroadcast, cmd, info)` — разослать всем детям владельца.
    Broadcast(Message),
    /// `view->select()` — сделать представление текущим.
    Select(ViewId),
    /// `destroy(view)` / `close()` — удалить представление из владельца.
    Close(ViewId),
    /// `owner->selectNext(forwards)`.
    SelectNext(bool),
    /// `view->makeFirst()` — поднять наверх без выбора.
    MakeFirst(ViewId),
    /// Передвинуть разделитель [`crate::Splitter`] в позицию `to`
    /// (координата владельца) вместе с соседними представлениями.
    MoveSplitter(ViewId, i32),
}

/// Запрос к программе (то, что требует доступа к корню дерева).
pub enum Request {
    /// Открыть меню строки меню; `Some(i)` — сразу раскрыть пункт `i`;
    /// `mouse` — меню открыто щелчком мыши.
    MenuBar { item: Option<usize>, mouse: bool },
    /// Показать всплывающее (контекстное) меню в абсолютной позиции.
    Popup { menu: Rc<crate::widgets::menu::Menu>, pos: Point },
    /// Выполнить представление модально (`owner->execView(view)` из C++).
    /// Если задан `anchor`, границы `view` заданы в системе координат
    /// владельца представления `anchor` (например, окно истории — рядом со
    /// строкой ввода в диалоге); иначе — в координатах рабочего стола.
    /// По завершении у представления `reply_to` вызывается `exec_result`.
    Exec { view: Box<dyn View>, reply_to: Option<ViewId>, tag: u16, anchor: Option<ViewId>, place: Option<PlaceFn> },
    /// Передать фокус представлению (выбрать его и всех его владельцев).
    Focus(ViewId),
    /// Выполнить действие с программой (в C++ представления обращались к
    /// `TProgram::application` и `TProgram::deskTop` напрямую).
    WithProgram(Box<dyn FnOnce(&mut crate::program::Program)>),
}

/// Функция размещения модального окна относительно представления-якоря:
/// получает границы якоря и размер его владельца, возвращает границы окна
/// (в координатах того же владельца).
pub type PlaceFn = Box<dyn Fn(Rect, Point) -> Rect>;

/// Набор запрещённых команд (аналог `TCommandSet`).
#[derive(Clone, Debug, Default)]
pub struct CommandSet {
    disabled: HashSet<u16>,
}

impl CommandSet {
    /// Разрешена ли команда. Команды больше 255 разрешены всегда (как в оригинале).
    pub fn is_enabled(&self, cmd: u16) -> bool {
        cmd > 255 || !self.disabled.contains(&cmd)
    }
    pub fn enable(&mut self, cmd: u16) -> bool {
        self.disabled.remove(&cmd)
    }
    pub fn disable(&mut self, cmd: u16) -> bool {
        cmd <= 255 && self.disabled.insert(cmd)
    }
}

/// Контекст обработки событий. Передаётся в `View::handle_event`.
///
/// Через него представление делает то, что в C++ делалось через указатель
/// на владельца и глобальные объекты (`TProgram::application`, `putEvent`...).
/// Номер таймера, запущенного [`Ctx::start_timer`]. Приходит в сообщении
/// `cm::TIMER` как `Info::Int(id.0 as i64)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct TimerId(pub u64);

impl TimerId {
    /// Это сообщение `cm::TIMER` от этого таймера?
    pub fn matches(self, ev: &Event) -> bool {
        matches!(ev, Event::Broadcast(m) if m.command == crate::event::cm::TIMER && m.info == Info::Int(self.0 as i64))
    }
}

/// Запущенный таймер.
#[derive(Clone, Debug)]
pub(crate) struct Timer {
    pub(crate) id: TimerId,
    pub(crate) view: ViewId,
    pub(crate) deadline: Instant,
    pub(crate) period: Option<Duration>,
}

pub struct Ctx {
    /// Очередь отложенных событий (`putEvent`).
    pub(crate) queue: VecDeque<Event>,
    /// «Почтовый ящик» для владельцев: (глубина отправителя, сообщение).
    pub(crate) outbox: Vec<(u32, Msg)>,
    /// Текущая глубина вложенности при доставке события.
    pub(crate) depth: u32,
    /// Размеры владельцев на пути доставки (вершина — владелец текущего представления).
    pub(crate) owner_sizes: Vec<Point>,
    /// Текущая фаза обработки (для `of::PRE_PROCESS`/`POST_PROCESS`).
    pub phase: Phase,
    /// Представление, «захватившее» мышь (получает все её события до отпускания).
    pub(crate) mouse_grab: Option<ViewId>,
    /// Код завершения модального цикла (`endModal`).
    pub(crate) end_state: Option<u16>,
    /// Разрешённые/запрещённые команды.
    pub(crate) commands: CommandSet,
    pub(crate) commands_changed: bool,
    /// Запросы к программе.
    pub(crate) requests: Vec<Request>,
    /// Размер экрана.
    pub screen_size: Point,
    /// Буфер обмена (внутренний и, у настоящего терминала, системный).
    pub clipboard: crate::platform::clipboard::Clipboard,
    /// Запущенные таймеры (их проверяет цикл событий программы).
    pub(crate) timers: Vec<Timer>,
    next_timer: u64,
}

impl Default for Ctx {
    fn default() -> Self {
        Ctx::new()
    }
}

impl Ctx {
    pub fn new() -> Self {
        Ctx {
            queue: VecDeque::new(),
            outbox: Vec::new(),
            depth: 0,
            owner_sizes: Vec::new(),
            phase: Phase::Focused,
            mouse_grab: None,
            end_state: None,
            commands: CommandSet::default(),
            commands_changed: false,
            requests: Vec::new(),
            screen_size: Point::new(80, 25),
            clipboard: crate::platform::clipboard::Clipboard::internal(),
            timers: Vec::new(),
            next_timer: 0,
        }
    }

    /// Запускает таймер: через `delay` представление `view` получит
    /// сообщение `cm::TIMER` (`Info::Int` — номер таймера). Таймер
    /// срабатывает один раз; повторяющийся — [`Ctx::start_repeating_timer`].
    /// Точность — около 10 мс: цикл событий ждёт ввода не дольше, чем до
    /// ближайшего таймера. Если представление удалено, таймер снимается.
    pub fn start_timer(&mut self, view: ViewId, delay: Duration) -> TimerId {
        self.add_timer(view, delay, None)
    }

    /// Запускает повторяющийся таймер: `cm::TIMER` приходит каждые `period`,
    /// пока его не остановят [`Ctx::stop_timer`].
    pub fn start_repeating_timer(&mut self, view: ViewId, period: Duration) -> TimerId {
        let period = period.max(Duration::from_millis(1));
        self.add_timer(view, period, Some(period))
    }

    fn add_timer(&mut self, view: ViewId, delay: Duration, period: Option<Duration>) -> TimerId {
        self.next_timer += 1;
        let id = TimerId(self.next_timer);
        self.timers.push(Timer { id, view, deadline: Instant::now() + delay, period });
        id
    }

    /// Останавливает таймер (неизвестный или уже сработавший — не ошибка).
    pub fn stop_timer(&mut self, id: TimerId) {
        self.timers.retain(|t| t.id != id);
    }

    /// Таймер ещё запущен?
    pub fn timer_active(&self, id: TimerId) -> bool {
        self.timers.iter().any(|t| t.id == id)
    }

    /// Время до ближайшего таймера (`None` — таймеров нет).
    pub fn next_timer_in(&self) -> Option<Duration> {
        let now = Instant::now();
        self.timers.iter().map(|t| t.deadline.saturating_duration_since(now)).min()
    }

    /// Показать всплывающее уведомление (см. `Program::notify`).
    pub fn notify(&mut self, level: crate::widgets::ToastLevel, title: &str, text: &str) {
        let t = crate::widgets::Toast::new(level, title, text);
        self.with_program(move |p| p.show_toast(t));
    }

    /// Поставить событие в очередь (`putEvent`). Оно будет обработано
    /// на следующей итерации цикла событий.
    pub fn put_event(&mut self, ev: Event) {
        self.queue.push_back(ev);
    }

    /// Послать команду (удобная обёртка над `put_event`).
    pub fn post_command(&mut self, command: u16, info: Info) {
        self.put_event(Event::Command(Message::with(command, info)));
    }

    /// Разослать широковещательное сообщение всем представлениям владельца
    /// (аналог `message(owner, evBroadcast, command, info)`).
    /// Сообщение доставляется сразу после возврата из текущего `handle_event`.
    pub fn message(&mut self, command: u16, info: Info) {
        self.outbox.push((self.depth, Msg::Broadcast(Message::with(command, info))));
    }

    /// Сделать представление `id` текущим у его владельца (`select()`).
    /// Вызывается представлением для самого себя или для «соседа» (метка → поле ввода).
    pub fn select(&mut self, id: ViewId) {
        self.outbox.push((self.depth, Msg::Select(id)));
    }

    /// Удалить представление `id` из владельца (`close()` / `destroy()`).
    pub fn close(&mut self, id: ViewId) {
        self.outbox.push((self.depth, Msg::Close(id)));
    }

    /// Попросить владельца выбрать следующее (`true`) или предыдущее представление.
    pub fn select_next(&mut self, forward: bool) {
        self.outbox.push((self.depth, Msg::SelectNext(forward)));
    }

    /// Поднять представление наверх по Z-порядку.
    pub fn make_first(&mut self, id: ViewId) {
        self.outbox.push((self.depth, Msg::MakeFirst(id)));
    }

    /// Передвинуть разделитель [`crate::Splitter`] `id` так, чтобы он
    /// встал в координату `to` владельца (x — для вертикального, y — для
    /// горизонтального), и вместе с ним — соседние представления. Владелец
    /// не даст сделать соседей меньше их наименьшего размера. Если
    /// разделитель сдвинулся, соседям уходит `cm::SPLITTER_MOVED`.
    pub fn move_splitter(&mut self, id: ViewId, to: i32) {
        self.outbox.push((self.depth, Msg::MoveSplitter(id, to)));
    }

    /// Завершить модальный цикл с кодом `command` (`endModal`).
    pub fn end_modal(&mut self, command: u16) {
        self.end_state = Some(command);
    }

    /// Захватить мышь: все события мыши пойдут в представление `id`,
    /// пока оно не вызовет `release_mouse`. Заменяет циклы
    /// `while (mouseEvent(event, evMouseMove))` из C++.
    pub fn grab_mouse(&mut self, id: ViewId) {
        self.mouse_grab = Some(id);
    }

    pub fn release_mouse(&mut self) {
        self.mouse_grab = None;
    }

    pub fn mouse_grabbed_by(&self, id: ViewId) -> bool {
        self.mouse_grab == Some(id)
    }

    /// Размер владельца текущего представления.
    pub fn owner_size(&self) -> Point {
        self.owner_sizes.last().copied().unwrap_or(self.screen_size)
    }

    /// Разрешена ли команда (`commandEnabled`).
    pub fn command_enabled(&self, cmd: u16) -> bool {
        self.commands.is_enabled(cmd)
    }

    /// Разрешить команду (`enableCommand`).
    pub fn enable_command(&mut self, cmd: u16) {
        if self.commands.enable(cmd) {
            self.commands_changed = true;
        }
    }

    /// Запретить команду (`disableCommand`).
    pub fn disable_command(&mut self, cmd: u16) {
        if self.commands.disable(cmd) {
            self.commands_changed = true;
        }
    }

    pub fn set_command(&mut self, cmd: u16, enable: bool) {
        if enable {
            self.enable_command(cmd)
        } else {
            self.disable_command(cmd)
        }
    }

    /// Отправить запрос программе.
    pub fn request(&mut self, r: Request) {
        self.requests.push(r);
    }

    /// Запустить представление модально. Результат придёт в
    /// `View::exec_result` представления `reply_to` с меткой `tag`.
    pub fn exec(&mut self, view: Box<dyn View>, reply_to: Option<ViewId>, tag: u16) {
        self.requests.push(Request::Exec { view, reply_to, tag, anchor: None, place: None });
    }

    /// Как [`Ctx::exec`], но границы `view` заданы относительно владельца `anchor`.
    pub fn exec_near(&mut self, view: Box<dyn View>, reply_to: Option<ViewId>, tag: u16, anchor: ViewId) {
        self.requests.push(Request::Exec { view, reply_to, tag, anchor: Some(anchor), place: None });
    }

    /// Как [`Ctx::exec_near`], но границы окна вычисляются функцией `place`
    /// по границам якоря и размеру его владельца (так `THistory` ставит
    /// окно истории под строкой ввода).
    pub fn exec_placed(&mut self, view: Box<dyn View>, reply_to: Option<ViewId>, tag: u16, anchor: ViewId, place: PlaceFn) {
        self.requests.push(Request::Exec { view, reply_to, tag, anchor: Some(anchor), place: Some(place) });
    }

    /// Выполнить действие с программой после текущего события, например
    /// поменять узор фона рабочего стола из диалога:
    /// `ctx.with_program(move |app| app.desktop_mut().set_pattern('▒'))`.
    pub fn with_program(&mut self, f: impl FnOnce(&mut crate::program::Program) + 'static) {
        self.requests.push(Request::WithProgram(Box::new(f)));
    }

    /// Передать фокус представлению `id` (где бы оно ни находилось).
    pub fn focus(&mut self, id: ViewId) {
        self.requests.push(Request::Focus(id));
    }

    /// Показать контекстное меню в абсолютной позиции экрана.
    pub fn popup_menu(&mut self, menu: Rc<crate::widgets::menu::Menu>, pos: Point) {
        self.requests.push(Request::Popup { menu, pos });
    }
}
