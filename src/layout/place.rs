//! Раскладка: измерение элементов и расстановка по месту.

use super::*;

impl Layout {
    pub(super) fn measure_item(it: &mut Item, g: &Group) -> Measure {
        let (mut x, mut y, spacer, hidden) = match &mut it.content {
            Content::View(id) => match g.view(*id) {
                None => (Ax::ZERO, Ax::ZERO, false, true),
                Some(v) if !v.vs().is_visible() => (Ax::ZERO, Ax::ZERO, false, true),
                Some(v) => {
                    let natural = *it.natural.get_or_insert(v.vs().size);
                    let hint = v.size_hint().unwrap_or(natural);
                    let pol = it.policy.unwrap_or_else(|| v.size_policy());
                    // Пустой размер у растягивающихся — разумный минимум.
                    let hx = if hint.x <= 0 {
                        if pol.h.expanding() {
                            10
                        } else {
                            1
                        }
                    } else {
                        hint.x
                    };
                    let hy = if hint.y <= 0 {
                        if pol.v.expanding() {
                            3
                        } else {
                            1
                        }
                    } else {
                        hint.y
                    };
                    let (mut x, mut y) = (Ax::from_policy(pol.h, hx), Ax::from_policy(pol.v, hy));
                    // Минимум по умолчанию (как minimumSizeHint в Qt): подпись не
                    // уже своего текста, растягивающиеся — до 5×3.
                    for (a, p, lim) in [(&mut x, pol.h, 5), (&mut y, pol.v, 3)] {
                        match p {
                            Policy::Preferred => a.min = a.hint,
                            Policy::Expanding => a.min = a.hint.min(lim),
                            _ => {}
                        }
                        if a.min >= a.hint {
                            a.shrink = false;
                        }
                    }
                    (x, y, false, false)
                }
            },
            Content::Space => {
                let pol = it.policy.unwrap_or(SizePolicy::new(Policy::Minimum, Policy::Minimum));
                (Ax::from_policy(pol.h, it.hint.0.unwrap_or(0)), Ax::from_policy(pol.v, it.hint.1.unwrap_or(0)), true, false)
            }
            Content::Layout(l) => {
                let m = l.measure(g);
                let mut x = m.x;
                let mut y = m.y;
                if let Some(p) = it.policy {
                    x = Ax::from_policy(p.h, x.hint);
                    y = Ax::from_policy(p.v, y.hint);
                }
                (x, y, false, false)
            }
        };
        if hidden {
            let m = Measure { x, y, spacer, hidden };
            it.last = Some(m);
            return m;
        }
        let (hint_x, hint_y) = match it.content {
            Content::Space => (None, None), // уже учтено
            _ => it.hint,
        };
        x = x.refine(hint_x, it.min.0, it.max.0, it.stretch);
        y = y.refine(hint_y, it.min.1, it.max.1, it.stretch);
        let m = Measure { x, y, spacer, hidden };
        it.last = Some(m);
        m
    }

    pub(super) fn measure_cached(it: &Item) -> Measure {
        it.last.unwrap_or(Measure { x: Ax::ZERO, y: Ax::ZERO, spacer: false, hidden: true })
    }

    pub(super) fn measure(&mut self, g: &Group) -> Measure {
        let ms: Vec<Measure> = self.items.iter_mut().map(|it| Self::measure_item(it, g)).collect();
        let (mut x, mut y) = match self.kind {
            Kind::HBox => {
                let gaps = gaps(&ms, self.spacing.x);
                (sum_axes(ms.iter().filter(|m| !m.hidden).map(|m| m.x), gaps), max_axes(ms.iter().filter(|m| !m.hidden).map(|m| m.y)))
            }
            Kind::VBox => {
                let gaps = gaps(&ms, self.spacing.y);
                (max_axes(ms.iter().filter(|m| !m.hidden).map(|m| m.x)), sum_axes(ms.iter().filter(|m| !m.hidden).map(|m| m.y), gaps))
            }
            Kind::Grid => {
                let (cols, rows) = self.grid_axes(&ms);
                let cg = self.spacing.x * (cols.iter().filter(|c| c.1).count() as i32 - 1).max(0);
                let rg = self.spacing.y * (rows.iter().filter(|c| c.1).count() as i32 - 1).max(0);
                (sum_axes(cols.iter().map(|c| c.0), cg), sum_axes(rows.iter().map(|c| c.0), rg))
            }
        };
        let mx = self.margins.left + self.margins.right;
        let my = self.margins.top + self.margins.bottom;
        for (a, m) in [(&mut x, mx), (&mut y, my)] {
            a.min += m;
            a.hint += m;
            a.max = (a.max + m).min(MAX_SIZE);
            a.stretch = 0;
        }
        Measure { x, y, spacer: false, hidden: false }
    }

    /// Ограничения столбцов и строк сетки: (ось, есть ли видимые элементы).
    pub(super) fn grid_axes(&self, ms: &[Measure]) -> (AxLines, AxLines) {
        let ncols = self.cells.iter().map(|c| c.1 + c.3).max().unwrap_or(0).max(self.col_stretch.len());
        let nrows = self.cells.iter().map(|c| c.0 + c.2).max().unwrap_or(0).max(self.row_stretch.len());
        let lines = |n: usize, stretch: &[u16], pos: &dyn Fn(&CellSpan) -> (usize, usize), ax: &dyn Fn(&Measure) -> Ax, gap: i32| {
            let mut v: Vec<(Ax, bool)> = (0..n)
                .map(|i| (Ax { min: 0, hint: 0, max: 0, grow: 0, shrink: true, stretch: stretch.get(i).copied().unwrap_or(0) }, false))
                .collect();
            // Сначала элементы на одну клетку.
            for (c, m) in self.cells.iter().zip(ms) {
                let (p, span) = pos(c);
                if m.hidden || span != 1 {
                    continue;
                }
                let a = ax(m);
                let l = &mut v[p];
                l.0.min = l.0.min.max(a.min);
                l.0.hint = l.0.hint.max(a.hint);
                l.0.max = l.0.max.max(a.max);
                l.0.grow = l.0.grow.max(a.grow);
                l.0.shrink &= a.shrink;
                l.1 = true;
            }
            // Потом широкие: не хватает места — добавить последней линии.
            for (c, m) in self.cells.iter().zip(ms) {
                let (p, span) = pos(c);
                if m.hidden || span == 1 {
                    continue;
                }
                let a = ax(m);
                let have: i32 = v[p..p + span].iter().map(|l| l.0.hint).sum::<i32>() + gap * (span as i32 - 1);
                let last = &mut v[p + span - 1];
                if a.hint > have {
                    last.0.hint += a.hint - have;
                    last.0.min = last.0.min.max(last.0.hint.min(a.min));
                }
                last.0.max = last.0.max.max(last.0.hint);
                if a.grow > 0 && v[p..p + span].iter().all(|l| l.0.grow == 0) {
                    v[p + span - 1].0.grow = a.grow;
                    v[p + span - 1].0.max = MAX_SIZE;
                }
                for l in &mut v[p..p + span] {
                    l.1 = true;
                }
            }
            for l in &mut v {
                l.0.max = l.0.max.max(l.0.hint);
                if l.0.stretch > 0 && l.0.max <= l.0.hint {
                    l.0.max = MAX_SIZE; // растягиваемый столбец может расти
                }
            }
            v
        };
        let cols = lines(ncols, &self.col_stretch, &|c| (c.1, c.3), &|m| m.x, self.spacing.x);
        let rows = lines(nrows, &self.row_stretch, &|c| (c.0, c.2), &|m| m.y, self.spacing.y);
        (cols, rows)
    }

    pub(super) fn place(&mut self, r: Rect, out: &mut Vec<(ViewId, Rect)>) {
        let inner = Rect::new(r.a.x + self.margins.left, r.a.y + self.margins.top, r.b.x - self.margins.right, r.b.y - self.margins.bottom);
        // Измерения уже свежие (measure вызван выше по дереву).
        let ms: Vec<Measure> = self.items.iter_mut().map(|it| Self::measure_cached(it)).collect();
        match self.kind {
            Kind::HBox | Kind::VBox => {
                let horiz = self.kind == Kind::HBox;
                let spacing = if horiz { self.spacing.x } else { self.spacing.y };
                let (len, cross) =
                    if horiz { (inner.b.x - inner.a.x, inner.b.y - inner.a.y) } else { (inner.b.y - inner.a.y, inner.b.x - inner.a.x) };
                let flags = gap_flags(&ms);
                let total_gaps = flags.iter().filter(|&&f| f).count() as i32 * spacing;
                let axes: Vec<Ax> = ms
                    .iter()
                    .map(|m| {
                        if m.hidden {
                            Ax::ZERO
                        } else if horiz {
                            m.x
                        } else {
                            m.y
                        }
                    })
                    .collect();
                let sizes = distribute(len - total_gaps, &axes);
                let mut pos = 0;
                for i in 0..self.items.len() {
                    if ms[i].hidden {
                        continue;
                    }
                    if flags[i] {
                        pos += spacing;
                    }
                    let it = &self.items[i];
                    let (main_al, cross_al) = if horiz { (it.halign, it.valign) } else { (it.valign, it.halign) };
                    let (ma, ca) = if horiz { (ms[i].x, ms[i].y) } else { (ms[i].y, ms[i].x) };
                    let (msz, moff) = if main_al == Alignment::Fill { (sizes[i], 0) } else { fit(&ma, sizes[i], main_al) };
                    let (csz, coff) = fit(&ca, cross, cross_al);
                    let b = if horiz {
                        Rect::new(inner.a.x + pos + moff, inner.a.y + coff, inner.a.x + pos + moff + msz, inner.a.y + coff + csz)
                    } else {
                        Rect::new(inner.a.x + coff, inner.a.y + pos + moff, inner.a.x + coff + csz, inner.a.y + pos + moff + msz)
                    };
                    Self::place_item(&mut self.items[i], b, out);
                    pos += sizes[i];
                }
            }
            Kind::Grid => {
                let (cols, rows) = self.grid_axes(&ms);
                let offsets = |lines: &[(Ax, bool)], len: i32, gap: i32| -> (Vec<i32>, Vec<i32>) {
                    let n_vis = lines.iter().filter(|l| l.1).count() as i32;
                    let axes: Vec<Ax> = lines.iter().map(|l| if l.1 { l.0 } else { Ax::ZERO }).collect();
                    let sizes = distribute(len - gap * (n_vis - 1).max(0), &axes);
                    let mut off = Vec::with_capacity(lines.len());
                    let mut p = 0;
                    let mut first = true;
                    for (i, l) in lines.iter().enumerate() {
                        if l.1 {
                            if !first {
                                p += gap;
                            }
                            first = false;
                        }
                        off.push(p);
                        p += sizes[i];
                    }
                    (off, sizes)
                };
                let (cx, cw) = offsets(&cols, inner.b.x - inner.a.x, self.spacing.x);
                let (ry, rh) = offsets(&rows, inner.b.y - inner.a.y, self.spacing.y);
                for (i, measured) in ms.iter().enumerate().take(self.items.len()) {
                    if measured.hidden {
                        continue;
                    }
                    let (r0, c0, rs, cs) = self.cells[i];
                    let x = cx[c0];
                    let w = cx[c0 + cs - 1] + cw[c0 + cs - 1] - x;
                    let y = ry[r0];
                    let h = ry[r0 + rs - 1] + rh[r0 + rs - 1] - y;
                    let it = &self.items[i];
                    let (sw, ox) = fit(&measured.x, w, it.halign);
                    let (sh, oy) = fit(&measured.y, h, it.valign);
                    let b = Rect::new(inner.a.x + x + ox, inner.a.y + y + oy, inner.a.x + x + ox + sw, inner.a.y + y + oy + sh);
                    Self::place_item(&mut self.items[i], b, out);
                }
            }
        }
    }

    pub(super) fn place_item(it: &mut Item, b: Rect, out: &mut Vec<(ViewId, Rect)>) {
        match &mut it.content {
            Content::View(id) => out.push((*id, b)),
            Content::Layout(l) => l.place(b, out),
            Content::Space => {}
        }
    }
}
