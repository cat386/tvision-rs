//! Циклы чтения, записи и наблюдения за процессом. Порядок запуска и закрытия — в PtySession.

use super::*;
use std::fs::File;

pub(super) fn read_output(mut read: File, tx: SyncSender<PtyEvent>, reader_stop: Arc<AtomicBool>, reader_notify: Notify) {
    let mut bytes = [0; 8192];
    loop {
        // ConPTY при закрытии должен дочитать финальный кадр, иначе
        // ClosePseudoConsole может заблокироваться в Windows до 24H2.
        if cfg!(not(windows)) && reader_stop.load(Ordering::Acquire) {
            break;
        }
        match read.read(&mut bytes) {
            Ok(0) => break,
            Ok(n) => post(&tx, PtyEvent::Output(bytes[..n].to_vec()), &reader_stop, &reader_notify),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(2)),
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe || (cfg!(target_os = "linux") && e.raw_os_error() == Some(5)) => break,
            Err(e) => {
                post(&tx, PtyEvent::Error(e.to_string()), &reader_stop, &reader_notify);
                break;
            }
        }
    }
    post(&tx, PtyEvent::Closed, &reader_stop, &reader_notify);
}

pub(super) fn write_input(
    mut write: File,
    in_rx: Receiver<Vec<u8>>,
    out_tx: SyncSender<PtyEvent>,
    writer_stop: Arc<AtomicBool>,
    writer_notify: Notify,
) {
    while !writer_stop.load(Ordering::Acquire) {
        let data = match in_rx.recv_timeout(Duration::from_millis(20)) {
            Ok(data) => data,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        let mut offset = 0;
        while offset < data.len() && !writer_stop.load(Ordering::Acquire) {
            match write.write(&data[offset..]) {
                Ok(0) => {
                    post(&out_tx, PtyEvent::Error("закрыт ввод терминала".into()), &writer_stop, &writer_notify);
                    return;
                }
                Ok(n) => offset += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(2)),
                Err(e) => {
                    post(&out_tx, PtyEvent::Error(e.to_string()), &writer_stop, &writer_notify);
                    return;
                }
            }
        }
        self::notify(&writer_notify, Some(&writer_stop));
    }
}

pub(super) fn monitor_exit(
    monitor_native: Arc<Mutex<Native>>,
    monitor_tx: SyncSender<PtyEvent>,
    monitor_stop: Arc<AtomicBool>,
    monitor_notify: Notify,
) {
    while !monitor_stop.load(Ordering::Acquire) {
        let (result, cleanup) = {
            let mut native = monitor_native.lock().unwrap_or_else(|p| p.into_inner());
            let result = native.try_wait();
            let cleanup = if matches!(result, Ok(Some(_))) { native.close_exited() } else { None };
            (result, cleanup)
        };
        // ClosePseudoConsole может ждать свободного output pipe;
        // не держим Mutex, нужный UI для resize/try_wait.
        if let Some(cleanup) = cleanup {
            cleanup();
        }
        match result {
            Ok(Some(code)) => {
                post(&monitor_tx, PtyEvent::Exit(code), &monitor_stop, &monitor_notify);
                break;
            }
            Err(e) => {
                post(&monitor_tx, PtyEvent::Error(e.to_string()), &monitor_stop, &monitor_notify);
                break;
            }
            Ok(None) => thread::sleep(Duration::from_millis(25)),
        }
    }
}
