use super::*;
use crate::view::{sf, View};
use crate::widgets::*;
use crate::{cm, Rect};

fn ax(hint: i32, p: Policy) -> Ax {
    Ax::from_policy(p, hint)
}

#[test]
fn distribute_rules() {
    use Policy::*;
    // Лишнее — растягиваемым («Expanding» важнее «Preferred»).
    assert_eq!(distribute(30, &[ax(5, Fixed), ax(5, Preferred), ax(5, Expanding)]), [5, 5, 20]);
    // Нет «Expanding» — всем, кто может расти, поровну.
    assert_eq!(distribute(21, &[ax(5, Fixed), ax(5, Preferred), ax(5, Minimum)]), [5, 8, 8]);
    // Коэффициенты растяжения главнее политики.
    let mut a = ax(0, Preferred);
    a.stretch = 1;
    let mut b = ax(0, Preferred);
    b.stretch = 3;
    assert_eq!(distribute(20, &[a, b, ax(4, Expanding)]), [4, 12, 4]);
    // Максимум: упёрся — остальное другим.
    let c = ax(2, Expanding).refine(None, None, Some(4), 0);
    assert_eq!(distribute(20, &[c, ax(2, Expanding)]), [4, 16]);
    // Мало места: сжимаются сжимаемые, Fixed остаётся.
    assert_eq!(distribute(12, &[ax(10, Fixed), ax(10, Preferred)]), [10, 2]);
    // Пропорционально запасу сжатия.
    assert_eq!(distribute(15, &[ax(10, Preferred), ax(10, Preferred)]), [7, 8]);
    // Совсем мало: не меньше минимума (вылезет за край).
    assert_eq!(distribute(3, &[ax(10, Fixed), ax(10, Minimum)]), [10, 10]);
}

#[test]
fn split_is_exact() {
    assert_eq!(split(10, &[1, 1, 1]), [4, 3, 3]);
    assert_eq!(split(7, &[0, 2, 1]).iter().sum::<i32>(), 7);
    assert_eq!(split(5, &[0, 0]), [0, 0]);
}

fn group() -> Group {
    Group::new(Rect::new(0, 0, 60, 20))
}

fn bounds(g: &Group, id: ViewId) -> Rect {
    g.view(id).unwrap().vs().bounds()
}

#[test]
fn buttons_to_the_right() {
    let mut g = group();
    let ok = g.insert(Box::new(Button::new(Rect::default(), "O~K~", cm::OK, bf::DEFAULT)));
    let no = g.insert(Box::new(Button::new(Rect::default(), "Отмена", cm::CANCEL, bf::NORMAL)));
    g.set_layout(HBox::new().stretch(1).add(ok).add(no).margins(0, 0, 2, 0));
    assert_eq!(bounds(&g, no), Rect::new(48, 0, 58, 2));
    assert_eq!(bounds(&g, ok), Rect::new(37, 0, 47, 2)); // промежуток 1
}

#[test]
fn form_columns_and_rows() {
    let mut g = group();
    let a = g.insert(Box::new(InputLine::new(Rect::default(), 20)));
    let b = g.insert(Box::new(InputLine::new(Rect::default(), 5)));
    let la = g.insert(Box::new(Label::new(Rect::default(), "~И~мя:", Some(a))));
    let lb = g.insert(Box::new(Label::new(Rect::default(), "~Д~линная подпись:", Some(b))));
    g.set_layout(Form::new().margin(1).row(la, a).row(lb, b));
    // Столбец подписей — по самой длинной («Длинная подпись:» 16 + 1), дальше промежуток 1.
    assert_eq!(bounds(&g, la), Rect::new(1, 1, 18, 2));
    assert_eq!(bounds(&g, lb), Rect::new(1, 3, 18, 4));
    // Поля — с одного столбца и до правого поля (строки ввода тянутся).
    assert_eq!(bounds(&g, a), Rect::new(19, 1, 59, 2));
    assert_eq!(bounds(&g, b), Rect::new(19, 3, 59, 4));
}

#[test]
fn grid_spans_and_stretch() {
    let mut g = group();
    let ids: Vec<ViewId> = (0..4).map(|_| g.insert(Box::new(Button::new(Rect::default(), "X", cm::OK, bf::NORMAL)))).collect();
    let wide = g.insert(Box::new(InputLine::new(Rect::default(), 10)));
    g.set_layout(
        Grid::new()
            .span(0, 0, 1, 2, wide)
            .cell(1, 0, ids[0])
            .cell(1, 1, ids[1])
            .cell(2, 0, ids[2])
            .cell(2, 1, ids[3])
            .col_stretch(0, 1)
            .col_stretch(1, 1),
    );
    // Два столбца поровну (60 - 1 промежуток → 30 и 29); кнопки — 10 шириной, слева в клетке.
    assert_eq!(bounds(&g, wide), Rect::new(0, 0, 60, 1));
    assert_eq!(bounds(&g, ids[1]), Rect::new(31, 1, 41, 3));
    assert_eq!(bounds(&g, ids[2]), Rect::new(0, 3, 10, 5));
}

#[test]
fn hidden_items_take_no_space() {
    let mut g = group();
    let a = g.insert(Box::new(Button::new(Rect::default(), "A", cm::OK, bf::NORMAL)));
    let b = g.insert(Box::new(Button::new(Rect::default(), "B", cm::OK, bf::NORMAL)));
    let c = g.insert(Box::new(Button::new(Rect::default(), "C", cm::OK, bf::NORMAL)));
    g.set_layout(HBox::new().add(a).add(b).add(c));
    assert_eq!(bounds(&g, c).a.x, 22);
    g.view_mut(b).unwrap().vs_mut().state &= !sf::VISIBLE;
    g.apply_layout();
    assert_eq!(bounds(&g, c).a.x, 11);
}

#[test]
fn nested_with_alignment_and_space() {
    let mut g = group();
    let t = g.insert(Box::new(StaticText::new(Rect::default(), "Заголовок")));
    let list = g.insert(Box::new(ListBox::new(Rect::default(), 1, None)));
    let ok = g.insert(Box::new(Button::new(Rect::default(), "OK", cm::OK, bf::NORMAL)));
    g.set_layout(VBox::new().add(item(t).align_h(Alignment::Center)).space(1).add(list).add(item(ok).align_h(Alignment::End)));
    assert_eq!(bounds(&g, t), Rect::new(25, 0, 34, 1)); // по центру
    assert_eq!(bounds(&g, list), Rect::new(0, 2, 60, 18)); // всё оставшееся
    assert_eq!(bounds(&g, ok), Rect::new(50, 18, 60, 20)); // справа внизу
}

#[test]
fn item_overrides() {
    let mut g = group();
    let a = g.insert(Box::new(InputLine::new(Rect::default(), 30)));
    let b = g.insert(Box::new(InputLine::new(Rect::default(), 30)));
    g.set_layout(HBox::new().spacing(0).add(item(a).fixed_width(10)).add(item(b).max_width(20)));
    assert_eq!(bounds(&g, a), Rect::new(0, 0, 10, 1));
    assert_eq!(bounds(&g, b), Rect::new(10, 0, 30, 1)); // упёрлась в максимум
}

fn dialog() -> (Dialog, ViewId, ViewId) {
    let mut d = Dialog::centered(30, 8, "Тест");
    let name = d.add(InputLine::new(Rect::default(), 20));
    let ln = d.add(Label::new(Rect::default(), "~И~мя:", Some(name)));
    let ok = d.add(Button::new(Rect::default(), "O~K~", cm::OK, bf::DEFAULT));
    d.set_layout(VBox::new().margins(1, 1, 1, 0).add(HBox::new().add(ln).add(name)).stretch(1).add(HBox::new().stretch(1).add(ok)));
    (d, name, ok)
}

#[test]
fn window_resize_relayouts() {
    let (mut d, name, ok) = dialog();
    assert_eq!(d.win.group.view(ok).unwrap().vs().bounds(), Rect::new(18, 5, 28, 7));
    // Окно шире и выше: строка ввода тянется, кнопка едет в угол.
    d.change_bounds(Rect::new(0, 0, 50, 12));
    assert_eq!(d.win.group.view(name).unwrap().vs().bounds(), Rect::new(8, 2, 48, 3));
    assert_eq!(d.win.group.view(ok).unwrap().vs().bounds(), Rect::new(38, 9, 48, 11));
    // Меньше минимума раскладки окно не сделать.
    let (min, _) = d.size_limits(Point::new(80, 25));
    assert_eq!(min, crate::widgets::window::MIN_WIN_SIZE); // раскладке хватает 13×6
}

#[test]
fn adjust_size_fits_hint() {
    let (mut d, name, _) = dialog();
    d.adjust_size();
    // Ширина: 1 + «Имя:»(5) + 1 + строка(22) + 1 + рамка 2 = 32; высота: 1 + 1 + 2 + рамка 2 = 6.
    assert_eq!(d.win.group.vs.size, Point::new(32, 6));
    assert_eq!(d.win.group.view(name).unwrap().vs().bounds(), Rect::new(8, 2, 30, 3));
}
