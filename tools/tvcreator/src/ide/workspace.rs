//! Расположение панелей и прокрутка холста.
use super::*;

impl Ide {
    pub(super) fn remember_panels(&mut self, app: &Program) {
        if let Some(w) = app.find::<MainWindow>(self.window) {
            self.settings.set("panels", w.panel_settings());
        }
    }

    pub(super) fn configure_panels(&mut self, app: &mut Program) {
        let Some(w) = app.find::<MainWindow>(self.window) else { return };
        let config = w.panel_settings();
        let value =
            format!("{}, {}", config.get("left").and_then(Json::as_i64).unwrap_or(30), config.get("right").and_then(Json::as_i64).unwrap_or(40));
        let Some(value) = input_box(app, "Панели", "~Ш~ирина слева, справа (12…160)", &value, 20) else { return };
        let widths: Vec<_> = value.split(',').map(|s| s.trim().parse::<i64>()).collect();
        if widths.len() != 2 || widths.iter().any(|n| !matches!(n, Ok(12..=160))) {
            self.error(app, "Нужны два числа от 12 до 160 через запятую.");
            return;
        }
        let mut config = config;
        config.set("left", Json::from_i64(*widths[0].as_ref().unwrap()));
        config.set("right", Json::from_i64(*widths[1].as_ref().unwrap()));
        if let Some(w) = app.find_mut::<MainWindow>(self.window) {
            w.apply_panel_settings(&config);
        }
        self.remember_panels(app);
        self.save_settings();
    }

    pub(super) fn sync_workspace(&mut self, app: &mut Program) {
        if let Some(w) = app.find_mut::<MainWindow>(self.window) {
            w.adapt();
        }
        let Some(c) = app.find_mut::<Canvas>(self.ids.2) else { return };
        c.scroll_limit();
        let (size, scroller) = (c.vs.size, c.scroller.clone());
        for (id, value, max, page) in [
            (scroller.h_scroll, scroller.delta.x, (scroller.limit.x - size.x).max(0), (size.x / 2).max(1)),
            (scroller.v_scroll, scroller.delta.y, (scroller.limit.y - size.y).max(0), (size.y - 1).max(1)),
        ] {
            if let Some(bar) = id.and_then(|id| app.find_mut::<ScrollBar>(id)) {
                bar.set_params(value, 0, max, page, 1);
            }
        }
    }
}
