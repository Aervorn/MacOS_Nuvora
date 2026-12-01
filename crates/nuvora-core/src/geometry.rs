//! Géométrie : points, rectangles, courbes des liens, passage canvas ↔ écran (porté de `Geometry.swift`).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::model::{LinkSide, MAX_ZOOM, MIN_ZOOM};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Point = Point { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Size { width, height }
    }
}

/// Rectangle en coordonnées du canvas. Écrit comme un `CGRect` de Swift : `[[x, y], [largeur, hauteur]]`.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "[[number, number], [number, number]]"))]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Rect { x, y, width, height }
    }

    pub fn origin(&self) -> Point {
        Point::new(self.x, self.y)
    }

    pub fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    pub fn set_origin(&mut self, p: Point) {
        self.x = p.x;
        self.y = p.y;
    }

    pub fn min_x(&self) -> f64 {
        self.x.min(self.x + self.width)
    }
    pub fn min_y(&self) -> f64 {
        self.y.min(self.y + self.height)
    }
    pub fn max_x(&self) -> f64 {
        self.x.max(self.x + self.width)
    }
    pub fn max_y(&self) -> f64 {
        self.y.max(self.y + self.height)
    }
    pub fn mid_x(&self) -> f64 {
        self.x + self.width / 2.0
    }
    pub fn mid_y(&self) -> f64 {
        self.y + self.height / 2.0
    }
    pub fn center(&self) -> Point {
        Point::new(self.mid_x(), self.mid_y())
    }

    /// Comme `CGRect.contains(_: CGPoint)` : bord gauche et haut inclus, bord droit et bas exclus.
    pub fn contains_point(&self, p: Point) -> bool {
        self.width > 0.0
            && self.height > 0.0
            && p.x >= self.min_x()
            && p.x < self.max_x()
            && p.y >= self.min_y()
            && p.y < self.max_y()
    }

    /// Comme `CGRect.contains(_: CGRect)`
    pub fn contains_rect(&self, r: &Rect) -> bool {
        r.min_x() >= self.min_x() && r.max_x() <= self.max_x() && r.min_y() >= self.min_y() && r.max_y() <= self.max_y()
    }

    pub fn union(&self, r: &Rect) -> Rect {
        let min_x = self.min_x().min(r.min_x());
        let min_y = self.min_y().min(r.min_y());
        let max_x = self.max_x().max(r.max_x());
        let max_y = self.max_y().max(r.max_y());
        Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    pub fn offset_by(&self, dx: f64, dy: f64) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.width, self.height)
    }

    pub fn intersects(&self, r: &Rect) -> bool {
        self.min_x() < r.max_x() && r.min_x() < self.max_x() && self.min_y() < r.max_y() && r.min_y() < self.max_y()
    }
}

impl Serialize for Rect {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        [[self.x, self.y], [self.width, self.height]].serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Rect {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [[x, y], [width, height]] = <[[f64; 2]; 2]>::deserialize(deserializer)?;
        Ok(Rect { x, y, width, height })
    }
}

/// Courbe d'un lien entre deux rectangles : une Bézier cubique qui part du côté de la source tourné vers
/// la cible, et arrive sur le côté de la cible tourné vers la source.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ConnectionCurve {
    pub start: Point,
    pub control1: Point,
    pub control2: Point,
    pub end: Point,
}

impl ConnectionCurve {
    pub fn between(a: &Rect, b: &Rect) -> Self {
        Self::between_with(a, b, 30.0)
    }

    /// `between` avec une tension minimale donnée (30 points d'écran en Swift)
    pub fn between_with(a: &Rect, b: &Rect, min_tension: f64) -> Self {
        let dx = b.mid_x() - a.mid_x();
        let dy = b.mid_y() - a.mid_y();
        if dx.abs() >= dy.abs() {
            let right = dx >= 0.0;
            let start = Point::new(if right { a.max_x() } else { a.min_x() }, a.mid_y());
            let end = Point::new(if right { b.min_x() } else { b.max_x() }, b.mid_y());
            let k = ((end.x - start.x).abs() * 0.5).max(min_tension);
            ConnectionCurve {
                start,
                end,
                control1: Point::new(start.x + if right { k } else { -k }, start.y),
                control2: Point::new(end.x + if right { -k } else { k }, end.y),
            }
        } else {
            let down = dy >= 0.0;
            let start = Point::new(a.mid_x(), if down { a.max_y() } else { a.min_y() });
            let end = Point::new(b.mid_x(), if down { b.min_y() } else { b.max_y() });
            let k = ((end.y - start.y).abs() * 0.5).max(min_tension);
            ConnectionCurve {
                start,
                end,
                control1: Point::new(start.x, start.y + if down { k } else { -k }),
                control2: Point::new(end.x, end.y + if down { -k } else { k }),
            }
        }
    }

    /// Courbe d'un lien dont les côtés ont pu être choisis à la main (étape 3c). Un côté absent est celui
    /// que `between` choisirait ; sans aucun côté choisi, c'est exactement `between`. La tension de chaque
    /// bout suit l'écart le long de sa propre direction, comme dans `between`.
    pub fn anchored(a: &Rect, b: &Rect, from_side: Option<LinkSide>, to_side: Option<LinkSide>, min_tension: f64) -> Self {
        if from_side.is_none() && to_side.is_none() {
            return Self::between_with(a, b, min_tension);
        }
        let (auto_from, auto_to) = Self::facing_sides(a, b);
        let (s1, s2) = (from_side.unwrap_or(auto_from), to_side.unwrap_or(auto_to));
        let (start, end) = (anchor_point(a, s1), anchor_point(b, s2));
        let tension = |side: LinkSide| {
            let gap = if side.is_horizontal() { end.x - start.x } else { end.y - start.y };
            (gap.abs() * 0.5).max(min_tension)
        };
        let (k1, k2) = (tension(s1), tension(s2));
        let (n1, n2) = (s1.normal(), s2.normal());
        ConnectionCurve {
            start,
            end,
            control1: Point::new(start.x + n1.0 * k1, start.y + n1.1 * k1),
            control2: Point::new(end.x + n2.0 * k2, end.y + n2.1 * k2),
        }
    }

    /// Côtés qui se font face (ceux que choisit `between`)
    pub fn facing_sides(a: &Rect, b: &Rect) -> (LinkSide, LinkSide) {
        let dx = b.mid_x() - a.mid_x();
        let dy = b.mid_y() - a.mid_y();
        if dx.abs() >= dy.abs() {
            if dx >= 0.0 {
                (LinkSide::Right, LinkSide::Left)
            } else {
                (LinkSide::Left, LinkSide::Right)
            }
        } else if dy >= 0.0 {
            (LinkSide::Bottom, LinkSide::Top)
        } else {
            (LinkSide::Top, LinkSide::Bottom)
        }
    }

    /// Point de la courbe à t (entre 0 et 1)
    pub fn point_at(&self, t: f64) -> Point {
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        Point::new(
            a * self.start.x + b * self.control1.x + c * self.control2.x + d * self.end.x,
            a * self.start.y + b * self.control1.y + c * self.control2.y + d * self.end.y,
        )
    }

    /// Angle (radians) de la courbe en arrivant sur la cible
    pub fn end_angle(&self) -> f64 {
        let from = if self.control2 == self.end { self.start } else { self.control2 };
        Self::angle(from, self.end)
    }

    /// Angle (radians) de la courbe en arrivant sur la source, quand on la parcourt à l'envers
    pub fn start_angle(&self) -> f64 {
        let from = if self.control1 == self.start { self.end } else { self.control1 };
        Self::angle(from, self.start)
    }

    pub fn angle(a: Point, b: Point) -> f64 {
        (b.y - a.y).atan2(b.x - a.x)
    }

    /// Distance approximative d'un point à la courbe (échantillonnage)
    pub fn distance_to(&self, p: Point, samples: usize) -> f64 {
        (0..=samples)
            .map(|i| {
                let q = self.point_at(i as f64 / samples as f64);
                (q.x - p.x).hypot(q.y - p.y)
            })
            .fold(f64::INFINITY, f64::min)
    }
}

/// Conversions entre coordonnées du canvas et de l'écran : écran = canvas × zoom + décalage.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CanvasTransform {
    pub offset: Point,
    pub zoom: f64,
}

impl CanvasTransform {
    pub fn new(offset: Point, zoom: f64) -> Self {
        CanvasTransform { offset, zoom }
    }

    pub fn to_screen(&self, p: Point) -> Point {
        Point::new(p.x * self.zoom + self.offset.x, p.y * self.zoom + self.offset.y)
    }

    pub fn to_world(&self, p: Point) -> Point {
        Point::new((p.x - self.offset.x) / self.zoom, (p.y - self.offset.y) / self.zoom)
    }

    pub fn rect_to_screen(&self, r: &Rect) -> Rect {
        let o = self.to_screen(r.origin());
        Rect::new(o.x, o.y, r.width * self.zoom, r.height * self.zoom)
    }

    pub fn rect_to_world(&self, r: &Rect) -> Rect {
        let o = self.to_world(r.origin());
        Rect::new(o.x, o.y, r.width / self.zoom, r.height / self.zoom)
    }

    /// Zoom autour d'un point de l'écran, qui reste sous le curseur.
    pub fn zoomed(&self, new_zoom: f64, anchor: Point) -> CanvasTransform {
        let z = new_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let ratio = z / self.zoom;
        CanvasTransform::new(
            Point::new(
                anchor.x - (anchor.x - self.offset.x) * ratio,
                anchor.y - (anchor.y - self.offset.y) * ratio,
            ),
            z,
        )
    }

    /// Cadre qui affiche tout le rectangle dans la vue, avec une marge (Swift : marge 60, zoom max 1).
    pub fn fitting(rect: &Rect, size: Size, margin: f64, max_zoom: f64) -> CanvasTransform {
        if !(rect.width > 0.0 && rect.height > 0.0 && size.width > margin * 2.0 && size.height > margin * 2.0) {
            return CanvasTransform::new(Point::ZERO, 1.0);
        }
        let z = ((size.width - margin * 2.0) / rect.width)
            .min((size.height - margin * 2.0) / rect.height)
            .max(MIN_ZOOM)
            .min(max_zoom);
        CanvasTransform::new(
            Point::new(size.width / 2.0 - rect.mid_x() * z, size.height / 2.0 - rect.mid_y() * z),
            z,
        )
    }
}

/// Arrondi au multiple le plus proche (magnétisme de la grille). `rounded()` de Swift = arrondi au plus
/// proche, les demis loin de zéro, comme `f64::round`.
pub fn snapped(value: f64, step: f64) -> f64 {
    if step > 0.0 {
        (value / step).round() * step
    } else {
        value
    }
}

/// Milieu d'un côté d'un rectangle, où un lien s'accroche
pub fn anchor_point(r: &Rect, side: LinkSide) -> Point {
    match side {
        LinkSide::Top => Point::new(r.mid_x(), r.min_y()),
        LinkSide::Right => Point::new(r.max_x(), r.mid_y()),
        LinkSide::Bottom => Point::new(r.mid_x(), r.max_y()),
        LinkSide::Left => Point::new(r.min_x(), r.mid_y()),
    }
}
