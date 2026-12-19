pub(crate) const CARD_WIDTH: f64 = 372.0;
pub(crate) const CARD_HEIGHT: f64 = 108.0;
const SETTINGS_SIDEBAR: f64 = 220.0;
const SETTINGS_TOOLBAR: f64 = 52.0;
const TARGET_INSET: f64 = 10.0;
const CARD_GAP: f64 = 14.0;
const SCREEN_MARGIN: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

impl Rect {
    pub(crate) fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub(crate) fn right(self) -> f64 {
        self.x + self.width
    }

    fn bottom(self) -> f64 {
        self.y + self.height
    }

    fn centre_x(self) -> f64 {
        self.x + self.width / 2.0
    }

    pub(crate) fn contains(self, point: Point) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }

    fn overlap(self, other: Self) -> f64 {
        let width = self.right().min(other.right()) - self.x.max(other.x);
        let height = self.bottom().min(other.bottom()) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    fn inset(self, by: f64) -> Option<Self> {
        let rect = Self::new(
            self.x + by,
            self.y + by,
            self.width - 2.0 * by,
            self.height - 2.0 * by,
        );
        (rect.width > 0.0 && rect.height > 0.0).then_some(rect)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Display {
    pub(crate) frame: Rect,
    pub(crate) visible: Rect,
}

pub(crate) fn display_holding(window: Rect, displays: &[Display]) -> Option<Rect> {
    displays
        .iter()
        .map(|display| (window.overlap(display.frame), display.visible))
        .filter(|(shared, _)| *shared > 0.0)
        .max_by(|(one, _), (other, _)| one.total_cmp(other))
        .map(|(_, visible)| visible)
}

pub(crate) fn target_area(settings: Rect) -> Option<Rect> {
    let content = Rect::new(
        settings.x + SETTINGS_SIDEBAR,
        settings.y + SETTINGS_TOOLBAR,
        settings.width - SETTINGS_SIDEBAR,
        settings.height - SETTINGS_TOOLBAR,
    );
    content
        .inset(TARGET_INSET)
        .or_else(|| settings.inset(TARGET_INSET))
}

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    if high < low {
        low
    } else {
        value.max(low).min(high)
    }
}

pub(crate) fn card_frame(settings: Option<Rect>, screen: Rect) -> Rect {
    let low_x = screen.x + SCREEN_MARGIN;
    let high_x = screen.right() - SCREEN_MARGIN - CARD_WIDTH;
    let Some(window) = settings else {
        return Rect::new(
            clamp(screen.centre_x() - CARD_WIDTH / 2.0, low_x, high_x),
            screen.y + screen.height * 0.62,
            CARD_WIDTH,
            CARD_HEIGHT,
        );
    };
    let anchor = target_area(window).unwrap_or(window);
    let below = window.bottom() + CARD_GAP;
    let y = if below + CARD_HEIGHT <= screen.bottom() - SCREEN_MARGIN {
        below
    } else {
        window.bottom() - CARD_HEIGHT - CARD_GAP
    };
    Rect::new(
        clamp(anchor.centre_x() - CARD_WIDTH / 2.0, low_x, high_x),
        clamp(
            y,
            screen.y + SCREEN_MARGIN,
            screen.bottom() - SCREEN_MARGIN - CARD_HEIGHT,
        ),
        CARD_WIDTH,
        CARD_HEIGHT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0.0,
        y: 25.0,
        width: 1512.0,
        height: 920.0,
    };

    const LEFT: Display = Display {
        frame: Rect {
            x: 0.0,
            y: 0.0,
            width: 1512.0,
            height: 982.0,
        },
        visible: SCREEN,
    };
    const RIGHT: Display = Display {
        frame: Rect {
            x: 1512.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        },
        visible: Rect {
            x: 1512.0,
            y: 25.0,
            width: 1920.0,
            height: 1055.0,
        },
    };

    #[test]
    fn a_window_belongs_to_the_display_holding_most_of_it() {
        let displays = [LEFT, RIGHT];
        let mostly_right = Rect::new(1300.0, 100.0, 715.0, 600.0);
        assert_eq!(
            display_holding(mostly_right, &displays),
            Some(RIGHT.visible)
        );
        let mostly_left = Rect::new(1000.0, 100.0, 715.0, 600.0);
        assert_eq!(display_holding(mostly_left, &displays), Some(LEFT.visible));
        let nowhere = Rect::new(-2000.0, 100.0, 715.0, 600.0);
        assert_eq!(display_holding(nowhere, &displays), None);
    }

    #[test]
    fn the_target_is_the_settings_content_pane() {
        let target = target_area(Rect::new(300.0, 100.0, 715.0, 600.0)).unwrap();
        assert_eq!(target, Rect::new(530.0, 162.0, 475.0, 528.0));
    }

    #[test]
    fn a_window_too_small_for_a_pane_targets_the_whole_window() {
        let target = target_area(Rect::new(0.0, 0.0, 200.0, 300.0)).unwrap();
        assert_eq!(target, Rect::new(10.0, 10.0, 180.0, 280.0));
    }

    #[test]
    fn a_window_too_small_for_any_target_has_none() {
        assert_eq!(target_area(Rect::new(0.0, 0.0, 15.0, 15.0)), None);
    }

    #[test]
    fn the_card_sits_under_settings_centred_on_the_list() {
        let card = card_frame(Some(Rect::new(300.0, 100.0, 715.0, 600.0)), SCREEN);
        assert_eq!(card, Rect::new(581.5, 714.0, CARD_WIDTH, CARD_HEIGHT));
    }

    #[test]
    fn a_settings_window_at_the_screen_bottom_holds_the_card_inside_it() {
        let card = card_frame(Some(Rect::new(300.0, 300.0, 715.0, 640.0)), SCREEN);
        assert_eq!(card.y, 940.0 - CARD_HEIGHT - 14.0);
        assert!(card.y + card.height <= SCREEN.y + SCREEN.height);
    }

    #[test]
    fn the_card_stays_on_screen_beside_a_window_past_the_edge() {
        let card = card_frame(Some(Rect::new(1300.0, 100.0, 715.0, 600.0)), SCREEN);
        assert_eq!(card.x, 1512.0 - 12.0 - CARD_WIDTH);
    }

    #[test]
    fn with_no_settings_window_the_card_is_centred_low_on_the_screen() {
        let card = card_frame(None, SCREEN);
        assert_eq!(card.x, 756.0 - CARD_WIDTH / 2.0);
        assert_eq!(card.y, 25.0 + 920.0 * 0.62);
    }

    #[test]
    fn a_point_on_the_far_edges_is_outside() {
        let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(rect.contains(Point { x: 0.0, y: 0.0 }));
        assert!(!rect.contains(Point { x: 10.0, y: 5.0 }));
        assert!(!rect.contains(Point { x: 5.0, y: 10.0 }));
    }
}
