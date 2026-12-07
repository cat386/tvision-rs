//! cargo run --example time_fields.

use std::time::Duration;
use tvision::layout::{item, HBox, VBox};
use tvision::program::NoHandler;
use tvision::*;

fn main() -> std::io::Result<()> {
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    let mut w = Window::new(Rect::new(2, 2, 72, 15), "Время и длительность", 1);
    let title = w.add(StaticText::new(Rect::default(), "Выберите часть курсором; ↑ ↓ / PgUp PgDn / колесо или ▴▾."));
    let time = w.add(TimePicker::new(Rect::default(), TimeOfDay::new(12, 30, 0).unwrap()));
    let duration = w.add(DurationEdit::new(Rect::default(), Duration::from_secs(5400)).with_range(Duration::ZERO, Duration::from_secs(48 * 3600)));
    let time_label = w.add(Label::new(Rect::default(), "~В~ремя:", Some(time)));
    let duration_label = w.add(Label::new(Rect::default(), "~Д~лительность:", Some(duration)));
    w.set_layout(
        VBox::new()
            .margins(1, 1, 1, 1)
            .spacing(1)
            .add(title)
            .add(HBox::new().add(time_label).add(item(time).stretch(1)))
            .add(HBox::new().add(duration_label).add(item(duration).stretch(1))),
    );
    w.select(time);
    app.insert_window(w);
    app.run(&mut NoHandler);
    Ok(())
}
