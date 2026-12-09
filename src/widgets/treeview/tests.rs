//! Тесты дерева.

use crate::geometry::Rect;

use super::node::{CheckState, TreeNode};
use super::rows::Hit;
use super::tree::TreeView;

fn sample() -> Vec<TreeNode> {
    vec![
        TreeNode::new("src")
            .expanded(true)
            .child(TreeNode::new("main.rs"))
            .child(TreeNode::new("widgets").child(TreeNode::new("tree.rs")).child(TreeNode::new("table.rs"))),
        TreeNode::new("Cargo.toml"),
    ]
}

fn texts(t: &TreeView) -> Vec<String> {
    (0..t.row_count()).map(|i| t.node(t.row_path(i).unwrap()).unwrap().text.clone()).collect()
}

#[test]
fn rows_expand_collapse() {
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), sample(), None, None);
    assert_eq!(texts(&t), ["src", "main.rs", "widgets", "Cargo.toml"]);
    t.expand(&[0, 1]);
    assert_eq!(t.row_count(), 6);
    assert_eq!(t.path_texts(&[0, 1, 1]), ["src", "widgets", "table.rs"]);
    // Курсор внутри сворачиваемой ветки встаёт на её корень.
    assert!(t.select_path(&[0, 1, 0]));
    t.collapse(&[0]);
    assert_eq!(t.cursor_path(), Some(vec![0]));
    assert_eq!(t.row_count(), 2);
}

#[test]
fn select_path_expands_ancestors() {
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), sample(), None, None);
    t.collapse_all();
    assert_eq!(t.row_count(), 2);
    assert!(t.select_path(&[0, 1, 1]));
    assert_eq!(t.current().unwrap().text, "table.rs");
    assert!(!t.select_path(&[5]));
}

#[test]
fn lazy_loading() {
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let c = calls.clone();
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), vec![TreeNode::new("корень").lazy()], None, None).with_loader(move |path, n| {
        c.set(c.get() + 1);
        if path.len() < 3 {
            (0..2).map(|i| TreeNode::new(&format!("{}.{}", n.text, i)).lazy()).collect()
        } else {
            Vec::new()
        }
    });
    assert_eq!(t.row_count(), 1);
    t.expand(&[0]);
    assert_eq!(texts(&t), ["корень", "корень.0", "корень.1"]);
    t.collapse(&[0]);
    t.expand(&[0]);
    assert_eq!(calls.get(), 1, "дети загружаются один раз");
    // Лист: загрузчик вернул пусто — стрелки больше нет.
    t.expand_subtree(&[0], 5);
    assert_eq!(t.find_text("корень.0.1"), Some(vec![0, 0, 1]));
    assert!(!t.node(&[0, 0, 1]).unwrap().has_children());
    assert_eq!(t.row_count(), 7);
}

#[test]
fn checks_tristate() {
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), sample(), None, None).checkboxes(true);
    t.set_checked(&[0, 1, 0], true);
    assert_eq!(t.check_state(&[0, 1]), CheckState::Partial);
    assert_eq!(t.check_state(&[0]), CheckState::Partial);
    t.toggle_check(&[0]);
    assert_eq!(t.check_state(&[0]), CheckState::Checked);
    assert_eq!(t.checked_paths(), vec![vec![0, 0], vec![0, 1, 0], vec![0, 1, 1]]);
    t.toggle_check(&[0]);
    assert!(t.checked_paths().is_empty());
}

#[test]
fn insert_and_remove_keep_cursor() {
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), sample(), None, None);
    t.select_path(&[1]); // Cargo.toml
    t.insert(None, 0, TreeNode::new("README.md"));
    assert_eq!(t.current().unwrap().text, "Cargo.toml");
    assert_eq!(t.cursor_path(), Some(vec![2]));
    // Удаление узла курсора — курсор на предыдущего брата (следующего нет).
    t.remove(&[2]);
    assert_eq!(t.current().unwrap().text, "src");
    // Удаление единственного ребёнка — курсор на родителя.
    let p = t.push(Some(&[0]), TreeNode::new("x")).unwrap(); // у README.md детей не было
    assert!(t.select_path(&p));
    t.remove(&p);
    assert_eq!(t.cursor_path(), Some(vec![0]));
}

#[test]
fn segments_and_hit() {
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), sample(), None, None);
    t.expand(&[0, 1]);
    let line = |t: &TreeView, i: usize| t.segments(i, 0, 0).into_iter().map(|s| s.0).collect::<String>();
    assert_eq!(line(&t, 0), "├▾ src");
    assert_eq!(line(&t, 1), "│ ├─ main.rs");
    assert_eq!(line(&t, 3), "│   ├─ tree.rs"); // `widgets` — последний у `src`: вертикали нет
    assert_eq!(line(&t, 4), "│   └─ table.rs");
    assert_eq!(line(&t, 5), "└─ Cargo.toml");
    assert_eq!(t.hit(2, 3), Hit::Marker);
    assert_eq!(t.hit(2, 6), Hit::Text);
    let t = TreeView::new(Rect::new(0, 0, 30, 10), sample(), None, None).lines(false).checkboxes(true);
    assert_eq!(line(&t, 0), " ▾ [ ] src");
    assert_eq!(line(&t, 1), "   ─ [ ] main.rs".replace('─', " "));
    assert_eq!(t.hit(0, 3), Hit::Check);
}

#[test]
fn quick_search_finds_visible() {
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), sample(), None, None);
    assert!(t.quick_search('c'));
    assert_eq!(t.current().unwrap().text, "Cargo.toml");
    assert!(!t.quick_search('z'));
    assert_eq!(t.current().unwrap().text, "Cargo.toml");
}

#[test]
fn row_buffers_match_independent_walk() {
    // Пути и направляющие из общих буферов сверяются с независимым обходом
    // после раскрытий, сворачиваний и повторных перестроек.
    fn walk(nodes: &[TreeNode], prefix: &mut Vec<usize>, guides: &mut Vec<bool>, out: &mut Vec<(Vec<usize>, Vec<bool>, bool)>) {
        for (i, n) in nodes.iter().enumerate() {
            let last = i + 1 == nodes.len();
            prefix.push(i);
            out.push((prefix.clone(), guides.clone(), last));
            if n.expanded && !n.children.is_empty() {
                guides.push(!last);
                walk(&n.children, prefix, guides, out);
                guides.pop();
            }
            prefix.pop();
        }
    }
    fn check(t: &TreeView) {
        let mut want = Vec::new();
        walk(&t.roots, &mut Vec::new(), &mut Vec::new(), &mut want);
        assert_eq!(t.rows.len(), want.len());
        for (r, (path, guides, last)) in t.rows.iter().zip(&want) {
            assert_eq!(t.path_of(r), path.as_slice());
            assert_eq!(t.guides_of(r), guides.as_slice());
            assert_eq!(r.last, *last);
        }
    }
    let deep = |name: &str| {
        TreeNode::new(name)
            .child(TreeNode::new("a").child(TreeNode::new("a1")).child(TreeNode::new("a2").child(TreeNode::new("a2x"))))
            .child(TreeNode::new("b"))
    };
    let mut t = TreeView::new(Rect::new(0, 0, 30, 10), vec![deep("x"), deep("y"), TreeNode::new("z")], None, None);
    check(&t);
    for path in [&[0][..], &[0, 0], &[0, 0, 1], &[1], &[1, 0], &[0, 0], &[0], &[1, 0, 1]] {
        let open = t.node(path).is_some_and(|n| !n.expanded);
        t.set_expanded(path, open);
        check(&t);
    }
    assert!(t.select_path(&[0, 0, 1, 0]));
    check(&t);
    assert_eq!(t.cursor_path(), Some(vec![0, 0, 1, 0]));
}
