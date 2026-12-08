//! Ограничения по оси и раздача места (алгоритм Qt).

use super::*;

/// Ограничения строк или столбцов сетки: (ось, есть ли видимые элементы).
pub(super) type AxLines = Vec<(Ax, bool)>;
/// Положение элемента в сетке: (строка, столбец, строк, столбцов).
pub(super) type CellSpan = (usize, usize, usize, usize);

/// Что известно о размере элемента по одной оси.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ax {
    pub(super) min: i32,
    pub(super) hint: i32,
    pub(super) max: i32,
    /// 0 — не растёт, 1 — может расти, 2 — хочет расти.
    pub(super) grow: u8,
    pub(super) shrink: bool,
    pub(super) stretch: u16,
}

impl Ax {
    pub(super) const ZERO: Ax = Ax { min: 0, hint: 0, max: 0, grow: 0, shrink: false, stretch: 0 };

    pub(super) fn from_policy(p: Policy, hint: i32) -> Ax {
        let hint = hint.max(0);
        let (min, max) = match p {
            Policy::Fixed => (hint, hint),
            Policy::Minimum => (hint, MAX_SIZE),
            Policy::Maximum => (0, hint),
            Policy::Preferred | Policy::Expanding => (0, MAX_SIZE),
            Policy::Ignored => (0, MAX_SIZE),
        };
        let hint = if p == Policy::Ignored { 0 } else { hint };
        let grow = if p.expanding() {
            2
        } else if p.can_grow() {
            1
        } else {
            0
        };
        Ax { min, hint, max, grow, shrink: p.can_shrink(), stretch: 0 }
    }

    /// Применить явные уточнения элемента.
    pub(super) fn refine(mut self, hint: Option<i32>, min: Option<i32>, max: Option<i32>, stretch: u16) -> Ax {
        if let Some(h) = hint {
            self.hint = h.max(0);
        }
        if let Some(m) = min {
            self.min = m.max(0);
        }
        if let Some(m) = max {
            self.max = m.max(0);
            if self.max <= self.hint {
                self.grow = 0;
            }
        }
        if stretch > 0 {
            self.stretch = stretch;
        }
        self.max = self.max.max(self.min);
        self.hint = self.hint.clamp(self.min, self.max);
        if self.min >= self.hint {
            self.shrink = false;
        }
        if self.max <= self.hint && stretch == 0 {
            self.grow = 0;
        }
        self
    }
}

/// Разделить `amount` пропорционально весам (целыми, остаток — тем, у
/// кого больше дробная часть).
pub(super) fn split(amount: i32, weights: &[i64]) -> Vec<i32> {
    let total: i64 = weights.iter().sum();
    if total <= 0 || amount <= 0 {
        return vec![0; weights.len()];
    }
    let mut out: Vec<i32> = weights.iter().map(|w| (amount as i64 * w / total) as i32).collect();
    let mut rest = amount - out.iter().sum::<i32>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse((amount as i64 * weights[i]) % total));
    for &i in order.iter().cycle() {
        if rest == 0 {
            break;
        }
        if weights[i] > 0 {
            out[i] += 1;
            rest -= 1;
        }
    }
    out
}

/// Раздать `total` клеток элементам по их ограничениям (алгоритм Qt).
pub(super) fn distribute(total: i32, axes: &[Ax]) -> Vec<i32> {
    if axes.iter().any(|a| a.stretch > 0) {
        if let Some(v) = distribute_stretch(total, axes) {
            return v;
        }
    }
    let mut sizes: Vec<i32> = axes.iter().map(|a| a.hint).collect();
    let sum: i32 = sizes.iter().sum();
    if total >= sum {
        let mut extra = total - sum;
        // Кто получает лишнее: «хочет расти» → «может расти».
        let pick = |a: &Ax| -> i64 {
            if axes.iter().any(|a| a.grow == 2) {
                (a.grow == 2) as i64
            } else {
                (a.grow >= 1) as i64
            }
        };
        let mut open: Vec<bool> = axes.iter().map(|a| pick(a) > 0 && a.max > a.hint).collect();
        while extra > 0 && open.iter().any(|&o| o) {
            let w: Vec<i64> = axes.iter().zip(&open).map(|(a, &o)| if o { pick(a) } else { 0 }).collect();
            let shares = split(extra, &w);
            let mut used = 0;
            for i in 0..axes.len() {
                if shares[i] == 0 {
                    continue;
                }
                let give = shares[i].min(axes[i].max - sizes[i]);
                sizes[i] += give;
                used += give;
                if sizes[i] >= axes[i].max {
                    open[i] = false;
                }
            }
            if used == 0 {
                break;
            }
            extra -= used;
        }
    } else {
        let mut deficit = sum - total;
        loop {
            let w: Vec<i64> = axes.iter().zip(&sizes).map(|(a, &s)| if a.shrink && s > a.min { (s - a.min) as i64 } else { 0 }).collect();
            if deficit == 0 || w.iter().all(|&x| x == 0) {
                break;
            }
            let shares = split(deficit, &w);
            let mut taken = 0;
            for i in 0..axes.len() {
                let t = shares[i].min(sizes[i] - axes[i].min).max(0);
                sizes[i] -= t;
                taken += t;
            }
            if taken == 0 {
                break;
            }
            deficit -= taken;
        }
    }
    sizes
}

/// Есть коэффициенты растяжения: элементы без них получают желаемый
/// размер, остальное место делится по коэффициентам — независимо от
/// желаемых размеров, но в пределах [минимум, максимум] (как в Qt).
/// `None` — места не хватает даже на минимумы (тогда — обычное сжатие).
pub(super) fn distribute_stretch(total: i32, axes: &[Ax]) -> Option<Vec<i32>> {
    let mut sizes: Vec<i32> = axes.iter().map(|a| if a.stretch > 0 { 0 } else { a.hint }).collect();
    let mut rest = total - sizes.iter().sum::<i32>();
    let need: i32 = axes.iter().filter(|a| a.stretch > 0).map(|a| a.min).sum();
    if rest < need {
        return None;
    }
    let mut open: Vec<bool> = axes.iter().map(|a| a.stretch > 0).collect();
    // Повторять, пока кто-то упирается в минимум или максимум.
    loop {
        let w: Vec<i64> = axes.iter().zip(&open).map(|(a, &o)| if o { a.stretch as i64 } else { 0 }).collect();
        if w.iter().all(|&x| x == 0) {
            break;
        }
        let shares = split(rest.max(0), &w);
        let mut clamped = false;
        for i in 0..axes.len() {
            if !open[i] {
                continue;
            }
            let v = shares[i];
            if v < axes[i].min || v > axes[i].max {
                sizes[i] = v.clamp(axes[i].min, axes[i].max);
                rest -= sizes[i];
                open[i] = false;
                clamped = true;
            }
        }
        if !clamped {
            for i in 0..axes.len() {
                if open[i] {
                    sizes[i] = shares[i];
                }
            }
            break;
        }
    }
    Some(sizes)
}

/// Размер и смещение элемента в отведённом месте `avail`.
pub(super) fn fit(a: &Ax, avail: i32, align: Alignment) -> (i32, i32) {
    let size = if align == Alignment::Fill && a.grow > 0 { avail.min(a.max) } else { a.hint.min(avail) };
    let size = size.max(a.min.min(avail)).max(0);
    let off = match align {
        Alignment::Fill | Alignment::Start => 0,
        Alignment::Center => (avail - size).max(0) / 2,
        Alignment::End => (avail - size).max(0),
    };
    (size, off)
}

/// Где ставить промежуток `spacing` (как в Qt: перед каждым видимым
/// не-распоркой, если до него уже был такой же).
pub(super) fn gap_flags(ms: &[Measure]) -> Vec<bool> {
    let mut seen = false;
    ms.iter()
        .map(|m| {
            if m.hidden || m.spacer {
                return false;
            }
            let f = seen;
            seen = true;
            f
        })
        .collect()
}

pub(super) fn gaps(ms: &[Measure], spacing: i32) -> i32 {
    gap_flags(ms).iter().filter(|&&f| f).count() as i32 * spacing
}

/// Элементы друг за другом: размеры складываются.
pub(super) fn sum_axes(it: impl Iterator<Item = Ax>, gaps: i32) -> Ax {
    let mut r = Ax { min: gaps, hint: gaps, max: gaps, grow: 0, shrink: false, stretch: 0 };
    for a in it {
        r.min += a.min;
        r.hint += a.hint;
        r.max = (r.max + a.max).min(MAX_SIZE);
        r.grow = r.grow.max(a.grow);
        r.shrink |= a.shrink;
    }
    r
}

/// Элементы рядом поперёк: берётся наибольший.
pub(super) fn max_axes(it: impl Iterator<Item = Ax>) -> Ax {
    let mut r = Ax::ZERO;
    for a in it {
        r.min = r.min.max(a.min);
        r.hint = r.hint.max(a.hint);
        r.max = r.max.max(a.max);
        r.grow = r.grow.max(a.grow);
        r.shrink |= a.shrink;
    }
    r.max = r.max.max(r.hint);
    r
}
