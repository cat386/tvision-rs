//! Диалог настроек и живой предпросмотр с откатом при отмене.

use super::*;

// ----------------------------------------------------------------------
// Диалог
// ----------------------------------------------------------------------

/// Стандартный диалог «Настройки» с темами из [`theme_dirs`].
/// См. [`settings_dialog_with`].
pub fn settings_dialog(app: &mut Program, settings: &mut Settings) -> bool {
    let themes = available_themes(&theme_dirs());
    settings_dialog_with(app, settings, &themes)
}

/// Стандартный диалог «Настройки»: тема (с живым предпросмотром), цвета
/// терминала, узор фона, язык, окна при запуске, мозаика, мышь.
///
/// Пока диалог открыт, тема, цвета и узор видны сразу. OK — настройки
/// записываются в `settings` и применяются (`true`); окна при этом не
/// переставляются — порядок «при запуске» действует со следующего
/// запуска. Отмена — всё как было (`false`). «По умолчанию» заполняет
/// диалог стандартными значениями.
///
/// Файл диалог не пишет: сохраните `settings.save(путь)` сами.
pub fn settings_dialog_with(app: &mut Program, settings: &mut Settings, themes: &[(String, Theme)]) -> bool {
    // Что вернуть при отмене.
    let saved = (app.palette.clone(), app.desktop().pattern());
    let saved_mode = settings.colors;
    let mut current = settings.clone();
    loop {
        let (cmd, values) = run_dialog(app, &current, themes);
        match cmd {
            crate::cm::OK => {
                values.store(&mut current, themes);
                let _ = current.apply(app);
                *settings = current;
                return true;
            }
            crate::cm::YES => {
                // «По умолчанию»: те же окна и свои настройки, остальное — стандартное.
                let d = Settings::default();
                current = Settings { windows: current.windows.clone(), extra: current.extra.clone(), ..d };
            }
            _ => {
                set_color_mode(saved_mode.mode());
                app.palette = saved.0;
                app.desktop_mut().set_pattern(saved.1);
                return false;
            }
        }
    }
}

/// Что выбрано в диалоге.
#[derive(Clone, Debug)]
struct Values {
    /// Номер темы в списке (0 — стандартные цвета), `None` — тема из
    /// настроек не нашлась в списке и не трогалась.
    theme: Option<usize>,
    colors: usize,
    pattern: Option<usize>,
    language: usize,
    windows: usize,
    options: u32,
    double_click: String,
}

impl Values {
    fn store(&self, s: &mut Settings, themes: &[(String, Theme)]) {
        if let Some(i) = self.theme {
            s.theme = if i == 0 { String::new() } else { themes[i - 1].0.clone() };
        }
        s.colors = ColorChoice::at(self.colors);
        if let Some(p) = self.pattern {
            s.pattern = PATTERNS[p.min(PATTERNS.len() - 1)];
        }
        s.language = LanguageChoice::at(self.language);
        s.windows_at_start = WindowsAtStart::at(self.windows);
        s.tile_columns_first = self.options & 1 != 0;
        s.reverse_buttons = self.options & 2 != 0;
        if let Ok(n) = self.double_click.trim().parse::<u32>() {
            s.double_click_ms = n.clamp(50, 5000);
        }
    }
}

/// Палитра для пункта списка тем (0 — стандартная).
fn theme_palette(i: usize, themes: &[(String, Theme)]) -> Vec<crate::color::Attr> {
    match i.checked_sub(1).and_then(|k| themes.get(k)) {
        Some((_, t)) => t.palette.clone(),
        None => standard_palette(),
    }
}

fn run_dialog(app: &mut Program, s: &Settings, themes: &[(String, Theme)]) -> (u16, Values) {
    let (d, ids) = build_dialog(s, themes);
    // Живой предпросмотр: тема, цвета терминала, узор.
    let mut shown = (usize::MAX, u32::MAX, u32::MAX);
    let (cmd, d) = app.exec_dialog_idle(d, |app, _| {
        preview(app, &ids, themes, &mut shown);
        None
    });
    (cmd, read_values(&d.win.group, &ids))
}

/// Элементы диалога настроек и то, что нужно знать о начальных значениях.
struct Ids {
    list: crate::view::ViewId,
    about: crate::view::ViewId,
    colors: crate::view::ViewId,
    pattern: crate::view::ViewId,
    lang: crate::view::ViewId,
    wins: crate::view::ViewId,
    opts: crate::view::ViewId,
    dbl: crate::view::ViewId,
    /// Тема из настроек в списке; `None` — её там нет.
    theme_idx: Option<usize>,
    /// Узор из настроек в списке; `None` — свой узор.
    pattern_idx: Option<usize>,
}

/// Диалог настроек со значениями из `s`.
fn build_dialog(s: &Settings, themes: &[(String, Theme)]) -> (crate::Dialog, Ids) {
    use crate::layout::{item, HBox, VBox};
    use crate::widgets::validate::RangeValidator;
    use crate::*;

    let mut d = Dialog::centered(72, 22, tr("Settings"));

    // Тема.
    let mut names = vec![tr("Standard colors").to_string()];
    names.extend(themes.iter().map(|(_, t)| t.name.clone()));
    let mut list = ListBox::new(Rect::default(), 1, None);
    list.set_items(names);
    // Текущая тема: по значению из настроек, иначе по палитре.
    let theme_idx = if s.theme.is_empty() {
        Some(0)
    } else {
        themes
            .iter()
            .position(|(k, _)| *k == s.theme)
            .or_else(|| resolve_theme(&s.theme).ok().flatten().and_then(|t| themes.iter().position(|(_, x)| x.palette == t.palette)))
            .map(|i| i + 1)
    };
    list.focused = theme_idx.unwrap_or(0);
    let list_id = d.add(list);
    let theme_label = d.add(Label::new(Rect::default(), tr("~T~heme"), Some(list_id)));
    let about = d.add(StaticText::new(Rect::default(), ""));

    // Цвета терминала.
    let mut colors = Cluster::radio_buttons(Rect::default(), &[tr("Detect automatically"), tr("16 colors"), tr("256 colors"), "TrueColor (RGB)"]);
    colors.value = s.colors.index();
    let colors_id = d.add(colors);
    let colors_label = d.add(Label::new(Rect::default(), tr("Terminal ~c~olors"), Some(colors_id)));

    // Узор фона.
    let pattern_idx = PATTERNS.iter().position(|c| *c == s.pattern);
    let mut pattern = Cluster::radio_buttons(Rect::default(), &[tr("░ light"), tr("▒ medium"), tr("▓ dark"), tr("none")]);
    pattern.value = pattern_idx.unwrap_or(0) as u32;
    let pattern_id = d.add(pattern);
    let pattern_label = d.add(Label::new(Rect::default(), tr("Desktop ~p~attern"), Some(pattern_id)));

    // Язык.
    let mut lang = Cluster::radio_buttons(Rect::default(), &[tr("As in the system"), "English", "Русский"]);
    lang.value = s.language.index();
    let lang_id = d.add(lang);
    let lang_label = d.add(Label::new(Rect::default(), tr("~L~anguage"), Some(lang_id)));

    // Окна при запуске.
    let mut wins = Cluster::radio_buttons(Rect::default(), &[tr("Where they were"), tr("Cascade"), tr("Tile"), tr("As the program opens them")]);
    wins.value = s.windows_at_start.index();
    let wins_id = d.add(wins);
    let wins_label = d.add(Label::new(Rect::default(), tr("~W~indows at start"), Some(wins_id)));

    // Флажки.
    let mut opts = Cluster::check_boxes(Rect::default(), &[tr("Tile columns first"), tr("Swap mouse buttons")]);
    opts.value = (s.tile_columns_first as u32) | ((s.reverse_buttons as u32) << 1);
    let opts_id = d.add(opts);
    let opts_label = d.add(Label::new(Rect::default(), tr("~O~ptions"), Some(opts_id)));

    // Двойной щелчок.
    let mut dbl = InputLine::new(Rect::default(), 4);
    dbl.validator = Some(Box::new(RangeValidator::new(50, 5000)));
    let dbl_id = d.add(dbl);
    let dbl_label = d.add(Label::new(Rect::default(), tr("Dou~b~le click, ms:"), Some(dbl_id)));

    let ok = d.add(Button::new(Rect::default(), "O~K~", cm::OK, bf::DEFAULT));
    let cancel = d.add(Button::new(Rect::default(), tr("Cancel"), cm::CANCEL, bf::NORMAL));
    let defaults = d.add(Button::new(Rect::default(), tr("~D~efaults"), cm::YES, bf::NORMAL));

    let left = VBox::new()
        .add(theme_label)
        .add(item(list_id).min(30, 5).stretch(1))
        .add(item(about).min(30, 2))
        .space(1)
        .add(colors_label)
        .add(colors_id)
        .space(1)
        .add(pattern_label)
        // Четыре узора — в два столбца.
        .add(item(pattern_id).fixed_height(2));
    let right = VBox::new()
        .add(lang_label)
        .add(lang_id)
        .space(1)
        .add(wins_label)
        .add(wins_id)
        .space(1)
        .add(opts_label)
        .add(opts_id)
        .space(1)
        .add(HBox::new().add(dbl_label).add(item(dbl_id).fixed_width(6)).stretch(1))
        .stretch(1);
    d.set_layout(
        VBox::new()
            .margins(2, 1, 2, 0)
            .add(HBox::new().spacing(3).add(left).add(right))
            .space(1)
            .add(HBox::new().stretch(1).add(ok).add(cancel).add(defaults)),
    );
    d.adjust_size();
    // Текст — после раскладки: до неё у строки нулевая ширина, и она
    // прокрутилась бы в конец.
    if let Some(l) = d.win.group.find_mut::<InputLine>(dbl_id) {
        l.set_text(&s.double_click_ms.to_string());
    }
    d.select(list_id);
    let ids = Ids {
        list: list_id,
        about,
        colors: colors_id,
        pattern: pattern_id,
        lang: lang_id,
        wins: wins_id,
        opts: opts_id,
        dbl: dbl_id,
        theme_idx,
        pattern_idx,
    };
    (d, ids)
}

/// Показать выбранные тему, цвета и узор, если они поменялись с `shown`.
fn preview(app: &mut Program, ids: &Ids, themes: &[(String, Theme)], shown: &mut (usize, u32, u32)) {
    use crate::*;

    let t = app.find::<ListBox>(ids.list).map(|l| l.focused).unwrap_or(0);
    let c = app.find::<Cluster>(ids.colors).map(|c| c.value).unwrap_or(0);
    let p = app.find::<Cluster>(ids.pattern).map(|c| c.value).unwrap_or(0);
    if (t, c, p) != *shown {
        if c != shown.1 {
            set_color_mode(ColorChoice::at(c as usize).mode());
        }
        if t != shown.0 || c != shown.1 {
            app.palette = theme_palette(t, themes);
            let text = match t.checked_sub(1).and_then(|k| themes.get(k)) {
                Some((_, th)) => th.description.clone(),
                None => tr("The program's own colors.").to_string(),
            };
            if let Some(a) = app.find_mut::<StaticText>(ids.about) {
                a.text = text;
            }
        }
        if p != shown.2 {
            app.desktop_mut().set_pattern(PATTERNS[(p as usize).min(PATTERNS.len() - 1)]);
        }
        *shown = (t, c, p);
    }
}

/// Значения из закрытого диалога.
fn read_values(g: &crate::Group, ids: &Ids) -> Values {
    use crate::*;

    let list_focused = g.find::<ListBox>(ids.list).map(|l| l.focused).unwrap_or(0);
    let pattern_value = g.find::<Cluster>(ids.pattern).map(|c| c.value as usize).unwrap_or(0);
    Values {
        // Тема из настроек, которой нет в списке, остаётся, пока курсор не сдвинули.
        theme: if ids.theme_idx.is_none() && list_focused == 0 { None } else { Some(list_focused) },
        colors: g.find::<Cluster>(ids.colors).map(|c| c.value as usize).unwrap_or(0),
        // Свой узор (не из списка) остаётся, пока не выбран другой.
        pattern: if ids.pattern_idx.is_none() && pattern_value == 0 { None } else { Some(pattern_value) },
        language: g.find::<Cluster>(ids.lang).map(|c| c.value as usize).unwrap_or(0),
        windows: g.find::<Cluster>(ids.wins).map(|c| c.value as usize).unwrap_or(0),
        options: g.find::<Cluster>(ids.opts).map(|c| c.value).unwrap_or(0),
        double_click: g.find::<InputLine>(ids.dbl).map(|l| l.text()).unwrap_or_default(),
    }
}
