use egui::{Color32, Modifiers, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

/// Tactical annotation colors aligned with Lichess `chessground` and Lishogi `shogiground`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnnotationBrush {
    Green,
    Red,
    Blue,
    Amber,
}

impl AnnotationBrush {
    /// Maps keyboard modifiers matching Chessground/Shogiground:
    /// - None => Green
    /// - Shift / Ctrl / Cmd => Red
    /// - Alt => Blue
    /// - (Shift / Ctrl / Cmd) + Alt => Amber
    pub fn from_modifiers(mods: Modifiers) -> Self {
        let mod_a = mods.shift || mods.ctrl || mods.command;
        let mod_b = mods.alt;
        match (mod_a, mod_b) {
            (false, false) => Self::Green,
            (true, false) => Self::Red,
            (false, true) => Self::Blue,
            (true, true) => Self::Amber,
        }
    }

    pub fn base_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Green => (24, 142, 40),
            Self::Red => (196, 38, 38),
            Self::Blue => (24, 96, 208),
            Self::Amber => (230, 143, 0),
        }
    }

    pub fn stroke_color(self, is_current: bool, pending_erase: bool) -> Color32 {
        let (r, g, b) = self.base_rgb();
        let a = if pending_erase {
            110
        } else if is_current {
            188
        } else {
            220
        };
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    pub fn square_fill_color(self, is_current: bool, pending_erase: bool) -> Color32 {
        let (r, g, b) = self.base_rgb();
        let a = if pending_erase {
            28
        } else if is_current {
            44
        } else {
            56
        };
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }
}

/// A right-click marked square (or Komadai slot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkedSquare<K> {
    pub key: K,
    pub brush: AnnotationBrush,
}

/// A right-drag arrow between two anchors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnnotationArrow<K> {
    pub from: K,
    pub to: K,
    pub brush: AnnotationBrush,
}

/// Per-board collection of user-drawn marks, arrows, and the currently inspected piece anchor.
#[derive(Debug, Clone)]
pub struct BoardAnnotations<K: Copy + Eq> {
    pub squares: Vec<MarkedSquare<K>>,
    pub arrows: Vec<AnnotationArrow<K>>,
    pub inspected: Option<K>,
}

impl<K: Copy + Eq> Default for BoardAnnotations<K> {
    fn default() -> Self {
        Self {
            squares: Vec::new(),
            arrows: Vec::new(),
            inspected: None,
        }
    }
}

impl<K: Copy + Eq> BoardAnnotations<K> {
    pub fn is_empty(&self) -> bool {
        self.squares.is_empty() && self.arrows.is_empty() && self.inspected.is_none()
    }

    pub fn has_drawings(&self) -> bool {
        !self.squares.is_empty() || !self.arrows.is_empty()
    }

    pub fn clear(&mut self) {
        self.squares.clear();
        self.arrows.clear();
        self.inspected = None;
    }

    pub fn clear_drawings(&mut self) {
        self.squares.clear();
        self.arrows.clear();
    }

    /// Toggles a square mark. Returns `true` if a mark is now active on `key`.
    pub fn toggle_square(&mut self, key: K, brush: AnnotationBrush) -> bool {
        if let Some(idx) = self.squares.iter().position(|m| m.key == key) {
            let prev = self.squares.remove(idx);
            if prev.brush == brush {
                return false;
            }
        }
        self.squares.push(MarkedSquare { key, brush });
        true
    }

    /// Toggles an arrow between `from` and `to`. Replaces color if endpoints match with a new brush.
    pub fn toggle_arrow(&mut self, from: K, to: K, brush: AnnotationBrush) {
        if from == to {
            return;
        }
        if let Some(idx) = self
            .arrows
            .iter()
            .position(|a| a.from == from && a.to == to)
        {
            let prev = self.arrows.remove(idx);
            if prev.brush == brush {
                return;
            }
        }
        self.arrows.push(AnnotationArrow { from, to, brush });
    }

    pub fn is_pending_erase(&self, from: K, to: K, brush: AnnotationBrush) -> bool {
        if from == to {
            self.squares
                .iter()
                .any(|m| m.key == from && m.brush == brush)
        } else {
            self.arrows
                .iter()
                .any(|a| a.from == from && a.to == to && a.brush == brush)
        }
    }

    pub fn arrow_dest_count(&self, dest: K, preview: Option<(K, K)>) -> usize {
        let mut count = self.arrows.iter().filter(|a| a.to == dest).count();
        if let Some((p_from, p_to)) = preview {
            if p_from != p_to
                && p_to == dest
                && !self.arrows.iter().any(|a| a.from == p_from && a.to == p_to)
            {
                count += 1;
            }
        }
        count
    }
}

/// Visual style for possible-move / drop indicators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveHintStyle {
    LegalOwn,
    Premove,
    InspectedOwn,
    InspectedOpponent,
}

/// Subtle fill drawn beneath pieces on marked squares.
pub fn paint_square_mark_fill(
    painter: &Painter,
    rect: Rect,
    brush: AnnotationBrush,
    is_current: bool,
    pending_erase: bool,
) {
    painter.rect_filled(
        rect,
        0.0,
        brush.square_fill_color(is_current, pending_erase),
    );
}

/// Crisp Chessground-style outer ring drawn above pieces on marked squares/slots.
pub fn paint_square_mark_ring(
    painter: &Painter,
    rect: Rect,
    brush: AnnotationBrush,
    is_current: bool,
    pending_erase: bool,
) {
    let cell = rect.width().min(rect.height());
    let stroke_w = (cell * if is_current { 0.052 } else { 0.066 }).clamp(2.2, 5.5);
    let radius = (cell * 0.48 - stroke_w * 0.5).max(4.0);
    painter.circle_stroke(
        rect.center(),
        radius,
        Stroke::new(stroke_w, brush.stroke_color(is_current, pending_erase)),
    );
}

/// Crisp arrow drawn as a disjoint convex shaft quad + convex head triangle (no alpha seam).
#[allow(clippy::too_many_arguments)]
pub fn paint_annotation_arrow(
    painter: &Painter,
    from: Pos2,
    to: Pos2,
    cell_px: f32,
    brush: AnnotationBrush,
    is_current: bool,
    pending_erase: bool,
    shorten: bool,
) {
    let delta = to - from;
    let dist = delta.length();
    if dist < 4.0 {
        return;
    }
    let dir = delta / dist;
    let perp = Vec2::new(-dir.y, dir.x);
    let tip_margin = cell_px * if shorten && !is_current { 0.28 } else { 0.12 };
    let tail_margin = cell_px * 0.10;
    let start = from + dir * tail_margin.min(dist * 0.25);
    let tip = to - dir * tip_margin.min(dist * 0.35);
    let eff_len = (tip - start).length();
    if eff_len < 3.0 {
        return;
    }

    let shaft_w = (cell_px * if is_current { 0.132 } else { 0.156 }).clamp(4.0, 14.0);
    let shaft_half = shaft_w * 0.5;
    let head_len = (cell_px * 0.40).min(eff_len * 0.62);
    let head_half = shaft_half * 2.35;
    let neck = tip - dir * head_len;
    let col = brush.stroke_color(is_current, pending_erase);

    let shaft = vec![
        start - perp * shaft_half,
        neck - perp * shaft_half,
        neck + perp * shaft_half,
        start + perp * shaft_half,
    ];
    let head = vec![neck - perp * head_half, tip, neck + perp * head_half];
    painter.add(egui::Shape::convex_polygon(shaft, col, Stroke::NONE));
    painter.add(egui::Shape::convex_polygon(head, col, Stroke::NONE));
}

/// Paints a move/drop target hint with role-appropriate color coding.
pub fn paint_move_hint(
    painter: &Painter,
    rect: Rect,
    is_capture: bool,
    hovered: bool,
    style: MoveHintStyle,
) {
    let cell = rect.width().min(rect.height());
    let (col, hover_fill) = match style {
        MoveHintStyle::LegalOwn => (
            Color32::from_rgba_unmultiplied(20, 92, 34, 150),
            Some(Color32::from_rgba_unmultiplied(20, 92, 34, 78)),
        ),
        MoveHintStyle::Premove => (
            Color32::from_rgba_unmultiplied(28, 92, 204, 158),
            Some(Color32::from_rgba_unmultiplied(28, 92, 204, 78)),
        ),
        MoveHintStyle::InspectedOwn => (Color32::from_rgba_unmultiplied(32, 145, 72, 155), None),
        MoveHintStyle::InspectedOpponent => {
            (Color32::from_rgba_unmultiplied(212, 64, 36, 162), None)
        }
    };

    if hovered {
        if let Some(fill) = hover_fill {
            painter.rect_filled(rect, 0.0, fill);
            return;
        }
    }
    if is_capture {
        painter.rect_stroke(
            rect.shrink(cell * 0.055),
            cell * 0.42,
            Stroke::new((cell * 0.085).clamp(2.6, 6.5), col),
            StrokeKind::Inside,
        );
    } else {
        painter.circle_filled(rect.center(), cell * 0.145, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brush_modifiers_match_chessground_and_shogiground() {
        assert_eq!(
            AnnotationBrush::from_modifiers(Modifiers::NONE),
            AnnotationBrush::Green
        );
        assert_eq!(
            AnnotationBrush::from_modifiers(Modifiers::SHIFT),
            AnnotationBrush::Red
        );
        assert_eq!(
            AnnotationBrush::from_modifiers(Modifiers::CTRL),
            AnnotationBrush::Red
        );
        assert_eq!(
            AnnotationBrush::from_modifiers(Modifiers::ALT),
            AnnotationBrush::Blue
        );
        assert_eq!(
            AnnotationBrush::from_modifiers(Modifiers::SHIFT | Modifiers::ALT),
            AnnotationBrush::Amber
        );
        assert_eq!(
            AnnotationBrush::from_modifiers(Modifiers::CTRL | Modifiers::ALT),
            AnnotationBrush::Amber
        );
    }

    #[test]
    fn toggle_squares_and_arrows_cycles_cleanly() {
        let mut ann: BoardAnnotations<(u8, u8)> = BoardAnnotations::default();
        assert!(ann.is_empty());

        // Turn on green, recolor to red, then turn off with red
        assert!(ann.toggle_square((4, 4), AnnotationBrush::Green));
        assert_eq!(ann.squares.len(), 1);
        assert_eq!(ann.squares[0].brush, AnnotationBrush::Green);

        assert!(ann.toggle_square((4, 4), AnnotationBrush::Red));
        assert_eq!(ann.squares.len(), 1);
        assert_eq!(ann.squares[0].brush, AnnotationBrush::Red);
        assert!(ann.is_pending_erase((4, 4), (4, 4), AnnotationBrush::Red));
        assert!(!ann.is_pending_erase((4, 4), (4, 4), AnnotationBrush::Green));

        assert!(!ann.toggle_square((4, 4), AnnotationBrush::Red));
        assert!(ann.squares.is_empty());

        // Arrow toggle + multi-arrow destination count
        ann.toggle_arrow((6, 4), (5, 6), AnnotationBrush::Red);
        assert_eq!(ann.arrow_dest_count((5, 6), None), 1);
        assert_eq!(ann.arrow_dest_count((5, 6), Some(((2, 3), (5, 6)))), 2);
        ann.toggle_arrow((6, 4), (5, 6), AnnotationBrush::Amber);
        assert_eq!(ann.arrows.len(), 1);
        assert_eq!(ann.arrows[0].brush, AnnotationBrush::Amber);
        ann.toggle_arrow((6, 4), (5, 6), AnnotationBrush::Amber);
        assert!(ann.arrows.is_empty());
    }
}
