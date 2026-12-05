//! Редактор файла: `FileEditor` (`TFileEditor`), переводы строк,
//! загрузка, сохранение и резервные копии.

use std::path::{Path, PathBuf};

use crate::event::{cm, Event, Info};
use crate::geometry::Rect;
use crate::locale::tr;
use crate::view::{Ctx, DrawCtx, View, ViewId};
use crate::widgets::msgbox::{build_message_box, mf};

use super::buffer::{ef, tag, Editor};

/// Как заканчиваются строки в файле. Редактор внутри хранит строки
/// отдельно, а при сохранении пишет тот же перевод строки, что был в файле.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineEnding {
    /// `\n` (Unix; так же сохраняются новые файлы).
    #[default]
    Lf,
    /// `\r\n` (Windows, DOS).
    CrLf,
    /// `\r` (старый Mac OS).
    Cr,
}

impl LineEnding {
    /// Определяет перевод строки по первой строке текста. В файле со
    /// смешанными переводами строк при сохранении все станут такими же.
    pub fn detect(s: &str) -> LineEnding {
        let b = s.as_bytes();
        match b.iter().position(|&c| c == b'\r' || c == b'\n') {
            Some(i) if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') => LineEnding::CrLf,
            Some(i) if b[i] == b'\r' => LineEnding::Cr,
            _ => LineEnding::Lf,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            LineEnding::Lf => "\n",
            LineEnding::CrLf => "\r\n",
            LineEnding::Cr => "\r",
        }
    }
}

/// Редактор файла (`TFileEditor`): загрузка, сохранение, «Сохранить как»,
/// вопрос о сохранении изменений при закрытии.
pub struct FileEditor {
    pub editor: Editor,
    /// Имя файла; пустое — «Untitled».
    pub file_name: PathBuf,
    /// Перевод строки файла (определяется при загрузке).
    pub line_ending: LineEnding,
    /// В начале файла была метка порядка байтов UTF-8 (BOM) — сохраняется.
    pub bom: bool,
    /// Файл загружен не в UTF-8 (недопустимые байты заменены на `�`).
    lossy: bool,
    /// Файл, поверх которого записывать нельзя, и причина (сообщение для
    /// `tr`): загруженный с потерями или не прочитанный вовсе. Под другим
    /// именем сохранить можно.
    protected: Option<(PathBuf, &'static str)>,
    /// Файл не удалось прочитать: окно с ним не открывается (`valid`).
    read_failed: bool,
    /// Команда, которую надо повторить после ответа на «Сохранить изменения?».
    pending: Option<u16>,
    /// Ошибка последней операции с файлом (для тестов/отладки).
    pub last_error: Option<String>,
}

/// Наибольшее число записей в истории отмены одного редактора: дальше
/// самые старые записи забываются.
pub const MAX_UNDO: usize = 10_000;

/// Заголовок безымянного файла (`untitled`).
pub const UNTITLED: &str = "Untitled";

/// Сообщение о попытке перезаписать файл не в UTF-8.
const NOT_UTF8: &str = "The file is not in UTF-8 (invalid bytes were replaced). Use Save As to keep the original intact.";
/// Сообщение о попытке перезаписать файл, который не удалось прочитать.
const NOT_READ: &str = "The file could not be read; saving would overwrite it.";
/// Сообщение о слишком большом файле.
const TOO_LARGE: &str = "The file is too large for the editor";

/// Наибольший размер файла, который [`FileEditor`] открывает: текст
/// хранится по символам (4 байта на символ), так что 64 МиБ текста — это
/// уже около 256 МиБ памяти.
pub const MAX_FILE_SIZE: u64 = 64 << 20;

/// Имя резервной копии: `a.txt` → `a.txt.bak` (у `a.rs` и `a.txt` копии разные).
fn backup_name(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_os_string();
    s.push(".bak");
    PathBuf::from(s)
}

impl FileEditor {
    /// Аналог `TFileEditor(bounds, h, v, indicator, fileName)`: если файл
    /// существует, он загружается.
    pub fn new(bounds: Rect, h: Option<ViewId>, v: Option<ViewId>, indicator: Option<ViewId>, file_name: &Path) -> Self {
        let mut fe = FileEditor {
            editor: Editor::new(bounds, h, v, indicator),
            file_name: PathBuf::new(),
            line_ending: LineEnding::default(),
            bom: false,
            lossy: false,
            protected: None,
            read_failed: false,
            pending: None,
            last_error: None,
        };
        if !file_name.as_os_str().is_empty() {
            fe.file_name = absolute(file_name);
            if fe.file_name.exists() {
                fe.load_file();
            }
        }
        fe
    }

    /// Загрузить файл (`loadFile`).
    ///
    /// Запоминает перевод строки и BOM, чтобы сохранить файл в том же виде.
    /// Файл не в UTF-8 открывается с заменой недопустимых байтов на `�`,
    /// но записать его обратно под тем же именем [`FileEditor::save_file`]
    /// не даст — иначе исходный текст пропал бы безвозвратно.
    ///
    /// Файл больше [`MAX_FILE_SIZE`] не загружается. Если файл не прочитан,
    /// окно с ним не открывается (`valid(cm::VALID)` показывает ошибку и
    /// возвращает `false`), а записать пустой текст поверх него нельзя.
    pub fn load_file(&mut self) -> bool {
        let res = match std::fs::metadata(&self.file_name) {
            Ok(md) if md.len() > MAX_FILE_SIZE => {
                Err(format!("{} ({} > {} MiB)", tr(TOO_LARGE), crate::widgets::filepanel::format_size_full(md.len()), MAX_FILE_SIZE >> 20))
            }
            _ => std::fs::read(&self.file_name).map_err(|e| e.to_string()),
        };
        match res {
            Ok(bytes) => {
                let (bom, body) = match bytes.strip_prefix(b"\xEF\xBB\xBF") {
                    Some(rest) => (true, rest),
                    None => (false, &bytes[..]),
                };
                let s = String::from_utf8_lossy(body);
                self.lossy = matches!(s, std::borrow::Cow::Owned(_));
                self.protected = self.lossy.then(|| (self.file_name.clone(), NOT_UTF8));
                self.read_failed = false;
                self.bom = bom;
                self.line_ending = LineEnding::detect(&s);
                self.editor.set_text(&s);
                true
            }
            Err(e) => {
                self.last_error = Some(format!("{} {}.\n{}", tr("Error reading file"), self.file_name.display(), e));
                self.read_failed = true;
                self.protected = Some((self.file_name.clone(), NOT_READ));
                false
            }
        }
    }

    /// Файл был загружен не в UTF-8 (с заменой недопустимых байтов).
    pub fn is_lossy(&self) -> bool {
        self.lossy
    }

    /// Записать файл (`saveFile`). С флагом `ef::BACKUP_FILES` старая версия
    /// сохраняется рядом с добавкой `.bak` (`a.txt` → `a.txt.bak`).
    ///
    /// Запись атомарная ([`crate::fileops::write_atomic`]): при сбое прежний
    /// файл остаётся целым. Перевод строки и BOM — как при загрузке.
    pub fn save_file(&mut self) -> bool {
        if let Some((src, why)) = &self.protected {
            if self.file_name == *src || crate::fileops::same_file(&self.file_name, src) {
                self.last_error = Some(format!("{} {}.\n{}", tr("Error writing file"), self.file_name.display(), tr(why)));
                return false;
            }
        }
        if self.editor.editor_flags & ef::BACKUP_FILES != 0 && self.file_name.exists() {
            if let Err(e) = std::fs::copy(&self.file_name, backup_name(&self.file_name)) {
                self.last_error = Some(format!("{} {}.\n{}", tr("Error writing file"), backup_name(&self.file_name).display(), e));
                return false;
            }
        }
        let mut text = self.editor.text();
        if self.line_ending != LineEnding::Lf {
            text = text.replace('\n', self.line_ending.as_str());
        }
        if self.bom {
            text.insert(0, '\u{feff}');
        }
        match crate::fileops::write_atomic(&self.file_name, text) {
            Ok(()) => {
                self.editor.modified = false;
                self.editor.last_sync = None;
                true
            }
            Err(e) => {
                self.last_error = Some(format!("{} {}.\n{}", tr("Error writing file"), self.file_name.display(), e));
                false
            }
        }
    }

    /// Сохранить (`save`): безымянный файл — через «Сохранить как».
    fn save(&mut self, ctx: &mut Ctx) -> bool {
        if self.file_name.as_os_str().is_empty() {
            self.save_as(ctx);
            false
        } else {
            let ok = self.save_file();
            if !ok {
                self.show_error(ctx);
            }
            ok
        }
    }

    /// Открывает диалог «Сохранить как» (`saveAs`).
    fn save_as(&mut self, ctx: &mut Ctx) {
        let d = crate::widgets::filedlg::FileDialog::new("*", tr("Save file as"), tr("~N~ame"), crate::widgets::filedlg::fd::OK_BUTTON, 101);
        ctx.exec(Box::new(d), Some(self.editor.vs.id), tag::SAVE_AS);
    }

    fn show_error(&mut self, ctx: &mut Ctx) {
        if let Some(e) = self.last_error.take() {
            let d = build_message_box(Rect::new(0, 0, 50, 10), &e, mf::ERROR | mf::OK_BUTTON);
            ctx.exec(Box::new(d), None, 0);
        }
    }

    /// Имя для заголовка окна.
    pub fn title(&self) -> String {
        if self.file_name.as_os_str().is_empty() {
            tr(UNTITLED).into()
        } else {
            self.file_name.display().to_string()
        }
    }
}

/// Абсолютный путь без обращения к ФС (аналог `fexpand`).
pub fn absolute(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf())
    }
}

impl View for FileEditor {
    crate::impl_view_basics_field!(editor);

    fn draw(&self, dc: &mut DrawCtx) {
        self.editor.draw_editor(dc);
    }

    fn palette(&self) -> &'static [u8] {
        self.editor.palette
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if self.editor.vs.is_focused() {
            match ev.command() {
                Some(cm::SAVE) => {
                    self.save(ctx);
                    ev.clear();
                    return;
                }
                Some(cm::SAVE_AS) => {
                    self.save_as(ctx);
                    ev.clear();
                    return;
                }
                _ => {}
            }
        }
        self.editor.handle_editor_event(ev, ctx, false);
    }

    fn update_commands(&self, ctx: &mut Ctx) {
        self.editor.editor_update_commands(ctx);
        let f = self.editor.vs.is_focused();
        ctx.set_command(cm::SAVE, f);
        ctx.set_command(cm::SAVE_AS, f);
    }

    /// `TFileEditor::valid`: файл не прочитан — окно не открывается (с
    /// сообщением об ошибке); при закрытии изменённого файла — вопрос.
    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        if command == cm::VALID {
            if self.read_failed {
                self.show_error(ctx);
                return false;
            }
            return true;
        }
        if !self.editor.modified || !matches!(command, cm::CLOSE | cm::QUIT) {
            return true;
        }
        let msg = if self.file_name.as_os_str().is_empty() {
            tr("\x03Save untitled file?").to_string()
        } else {
            format!(
                "\x03{} {}",
                self.file_name.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                tr("has been modified. Save?")
            )
        };
        let d = build_message_box(Rect::new(0, 0, 50, 9), &msg, mf::INFORMATION | mf::YES_NO_CANCEL);
        self.pending = Some(command);
        ctx.exec(Box::new(d), Some(self.editor.vs.id), tag::SAVE_MODIFY);
        false
    }

    fn exec_result(&mut self, tag_: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        match tag_ {
            tag::SAVE_MODIFY => {
                let pending = self.pending.take();
                match command {
                    cm::YES => {
                        if self.save(ctx) {
                            if let Some(c) = pending {
                                ctx.post_command(c, Info::None);
                            }
                        } else {
                            // Безымянный файл: после «Сохранить как» повторим команду.
                            self.pending = pending;
                        }
                    }
                    cm::NO => {
                        self.editor.modified = false;
                        if let Some(c) = pending {
                            ctx.post_command(c, Info::None);
                        }
                    }
                    _ => {}
                }
            }
            tag::SAVE_AS => {
                if command != cm::CANCEL {
                    if let Ok(d) = view.into_any().downcast::<crate::widgets::filedlg::FileDialog>() {
                        let name = d.file_name();
                        if !name.as_os_str().is_empty() {
                            self.file_name = name;
                            if self.save_file() {
                                if let Some(c) = self.pending.take() {
                                    ctx.post_command(c, Info::None);
                                }
                            } else {
                                self.show_error(ctx);
                            }
                        }
                    }
                } else {
                    self.pending = None;
                }
                self.editor.last_sync = None;
            }
            _ => self.editor.editor_exec_result(tag_, command, view, ctx),
        }
        self.editor.sync(ctx);
    }
}
