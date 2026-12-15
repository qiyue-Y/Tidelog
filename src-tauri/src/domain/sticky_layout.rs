pub const CARD_WIDTH: f64 = 320.0;
pub const CARD_HEIGHT: f64 = 400.0;
pub const PAD: f64 = 12.0;
pub const EXPANDED_WIDTH: f64 = CARD_WIDTH + PAD * 2.0;
pub const EXPANDED_HEIGHT: f64 = CARD_HEIGHT + PAD * 2.0;
pub const SIDE_TAB_WIDTH: f64 = 28.0;
pub const SIDE_TAB_HEIGHT: f64 = 96.0;
pub const TOP_TAB_WIDTH: f64 = 96.0;
pub const TOP_TAB_HEIGHT: f64 = 28.0;
pub const DEFAULT_TOP_OFFSET: f64 = 96.0;
pub const DEFAULT_LEFT_OFFSET: f64 = 96.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Right,
    Left,
    Top,
}

impl Edge {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
            Self::Top => "top",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "right" => Some(Self::Right),
            "left" => Some(Self::Left),
            "top" => Some(Self::Top),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub fn clamp_top_offset(work_height: f64, top_offset: f64) -> f64 {
    let min = PAD;
    let max = (work_height - CARD_HEIGHT - PAD).max(min);
    top_offset.clamp(min, max)
}

pub fn clamp_left_offset(work_width: f64, left_offset: f64) -> f64 {
    let max = (work_width - EXPANDED_WIDTH).max(0.0);
    left_offset.clamp(0.0, max)
}

#[allow(clippy::too_many_arguments)]
pub fn expanded_bounds(
    edge: Edge,
    work_left: f64,
    work_top: f64,
    work_right: f64,
    work_height: f64,
    top_offset: f64,
    left_offset: f64,
) -> Bounds {
    match edge {
        Edge::Right => Bounds {
            x: work_right - EXPANDED_WIDTH,
            y: work_top + clamp_top_offset(work_height, top_offset) - PAD,
            width: EXPANDED_WIDTH,
            height: EXPANDED_HEIGHT,
        },
        Edge::Left => Bounds {
            x: work_left,
            y: work_top + clamp_top_offset(work_height, top_offset) - PAD,
            width: EXPANDED_WIDTH,
            height: EXPANDED_HEIGHT,
        },
        Edge::Top => Bounds {
            x: work_left + clamp_left_offset(work_right - work_left, left_offset),
            y: work_top,
            width: EXPANDED_WIDTH,
            height: EXPANDED_HEIGHT,
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub fn collapsed_bounds(
    edge: Edge,
    work_left: f64,
    work_top: f64,
    work_right: f64,
    work_height: f64,
    top_offset: f64,
    left_offset: f64,
) -> Bounds {
    match edge {
        Edge::Right => Bounds {
            x: work_right - (SIDE_TAB_WIDTH + PAD),
            y: work_top + clamp_top_offset(work_height, top_offset) - PAD,
            width: SIDE_TAB_WIDTH + PAD,
            height: SIDE_TAB_HEIGHT + PAD * 2.0,
        },
        Edge::Left => Bounds {
            x: work_left,
            y: work_top + clamp_top_offset(work_height, top_offset) - PAD,
            width: SIDE_TAB_WIDTH + PAD,
            height: SIDE_TAB_HEIGHT + PAD * 2.0,
        },
        Edge::Top => Bounds {
            x: work_left
                + clamp_left_offset(work_right - work_left, left_offset)
                + (EXPANDED_WIDTH - TOP_TAB_WIDTH) / 2.0,
            y: work_top,
            width: TOP_TAB_WIDTH,
            height: TOP_TAB_HEIGHT + PAD,
        },
    }
}

pub fn nearest_edge(
    rect_left: f64,
    rect_top: f64,
    rect_width: f64,
    work_left: f64,
    work_top: f64,
    work_right: f64,
) -> (Edge, f64) {
    let right_gap = work_right - (rect_left + rect_width);
    let left_gap = rect_left - work_left;
    let top_gap = rect_top - work_top;

    if right_gap <= left_gap && right_gap <= top_gap {
        (Edge::Right, right_gap)
    } else if left_gap <= top_gap {
        (Edge::Left, left_gap)
    } else {
        (Edge::Top, top_gap)
    }
}

pub fn top_offset_from_window_y(work_top: f64, work_height: f64, outer_y: f64) -> f64 {
    clamp_top_offset(work_height, outer_y + PAD - work_top)
}

pub fn left_offset_from_window_x(work_left: f64, work_width: f64, outer_x: f64) -> f64 {
    clamp_left_offset(work_width, outer_x - work_left)
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_TOP_OFFSET, Edge, clamp_left_offset, clamp_top_offset, collapsed_bounds,
        expanded_bounds, left_offset_from_window_x, nearest_edge, top_offset_from_window_y,
    };

    #[test]
    fn edge_parsing_round_trips() {
        for edge in [Edge::Right, Edge::Left, Edge::Top] {
            assert_eq!(Edge::from_str(edge.as_str()), Some(edge));
        }
        assert_eq!(Edge::from_str("bottom"), None);
    }

    #[test]
    fn default_top_is_kept_on_normal_screen() {
        assert_eq!(clamp_top_offset(1080.0, DEFAULT_TOP_OFFSET), 96.0);
    }

    #[test]
    fn top_offset_is_clamped_to_expanded_card() {
        assert_eq!(clamp_top_offset(1080.0, -50.0), 12.0);
        assert_eq!(clamp_top_offset(1080.0, 5000.0), 668.0);
    }

    #[test]
    fn left_offset_is_clamped_to_work_area() {
        assert_eq!(clamp_left_offset(1920.0, -50.0), 0.0);
        assert_eq!(clamp_left_offset(1920.0, 5000.0), 1576.0);
        assert_eq!(clamp_left_offset(300.0, 50.0), 0.0);
    }

    #[test]
    fn expanded_bounds_follow_each_edge() {
        let right = expanded_bounds(Edge::Right, 0.0, 0.0, 1920.0, 1080.0, 96.0, 96.0);
        assert_eq!((right.x, right.y), (1576.0, 84.0));
        assert_eq!((right.width, right.height), (344.0, 424.0));

        let left = expanded_bounds(Edge::Left, 0.0, 0.0, 1920.0, 1080.0, 96.0, 96.0);
        assert_eq!((left.x, left.y), (0.0, 84.0));

        let top = expanded_bounds(Edge::Top, 0.0, 0.0, 1920.0, 1080.0, 96.0, 96.0);
        assert_eq!((top.x, top.y), (96.0, 0.0));
    }

    #[test]
    fn collapsed_bounds_follow_each_edge() {
        let right = collapsed_bounds(Edge::Right, 0.0, 0.0, 1920.0, 1080.0, 96.0, 96.0);
        assert_eq!((right.x, right.y), (1880.0, 84.0));
        assert_eq!((right.width, right.height), (40.0, 120.0));

        let left = collapsed_bounds(Edge::Left, 0.0, 0.0, 1920.0, 1080.0, 96.0, 96.0);
        assert_eq!((left.x, left.y), (0.0, 84.0));

        let top = collapsed_bounds(Edge::Top, 0.0, 0.0, 1920.0, 1080.0, 96.0, 96.0);
        assert_eq!((top.x, top.y), (220.0, 0.0));
        assert_eq!((top.width, top.height), (96.0, 40.0));
    }

    #[test]
    fn nearest_edge_ignores_bottom_and_prefers_right_on_tie() {
        assert_eq!(
            nearest_edge(0.0, 0.0, 344.0, 0.0, 0.0, 1920.0).0,
            Edge::Left
        );
        assert_eq!(
            nearest_edge(0.0, 0.0, 344.0, 0.0, 0.0, 344.0).0,
            Edge::Right
        );
        assert_eq!(
            nearest_edge(1576.0, 0.0, 344.0, 0.0, 0.0, 1920.0).0,
            Edge::Right
        );
        assert_eq!(
            nearest_edge(0.0, 300.0, 344.0, 0.0, 0.0, 1920.0).0,
            Edge::Left
        );
        assert_eq!(
            nearest_edge(800.0, 0.0, 344.0, 0.0, 0.0, 1920.0).0,
            Edge::Top
        );
        let (edge, gap) = nearest_edge(800.0, 620.0, 344.0, 0.0, 0.0, 1920.0);
        assert_eq!(edge, Edge::Top);
        assert_eq!(gap, 620.0);
    }

    #[test]
    fn offsets_convert_back_from_window_origin() {
        assert_eq!(top_offset_from_window_y(0.0, 1080.0, 84.0), 96.0);
        assert_eq!(top_offset_from_window_y(100.0, 1080.0, 1000.0), 668.0);
        assert_eq!(left_offset_from_window_x(0.0, 1920.0, 96.0), 96.0);
        assert_eq!(left_offset_from_window_x(0.0, 1920.0, 5000.0), 1576.0);
    }
}
