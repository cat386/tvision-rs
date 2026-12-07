//! ConPTY, загружаемый динамически: старые Windows возвращают Unsupported.

#![allow(non_snake_case)]
use crate::Point;
use std::{
    ffi::{c_void, OsStr},
    fs::File,
    io, mem,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr,
};
type Handle = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy)]
struct Coord {
    x: i16,
    y: i16,
}
type Create = unsafe extern "system" fn(Coord, Handle, Handle, u32, *mut Handle) -> i32;
type Resize = unsafe extern "system" fn(Handle, Coord) -> i32;
type Close = unsafe extern "system" fn(Handle);
#[derive(Clone, Copy)]
struct Api {
    create: Create,
    resize: Resize,
    close: Close,
}

#[repr(C)]
struct Startup {
    cb: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    x_size: u32,
    y_size: u32,
    x_chars: u32,
    y_chars: u32,
    fill: u32,
    flags: u32,
    show: u16,
    reserved_size: u16,
    reserved_bytes: *mut u8,
    stdin: Handle,
    stdout: Handle,
    stderr: Handle,
}
#[repr(C)]
struct StartupEx {
    base: Startup,
    attributes: *mut c_void,
}
#[repr(C)]
struct ProcessInfo {
    process: Handle,
    thread: Handle,
    process_id: u32,
    thread_id: u32,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
    fn CreatePipe(read: *mut Handle, write: *mut Handle, attributes: *const c_void, size: u32) -> i32;
    fn InitializeProcThreadAttributeList(list: *mut c_void, count: u32, flags: u32, size: *mut usize) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *mut c_void,
        size: usize,
        previous: *mut c_void,
        returned: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    fn CreateProcessW(
        application: *const u16,
        command: *mut u16,
        process_attrs: *const c_void,
        thread_attrs: *const c_void,
        inherit: i32,
        flags: u32,
        env: *const c_void,
        cwd: *const u16,
        startup: *const Startup,
        process: *mut ProcessInfo,
    ) -> i32;
    fn WaitForSingleObject(handle: Handle, millis: u32) -> u32;
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    fn TerminateProcess(process: Handle, code: u32) -> i32;
}

impl Api {
    fn load() -> io::Result<Self> {
        let name: Vec<u16> = "kernel32.dll\0".encode_utf16().collect();
        // SAFETY: статические имена функций kernel32, строки с NUL.
        let (create, resize, close) = unsafe {
            let module = GetModuleHandleW(name.as_ptr());
            if module.is_null() {
                return Err(io::Error::last_os_error());
            }
            (
                GetProcAddress(module, c"CreatePseudoConsole".as_ptr().cast()),
                GetProcAddress(module, c"ResizePseudoConsole".as_ptr().cast()),
                GetProcAddress(module, c"ClosePseudoConsole".as_ptr().cast()),
            )
        };
        if create.is_null() || resize.is_null() || close.is_null() {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "нужна Windows 10 1809+ с ConPTY"));
        }
        // SAFETY: адреса получены по точным именам API, сигнатуры — ConsoleApi.h.
        Ok(unsafe {
            Self {
                create: mem::transmute::<*mut c_void, Create>(create),
                resize: mem::transmute::<*mut c_void, Resize>(resize),
                close: mem::transmute::<*mut c_void, Close>(close),
            }
        })
    }
}

struct Console {
    handle: Handle,
    api: Api,
    unread: Option<File>,
}
// SAFETY: HPCON допускает работу из разных потоков; Resize/Close сессии
// сериализованы Mutex<Native>, а читающий поток владеет отдельным pipe.
unsafe impl Send for Console {}
impl Drop for Console {
    fn drop(&mut self) {
        // При ошибке запуска читатель ещё не создан: сначала закрываем read
        // pipe. При штатном закрытии его уже обслуживает отдельный поток.
        self.unread.take();
        // SAFETY: единственное закрытие полученного HPCON.
        unsafe {
            (self.api.close)(self.handle);
        }
    }
}

#[repr(align(16))]
#[derive(Clone)]
struct Aligned([u8; 16]);
struct Attributes {
    data: Vec<Aligned>,
    initialized: bool,
}
impl Attributes {
    fn pointer(&mut self) -> *mut c_void {
        self.data[0].0.as_mut_ptr().cast()
    }
    fn new(console: Handle) -> io::Result<Self> {
        let mut bytes = 0;
        // SAFETY: первый вызов запрашивает нужный размер.
        unsafe {
            InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut bytes);
        }
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut list = Self { data: vec![Aligned([0; 16]); bytes.div_ceil(16)], initialized: false };
        // SAFETY: буфер нужного размера и выравнивания 16, writable bytes.
        if unsafe { InitializeProcThreadAttributeList(list.pointer(), 1, 0, &mut bytes) } == 0 {
            return Err(io::Error::last_os_error());
        }
        list.initialized = true;
        // SAFETY: PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE принимает HPCON как
        // lpValue (не адрес переменной); размер — sizeof(HPCON), как в SDK.
        if unsafe { UpdateProcThreadAttribute(list.pointer(), 0, 0x00020016, console, mem::size_of::<Handle>(), ptr::null_mut(), ptr::null_mut()) }
            == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(list)
    }
}
impl Drop for Attributes {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: list успешно инициализирован и ещё не освобождён.
            unsafe {
                DeleteProcThreadAttributeList(self.pointer());
            }
        }
    }
}

fn pipe() -> io::Result<(File, File)> {
    let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: два выходных HANDLE, без наследования, синхронные pipe.
    if unsafe { CreatePipe(&mut read, &mut write, ptr::null(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: каждый новый HANDLE получает единственного владельца File.
    Ok(unsafe { (File::from_raw_handle(read), File::from_raw_handle(write)) })
}

fn quote(arg: &OsStr, command: &mut Vec<u16>) -> io::Result<()> {
    let plain: Vec<u16> = arg.encode_wide().collect();
    if plain.contains(&0) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "NUL в аргументе"));
    }
    if !plain.is_empty() && !plain.iter().any(|&c| matches!(c, 9 | 10 | 13 | 32 | 34)) {
        command.extend(plain);
        return Ok(());
    }
    command.push('"' as u16);
    let mut slashes = 0;
    for c in arg.encode_wide() {
        if c == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "NUL в аргументе"));
        }
        if c == '\\' as u16 {
            slashes += 1;
            continue;
        }
        if c == '"' as u16 {
            command.extend(std::iter::repeat_n('\\' as u16, slashes * 2 + 1));
        } else {
            command.extend(std::iter::repeat_n('\\' as u16, slashes));
        }
        slashes = 0;
        command.push(c);
    }
    command.extend(std::iter::repeat_n('\\' as u16, slashes * 2));
    command.push('"' as u16);
    Ok(())
}

pub(super) struct Native {
    console: Option<Console>,
    process: OwnedHandle,
}
impl Native {
    pub(super) fn spawn(program: &OsStr, args: &[&str], size: Point) -> io::Result<(Self, File, File)> {
        let api = Api::load()?;
        let mut command = Vec::new();
        quote(program, &mut command)?;
        for arg in args {
            command.push(' ' as u16);
            quote(OsStr::new(arg), &mut command)?;
        }
        command.push(0);
        let (input_read, input_write) = pipe()?;
        let (output_read, output_write) = pipe()?;
        let mut handle = ptr::null_mut();
        // SAFETY: размеры проверены, концы pipe живы, flags=0 без cursor query.
        let hr = unsafe {
            (api.create)(Coord { x: size.x as i16, y: size.y as i16 }, input_read.as_raw_handle(), output_write.as_raw_handle(), 0, &mut handle)
        };
        if hr < 0 {
            return Err(io::Error::from_raw_os_error(hr & 0xFFFF));
        }
        let mut console = Console { handle, api, unread: Some(output_read) };
        let mut attributes = Attributes::new(handle)?;
        // SAFETY: POD структуры SDK допускают нулевые указатели/числа.
        let (mut startup, mut process): (StartupEx, ProcessInfo) = unsafe { (mem::zeroed(), mem::zeroed()) };
        startup.base.cb = mem::size_of::<StartupEx>() as u32;
        // Не наследовать перенаправленные stdin/stdout родителя: NULL +
        // STARTF_USESTDHANDLES заставляют подключить дескрипторы ConPTY.
        startup.base.flags = 1 | 0x100; // STARTF_USESHOWWINDOW | STARTF_USESTDHANDLES.
        startup.attributes = attributes.pointer();
        // SAFETY: writable NUL command, живой attribute list и выходной POD.
        if unsafe {
            CreateProcessW(
                ptr::null(),
                command.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                0x00080000,
                ptr::null(),
                ptr::null(),
                &startup.base,
                &mut process,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: CreateProcess создал два независимых HANDLE.
        let (process, thread) = unsafe { (OwnedHandle::from_raw_handle(process.process), OwnedHandle::from_raw_handle(process.thread)) };
        drop(thread);
        drop(input_read);
        drop(output_write);
        let output = console.unread.take().unwrap();
        Ok((Self { console: Some(console), process }, output, input_write))
    }
    pub(super) fn resize(&mut self, size: Point) -> io::Result<()> {
        let Some(console) = self.console.as_ref() else {
            return Ok(());
        };
        // SAFETY: HPCON жив, размеры проверены PtySession.
        let hr = unsafe { (console.api.resize)(console.handle, Coord { x: size.x as i16, y: size.y as i16 }) };
        if hr < 0 {
            Err(io::Error::from_raw_os_error(hr & 0xFFFF))
        } else {
            Ok(())
        }
    }
    pub(super) fn try_wait(&mut self) -> io::Result<Option<i32>> {
        // SAFETY: process HANDLE жив; ожидание не блокирует.
        match unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) } {
            0 => {
                let mut code = 0;
                // SAFETY: валидный HANDLE и writable code.
                if unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) } == 0 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(Some(code as i32))
                }
            }
            258 => Ok(None),
            _ => Err(io::Error::last_os_error()),
        }
    }
    pub(super) fn terminate(&mut self) {
        if self.console.is_some() {
            if matches!(self.try_wait(), Ok(None)) {
                // SAFETY: завершается только принадлежащий сессии процесс.
                unsafe {
                    TerminateProcess(self.process.as_raw_handle(), 1);
                }
            }
            self.console.take();
        }
    }
    pub(super) fn close_exited(&mut self) -> Option<Box<dyn FnOnce() + Send>> {
        self.console.take().map(|console| Box::new(move || drop(console)) as Box<dyn FnOnce() + Send>)
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        self.terminate();
    }
}
