// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Segmented switcher: a short row of choices joined into one control, where exactly one is on, each with an optional icon and count.
//!
//! It is the tab bar's segmented variant: the chosen segment's raised pill
//! slides between segments when one is clicked, and jumps at once when the
//! keyboard moves it. Arrow keys, Home and End pick the next segment that is
//! on, wrapping at the ends; the row is one tab stop. Segments can carry a
//! count, such as how many invoices are unpaid, and can be turned off one at
//! a time. With `fill` the segments share the full width equally.
//!
//! Besides the joined track it comes as separate outlined pills and as an
//! underlined row, and Up and Down move like Left and Right.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable, Size, StyledExt as _, h_flex,
    tab::{Tab, TabBar, TabVariant},
};
use isonomic_ui::{
    App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke,
    MouseButton, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

/// One choice.
#[derive(Clone)]
pub struct Segment {
    label: SharedString,
    icon: Option<IconName>,
    count: Option<usize>,
    badge: Option<SharedString>,
    disabled: bool,
}

impl Segment {
    /// Create a choice with a label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            count: None,
            badge: None,
            disabled: false,
        }
    }

    /// Show a short note after the label, such as "Save 20%".
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Lead with an icon.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Show a count after the label.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// Turn this choice off.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What a screen reader hears for a segment, such as "Unpaid, 12".
pub fn segment_label(label: &str, count: Option<usize>) -> String {
    match count {
        Some(count) => format!("{label}, {count}"),
        None => label.to_string(),
    }
}

/// Compact counts for a narrow segment: 1,200 shows as "1.2k".
pub fn short_count(count: usize) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=9_999 => format!("{:.1}k", count as f32 / 1000.0).replace(".0k", "k"),
        10_000..=999_999 => format!("{}k", count / 1000),
        _ => format!("{}m", count / 1_000_000),
    }
}

/// The segment an arrow, Home or End key moves to from `selected`, skipping
/// segments that are off and wrapping at the ends.
pub fn step_segment(selected: usize, enabled: &[bool], key: &str) -> Option<usize> {
    let count = enabled.len();
    if count == 0 || !enabled.iter().any(|e| *e) {
        return None;
    }
    let first = enabled.iter().position(|e| *e)?;
    let last = enabled.iter().rposition(|e| *e)?;
    let walk = |forward: bool| {
        let mut ix = selected.min(count - 1);
        for _ in 0..count {
            ix = if forward {
                (ix + 1) % count
            } else {
                (ix + count - 1) % count
            };
            if enabled[ix] {
                return Some(ix);
            }
        }
        None
    };
    match key {
        "right" | "down" => walk(true),
        "left" | "up" => walk(false),
        "home" => Some(first),
        "end" => Some(last),
        _ => None,
    }
}

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// How the choices are drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// Joined in one track with a raised pill on the chosen one.
    Track,
    /// An inset track without gaps between targets.
    Tray,
    /// An inset track with gaps between targets.
    SpacedTray,
    /// Separate outlined pills.
    Pills,
    /// A plain row with a line under the chosen one.
    Underline,
}

impl Look {
    fn variant(self) -> TabVariant {
        match self {
            Look::Track | Look::Tray | Look::SpacedTray => TabVariant::Segmented,
            Look::Pills => TabVariant::Outline,
            Look::Underline => TabVariant::Underline,
        }
    }
}

/// A row of joined choices.
#[derive(IntoElement)]
pub struct SegmentedSwitcher {
    id: ElementId,
    style: StyleRefinement,
    segments: Vec<Segment>,
    selected: usize,
    fill: bool,
    select_on_press: bool,
    look: Look,
    size: Size,
    label: SharedString,
    on_select: Option<SelectHandler>,
}

impl SegmentedSwitcher {
    /// Create a switcher with `selected` on.
    pub fn new(id: impl Into<ElementId>, segments: Vec<Segment>, selected: usize) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            segments,
            selected,
            fill: false,
            select_on_press: false,
            look: Look::Track,
            size: Size::default(),
            label: "Choices".into(),
            on_select: None,
        }
    }

    /// Share the full width equally.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Select on primary mouse down. Releasing outside the target will
    /// not cancel the selection. Keyboard and touch activation stay unchanged.
    pub fn select_on_press(mut self) -> Self {
        self.select_on_press = true;
        self
    }

    /// Join the targets in an inset tray. A small tray is 30 px high and
    /// a medium one 36 px. Other sizes use the standard track.
    pub fn tray(mut self) -> Self {
        self.look = Look::Tray;
        self
    }

    /// Space medium targets 2 px apart in a 32 px tray. Other sizes use
    /// the standard track.
    pub fn spaced_tray(mut self) -> Self {
        self.look = Look::SpacedTray;
        self
    }

    /// Draw the choices as separate outlined pills.
    pub fn pills(mut self) -> Self {
        self.look = Look::Pills;
        self
    }

    /// Draw the choices as a plain row with a line under the chosen one.
    pub fn underline(mut self) -> Self {
        self.look = Look::Underline;
        self
    }

    /// Name the group for screen readers.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Run with the index picked.
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Sizable for SegmentedSwitcher {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for SegmentedSwitcher {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SegmentedSwitcher {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let selected = self.selected;
        let small = matches!(self.size, Size::XSmall | Size::Small);
        let on_chip = cx.theme().muted;
        let off_chip = cx.theme().popover.opacity(0.6);
        let badge_fill = cx.theme().secondary;
        let badge_ink = cx.theme().foreground;
        let fill = self.fill;
        let look = self.look;
        let tray = look == Look::Tray && matches!(self.size, Size::Small | Size::Medium);
        // Keep the held label legible against the inset track and distinct
        // from the selected segment's 80% hover ink.
        let held_opacity = if look == Look::SpacedTray && self.size == Size::Medium {
            0.7
        } else {
            0.6
        };
        let icon_size = match (tray, self.size) {
            (true, Size::Small) => Size::Size(px(14.)),
            (true, Size::Medium) => Size::Size(px(15.)),
            _ if small => Size::XSmall,
            _ => Size::Small,
        };
        let count_side = if small { px(16.) } else { px(18.) };

        let select_on_press = self.select_on_press;
        let on_select = self.on_select.clone();
        let tabs = self.segments.into_iter().enumerate().map(|(ix, segment)| {
            let on = ix == selected;
            let live = on && !segment.disabled;
            let disabled = segment.disabled;
            Tab::new()
                .aria_label(segment_label(&segment.label, segment.count))
                .disabled(segment.disabled)
                .when(select_on_press && !disabled, |tab| {
                    let down = on_select.clone();
                    let activate = on_select.clone();
                    // Capture on the whole target before its focus handler
                    // finishes the bubble phase. The tab still owns focus.
                    tab.capture_any_mouse_down(move |event, window, cx| {
                        if !on
                            && event.button == MouseButton::Left
                            && !window.default_prevented()
                            && let Some(pick) = &down
                        {
                            pick(ix, window, cx);
                        }
                    })
                    .on_click(move |event, window, cx| {
                        if !on
                            && !matches!(event, ClickEvent::Mouse(_))
                            && let Some(pick) = &activate
                        {
                            pick(ix, window, cx);
                        }
                    })
                })
                .when(fill, |tab| tab.flex_1())
                .child(
                    h_flex()
                        .id(("segment", ix))
                        .gap(if small && !tray { px(4.) } else { px(6.) })
                        .when_some(segment.icon, |this, icon| {
                            this.child(Icon::new(icon).with_size(icon_size))
                        })
                        .child(segment.label.clone())
                        .when_some(segment.count, |this, count| {
                            this.child(
                                div()
                                    .map(|this| {
                                        if tray {
                                            this.flex_none()
                                                .h(count_side)
                                                .px(if small { px(4.) } else { px(5.) })
                                                .min_w(count_side)
                                                .rounded(corner::full(cx))
                                        } else {
                                            this.px_1().min_w(px(18.)).rounded(corner::sm(cx))
                                        }
                                    })
                                    .bg(if on { on_chip } else { off_chip })
                                    .text_badge()
                                    .when(tray, |this| this.line_height(count_side))
                                    .text_center()
                                    .child(short_count(count)),
                            )
                        })
                        .when_some(segment.badge, |this, badge| {
                            this.child(
                                div()
                                    .px_1p5()
                                    .rounded(corner::sm(cx))
                                    .bg(badge_fill)
                                    .text_color(badge_ink)
                                    .text_badge()
                                    .child(badge),
                            )
                        })
                        // The chosen segment answers the pointer too: its label
                        // dims a little while hovered. Any segment that is on
                        // dims more while held, so a press reads apart from a
                        // hover.
                        .when(live, |this| this.hover(|style| style.opacity(0.8)))
                        // The others keep the tab's own hover fill. An empty
                        // hover still gives the label a hit area, without
                        // which the press look below never shows.
                        .when(!on && !disabled, |this| this.hover(|style| style))
                        .when(!disabled, |this| {
                            this.active(move |style| style.opacity(held_opacity))
                        }),
                )
        });

        let pick = self.on_select.clone();
        let bar = TabBar::new(self.id.clone())
            .with_variant(look.variant())
            .when(tray, |bar| bar.switcher_tray())
            .when(look == Look::SpacedTray, |bar| bar.spaced_switcher_tray())
            // Let the tab bar's scroll viewport shrink below the labels' width.
            .min_w_0()
            .max_w_full()
            // Pills mark the chosen one with a gray fill, not a dark ring.
            .when(matches!(look, Look::Pills), |bar| bar.outline_filled())
            .activate_on_focus(true)
            .with_size(self.size)
            .selected_index(selected)
            .when(fill, |bar| bar.w_full())
            .when(!select_on_press, |bar| {
                bar.on_click(move |ix, window, cx| {
                    if *ix != selected {
                        if let Some(pick) = &pick {
                            pick(*ix, window, cx);
                        }
                    }
                })
            })
            .children(tabs);

        div()
            .id(ElementId::NamedChild(
                self.id.clone().into(),
                "group".into(),
            ))
            .flex()
            .min_w_0()
            .max_w_full()
            .when(fill, |this| this.w_full())
            .role(Role::Group)
            .aria_label(self.label.clone())
            // Up and Down move like Left and Right: the row hands them on as
            // the arrow its tabs already rove with.
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let forward = match event.keystroke.key.as_str() {
                    "down" => true,
                    "up" => false,
                    _ => return,
                };
                let rtl = isonomic_ui::base::LayoutDirection::global(cx).is_rtl();
                let key = if forward != rtl { "right" } else { "left" };
                cx.stop_propagation();
                window.defer(cx, move |window, cx| {
                    if let Ok(keystroke) = Keystroke::parse(key) {
                        window.dispatch_keystroke(keystroke, cx);
                    }
                });
            })
            .child(bar)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn pills_shrink_to_the_row_but_keep_their_natural_width(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{Context, Pixels, Render};
        use std::cell::Cell;

        struct Row {
            width: Pixels,
            measured: Rc<Cell<Pixels>>,
        }

        impl Render for Row {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let measured = self.measured.clone();
                h_flex()
                    .w(self.width)
                    .on_children_prepainted(move |bounds, _, _| {
                        measured.set(bounds[0].size.width);
                    })
                    .child(
                        SegmentedSwitcher::new(
                            "dashboard",
                            vec![
                                Segment::new("Overview"),
                                Segment::new("Analytics"),
                                Segment::new("Reports"),
                                Segment::new("Notifications").count(3),
                            ],
                            1,
                        )
                        .pills(),
                    )
                    .child(div().w(px(40.)).flex_none())
            }
        }

        cx.update(isonomic_ui::init);
        let measured = Rc::new(Cell::new(px(0.)));
        let (row, cx) = cx.add_window_view(|_, _| Row {
            width: px(960.),
            measured: measured.clone(),
        });
        let mut measure = |width| {
            measured.set(px(0.));
            row.update(cx, |row, cx| {
                row.width = px(width);
                cx.notify();
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            measured.get()
        };
        let wide = measure(960.);
        assert!(wide > px(200.) && wide < px(920.));
        assert_eq!(measure(240.), px(200.));
        assert_eq!(measure(960.), wide);
    }

    #[isonomic_ui::test]
    fn mouse_down_is_opt_in_and_never_activates_twice(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{
            Context, Modifiers, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };
        use std::cell::RefCell;

        struct Row {
            early: bool,
            picks: Rc<RefCell<Vec<usize>>>,
        }
        impl Render for Row {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let picks = self.picks.clone();
                SegmentedSwitcher::new(
                    "timing",
                    vec![
                        Segment::new("A"),
                        Segment::new("B"),
                        Segment::new("C").disabled(true),
                    ],
                    0,
                )
                .when(self.early, |s| s.select_on_press())
                .on_select(move |ix, _, _| picks.borrow_mut().push(ix))
            }
        }

        cx.update(isonomic_ui::init);
        let picks = Rc::new(RefCell::new(Vec::new()));
        let (row, cx) = cx.add_window_view(|_, _| Row {
            early: false,
            picks: picks.clone(),
        });
        for early in [false, true] {
            row.update(cx, |r, cx| {
                r.early = early;
                cx.notify();
            });
            let targets = cx.update(|window, cx| {
                window.render_frame(cx);
                window.find_all_by_role(Role::Tab)
            });
            assert_eq!(targets.len(), 3);
            for ix in [0, 2, 1] {
                let point = targets[ix].bounds().center();
                cx.simulate_mouse_down(point, MouseButton::Left, Modifiers::default());
                assert_eq!(picks.borrow().len(), usize::from(early && ix == 1));
                cx.simulate_mouse_up(point, MouseButton::Left, Modifiers::default());
                assert_eq!(*picks.borrow(), if ix == 1 { vec![1] } else { vec![] });
                picks.borrow_mut().clear();
            }
            // Pointer timing must not change keyboard activation on release.
            cx.simulate_keystrokes("enter");
            assert!(picks.borrow().is_empty());
            cx.simulate_event(isonomic_ui::KeyUpEvent {
                keystroke: Keystroke::parse("enter").unwrap(),
            });
            assert_eq!(*picks.borrow(), vec![1]);
            picks.borrow_mut().clear();
        }
    }

    #[test]
    fn counts_shorten_and_read_aloud() {
        assert_eq!(segment_label("Unpaid", Some(12)), "Unpaid, 12");
        assert_eq!(segment_label("All", None), "All");
        assert_eq!(short_count(999), "999");
        assert_eq!(short_count(1000), "1k");
        assert_eq!(short_count(1250), "1.2k");
        assert_eq!(short_count(48_200), "48k");
        assert_eq!(short_count(3_400_000), "3m");
        assert_eq!(
            step_segment(0, &[true, true, false, true], "right"),
            Some(1)
        );
        assert_eq!(
            step_segment(1, &[true, true, false, true], "right"),
            Some(3)
        );
        assert_eq!(
            step_segment(3, &[true, true, false, true], "right"),
            Some(0)
        );
        assert_eq!(step_segment(0, &[true, true, false, true], "left"), Some(3));
        assert_eq!(
            step_segment(2, &[false, true, true, false], "home"),
            Some(1)
        );
        assert_eq!(step_segment(0, &[true, true], "end"), Some(1));
        assert_eq!(step_segment(0, &[false, false], "right"), None);
        let segment = Segment::new("Draft")
            .icon(IconName::File)
            .count(2)
            .disabled(true);
        assert!(segment.disabled && segment.count == Some(2));
    }
}
