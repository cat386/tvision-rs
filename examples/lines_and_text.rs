//! Line и ColoredText: разделители с соединениями и вложенные HBox/VBox.
//! `cargo run --example lines_and_text`. Ctrl+F5 — размер, F5 — распахнуть.
//! Линии и статический текст не имеют пользовательских событий или данных формы.

use tvision::layout::{item, HBox, VBox};
use tvision::program::NoHandler;
use tvision::*;

fn example_window(palette: &[color::Attr]) -> Window {
    let mut w = Window::new(Rect::new(1, 1, 77, 20), "Линии и текст", 1);
    let heading = w.add(StaticText::new(Rect::default(), "\x03Разделители следуют за размером окна"));
    let single = w.add(Line::horizontal(Rect::default()).to_frame());
    let vertical = w.add(Line::vertical(Rect::default()));
    let double = w.add(Line::horizontal(Rect::default()).double().to_frame());
    let left = w.add(StaticText::new(Rect::default(), "Обычный StaticText\nЦвет выбирается палитрой.\n\nВертикальная линия справа."));
    // Собственный атрибут обходит палитру StaticText. Берём акцент из текущей
    // темы окна, вместо того чтобы фиксировать фон и цвет BIOS в примере.
    let accent = palette[w.palette[2] as usize - 1];
    let right = w.add(ColoredText::colored(Rect::default(), "ColoredText = StaticText\nЯвный атрибут из темы.\n\nСнизу — двойная линия.", accent));
    let footer = w.add(StaticText::new(
        Rect::default(),
        "Линии соединяются между собой и с рамкой.\nHBox делит ширину; VBox располагает разделы по вертикали.",
    ));
    w.set_layout(
        VBox::new()
            .margins(1, 0, 1, 0)
            .spacing(0)
            .add(heading)
            .add(single)
            .add(
                item(HBox::new().spacing(1).add(item(left).stretch(1).expand()).add(vertical).add(item(right).stretch(1).expand()))
                    .stretch(1)
                    .expand(),
            )
            .add(double)
            .add(footer),
    );
    w
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~Ctrl+F5~ Размер", kb::CTRL_F5, cm::RESIZE),
        StatusItem::new("~F5~ Распахнуть", kb::F5, cm::ZOOM),
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
    ])];
    let mut app = Program::with_terminal(None, Some(status))?;
    app.insert_window(example_window(&app.palette));
    app.run(&mut NoHandler);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    #[test]
    fn lines_relayout_and_text_uses_theme_accent() {
        let mut palette = color::palettes::APP_COLOR.to_vec();
        palette[color::palettes::BLUE_WINDOW[2] as usize - 1] = color::attr(14, 1);
        let mut w = example_window(&palette);
        let line = w.group.children.iter().find(|v| v.as_any().downcast_ref::<Line>().is_some_and(|l| !l.vertical)).unwrap().vs().id;
        let before = w.group.find::<Line>(line).unwrap().vs.size.x;
        w.change_bounds(Rect::new(1, 1, 65, 17));
        assert!(w.group.find::<Line>(line).unwrap().vs.size.x < before);
        let colored = w.group.children.iter().filter_map(|v| v.as_any().downcast_ref::<StaticText>()).find(|t| t.attr.is_some()).unwrap();
        assert_eq!(colored.attr, Some(color::attr(14, 1)));
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        app.palette = palette;
        app.insert_window(w);
        app.redraw();
        let text = app.screen_text();
        assert!(text.contains("Обычный StaticText") && text.contains("ColoredText = StaticText"), "{text}");
        assert!(text.contains('─') && text.contains('│') && text.contains('═'), "{text}");
    }
}
