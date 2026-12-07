//! Доставка событий из фоновых потоков без доступа к дереву View.

use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

use crate::platform::BackendWaker;
use crate::Event;

/// Максимум ожидающих фоновых событий на одну программу.
pub const EVENT_PROXY_CAPACITY: usize = 1024;

/// Клонируемый `Send + Sync` отправитель в главный и модальные циклы UI.
/// Создаётся через [`crate::Program::event_proxy`].
#[derive(Clone)]
pub struct EventProxy {
    sender: SyncSender<Event>,
    wake: Option<BackendWaker>,
}

impl EventProxy {
    pub(crate) fn channel(wake: Option<BackendWaker>) -> (Self, Receiver<Event>) {
        let (sender, receiver) = mpsc::sync_channel(EVENT_PROXY_CAPACITY);
        (Self { sender, wake }, receiver)
    }

    /// Поставить событие в очередь и пробудить UI. Не блокирует фоновый поток
    /// в ожидании места. При заполнении возвращает `Full(event)`, после
    /// уничтожения Program — `Disconnected(event)`; событие не теряется молча.
    pub fn send(&self, event: Event) -> Result<(), TrySendError<Event>> {
        self.sender.try_send(event)?;
        if let Some(wake) = &self.wake {
            wake();
        }
        Ok(())
    }
}
