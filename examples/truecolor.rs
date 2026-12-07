//! Градиент RGB и откат: cargo run --example truecolor.

use tvision::color::{self, ColorMode};
use tvision::*;

struct Gradient {
    vs: ViewState,
}
impl View for Gradient {
    tvision::impl_view_basics!();
    fn size_policy(&self) -> tvision::layout::SizePolicy {
        tvision::layout::SizePolicy::EXPANDING
    }
    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(1);
        let h = self.vs.size.y.max(1);
        for y in 0..h {
            for x in 0..w {
                let r = (x * 255 / (w - 1).max(1)) as u32;
                let g = (y * 255 / (h - 1).max(1)) as u32;
                dc.write_char(x, y, ' ', color::rgb(0xFFFFFF, (r << 16) | (g << 8) | (255 - r)), 1);
            }
        }
    }
}
struct App;
impl AppHandler for App {
    fn handle_event(&mut self, _: &mut Program, ev: &mut Event) {
        let mode = match ev.command() {
            Some(200) => None,
            Some(201) => Some(ColorMode::TrueColor),
            Some(202) => Some(ColorMode::Xterm256),
            Some(203) => Some(ColorMode::Ansi16),
            _ => return,
        };
        color::set_color_mode(mode);
        ev.clear();
    }
}
fn main() -> std::io::Result<()> {
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~F2~ Авто", kb::F2, 200),
        StatusItem::new("~F3~ RGB", kb::F3, 201),
        StatusItem::new("~F4~ 256", kb::f(4), 202),
        StatusItem::new("~F5~ 16", kb::F5, 203),
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
    ])];
    let mut app = Program::with_terminal(None, Some(status))?;
    let mut w = Window::new(Rect::new(1, 1, 78, 23), "TrueColor и откат цветности", 1);
    let gradient = w.add(Gradient { vs: ViewState::new(Rect::default()) });
    w.set_layout(tvision::layout::VBox::new().add(tvision::layout::item(gradient).stretch(1)));
    app.insert_window(w);
    app.run(&mut App);
    Ok(())
}
