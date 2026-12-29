// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, collections::HashSet, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    div, percentage, prelude::FluentBuilder as _, px,
};

use crate::{ActiveTheme as _, Icon, IconName, Sizable, Size, StyledExt as _, h_flex};
use isonomic_ui_base::LogicalStyledExt as _;
use isonomic_ui_base::{
    Accordion as BaseAccordion, AccordionHeader as BaseAccordionHeader,
    AccordionItem as BaseAccordionItem, AccordionPanel as BaseAccordionPanel, AccordionTrigger,
    MotionReveal, spring,
};

/// Accordion element.
#[derive(IntoElement)]
pub struct Accordion {
    id: ElementId,
    style: StyleRefinement,
    multiple: bool,
    size: Size,
    bordered: bool,
    disabled: bool,
    collapsible: bool,
    children: Vec<AccordionItem>,
    on_toggle_click: Option<Rc<dyn Fn(&[usize], &mut Window, &mut App)>>,
}

impl Accordion {
    /// Create a new Accordion with the given ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            multiple: false,
            size: Size::default(),
            bordered: true,
            children: Vec::new(),
            disabled: false,
            collapsible: true,
            on_toggle_click: None,
        }
    }

    /// Set whether the open item of a one-at-a-time accordion can be closed
    /// again, leaving every item shut, default: true. With `false` one item
    /// always stays open: pressing it does nothing, opening another swaps.
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Set whether multiple accordion items can be opened simultaneously, default: false
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Set whether the accordion items have borders, default: true
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Set whether the accordion is disabled, default: false
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Adds an AccordionItem to the Accordion.
    pub fn item<F>(mut self, child: F) -> Self
    where
        F: FnOnce(AccordionItem) -> AccordionItem,
    {
        let item = child(AccordionItem::new());
        self.children.push(item);
        self
    }

    /// Sets the on_toggle_click callback for the AccordionGroup.
    ///
    /// The first argument `Vec<usize>` is the indices of the open accordions.
    pub fn on_toggle_click(
        mut self,
        on_toggle_click: impl Fn(&[usize], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_click = Some(Rc::new(on_toggle_click));
        self
    }
}

impl Sizable for Accordion {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Accordion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Accordion {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open_indices = Rc::new(RefCell::new(HashSet::new()));
        let multiple = self.multiple;
        let collapsible = self.collapsible;
        let last_ix = self.children.len().saturating_sub(1);
        // The group reports its open items from each trigger, not from a
        // click on the group, so the group itself is not something to press.
        let on_toggle = self.on_toggle_click.filter(|_| !self.disabled);

        BaseAccordion::new(self.id)
            .v_flex()
            .size_full()
            // The bordered accordion is a single rounded card, the items are
            // joined by their separators.
            .when(self.bordered, |this| {
                this.shadow(crate::look::surface::resting(cx))
                    .rounded(if cx.theme().radius_lg > px(0.) {
                        cx.theme().radius_lg + px(2.)
                    } else {
                        px(0.)
                    })
                    .overflow_hidden()
            })
            .refine_style(&self.style)
            .children(
                self.children
                    .into_iter()
                    .enumerate()
                    .map(|(ix, accordion)| {
                        if accordion.open {
                            open_indices.borrow_mut().insert(ix);
                        }
                        let disabled = self.disabled || accordion.disabled;

                        accordion
                            .index(ix)
                            .last(ix == last_ix)
                            .with_size(self.size)
                            .disabled(disabled)
                            .on_toggle_click({
                                let open_indices = open_indices.clone();
                                let on_toggle = on_toggle.clone();
                                move |open, window, cx| {
                                    let open_now = {
                                        let mut open_indices = open_indices.borrow_mut();
                                        let mut current =
                                            open_indices.iter().copied().collect::<Vec<_>>();
                                        current.sort_unstable();
                                        let Some(next) = next_open_items(
                                            &current,
                                            ix,
                                            *open,
                                            multiple,
                                            collapsible,
                                        ) else {
                                            return;
                                        };
                                        *open_indices = next.iter().copied().collect();
                                        next
                                    };
                                    if let Some(on_toggle) = &on_toggle {
                                        on_toggle(&open_now, window, cx);
                                    }
                                }
                            })
                    }),
            )
    }
}

/// The items open after item `ix` asks to open (`opening`) or close, in
/// ascending order. `None` when the press changes nothing: the last open item
/// of a one-at-a-time accordion that is not collapsible.
pub fn next_open_items(
    open: &[usize],
    ix: usize,
    opening: bool,
    multiple: bool,
    collapsible: bool,
) -> Option<Vec<usize>> {
    let mut next: Vec<usize> = if opening {
        let mut next = if multiple { open.to_vec() } else { Vec::new() };
        next.push(ix);
        next
    } else {
        if !multiple && !collapsible && open == [ix] {
            return None;
        }
        open.iter().copied().filter(|open| *open != ix).collect()
    };
    next.sort_unstable();
    next.dedup();
    Some(next)
}

/// An Accordion is a vertically stacked list of items, each of which can be expanded to reveal the content associated with it.
#[derive(IntoElement)]
pub struct AccordionItem {
    index: usize,
    last: bool,
    style: StyleRefinement,
    hover_style: Option<StyleRefinement>,
    title_style: StyleRefinement,
    content_style: StyleRefinement,
    icon: Option<Icon>,
    title: AnyElement,
    title_text: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    children: Vec<AnyElement>,
    open: bool,
    size: Size,
    disabled: bool,
    on_toggle_click: Option<Arc<dyn Fn(&bool, &mut Window, &mut App)>>,
}

impl AccordionItem {
    /// Create a new AccordionItem.
    pub fn new() -> Self {
        Self {
            index: 0,
            last: false,
            style: StyleRefinement::default(),
            hover_style: None,
            title_style: StyleRefinement::default(),
            content_style: StyleRefinement::default(),
            icon: None,
            title: SharedString::default().into_any_element(),
            title_text: None,
            accessibility_label: None,
            children: Vec::new(),
            open: false,
            disabled: false,
            on_toggle_click: None,
            size: Size::default(),
        }
    }

    /// Set the icon for the accordion item.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Set the title for the accordion item.
    ///
    /// A plain-text title also names the trigger for screen readers. For any
    /// other element, set [`Self::accessibility_label`].
    pub fn title(mut self, title: impl IntoElement + 'static) -> Self {
        self.title_text = plain_text(&title);
        self.title = title.into_any_element();
        self
    }

    /// Name the trigger for screen readers, for a title that isn't plain text.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set extra style for the title row.
    pub fn title_style(mut self, style: StyleRefinement) -> Self {
        self.title_style = style;
        self
    }

    /// Set the style of the title row while the mouse is over it.
    ///
    /// Replaces the default hover wash on the trigger only.
    pub fn hover(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.hover_style = Some(f(StyleRefinement::default()));
        self
    }

    /// Set extra style for the content below the title.
    pub fn content_style(mut self, style: StyleRefinement) -> Self {
        self.content_style = style;
        self
    }

    fn index(mut self, index: usize) -> Self {
        self.index = index;
        self
    }

    fn last(mut self, last: bool) -> Self {
        self.last = last;
        self
    }

    fn on_toggle_click(
        mut self,
        on_toggle_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_click = Some(Arc::new(on_toggle_click));
        self
    }
}

impl ParentElement for AccordionItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Sizable for AccordionItem {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for AccordionItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The text of a title given as a string, if it was one.
fn plain_text(title: &dyn std::any::Any) -> Option<SharedString> {
    if let Some(text) = title.downcast_ref::<&'static str>() {
        Some(SharedString::from(*text))
    } else if let Some(text) = title.downcast_ref::<String>() {
        Some(SharedString::from(text.clone()))
    } else {
        title.downcast_ref::<SharedString>().cloned()
    }
}

impl RenderOnce for AccordionItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text_size = match self.size {
            Size::XSmall => px(12.),
            Size::Large => px(14.),
            _ => px(13.),
        };
        // A toggle from the keyboard opens or closes at once; a pointer
        // toggle moves. Each keyboard toggle starts the reveal on fresh
        // motion state, which adopts its target without travelling.
        let keyboard_toggles = window.use_keyed_state(
            ElementId::NamedInteger("accordion-keyboard-toggles".into(), self.index as u64),
            cx,
            |_, _| 0_u32,
        );
        let generation = *keyboard_toggles.read(cx);
        let progress = spring(
            ElementId::Name(format!("accordion-panel-{}-{generation}", self.index).into()),
            if self.open { 1. } else { 0. },
            cx.theme().motion_tokens().spring_control,
            window,
            cx,
        );
        let name = self.accessibility_label.clone().or(self.title_text.clone());
        let trigger = AccordionTrigger::new(("trigger", self.index))
            .when_some(name, |this, name| this.aria_label(name))
            .open(self.open)
            .disabled(self.disabled)
            .h_flex()
            .flex_row_dir(cx)
            .justify_between()
            .gap_3()
            .font_medium()
            .map(|this| match self.size {
                Size::XSmall => this.py_1().px_1p5(),
                Size::Small => this.py_1p5().px_2(),
                Size::Large => this.py_3().px_4(),
                _ => this.py_2().px_3(),
            })
            .when(self.open, |this| this.text_color(cx.theme().foreground))
            .refine_style(&self.title_style)
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .map(|this| match self.size {
                        Size::XSmall | Size::Small => this.gap_1(),
                        _ => this.gap_2(),
                    })
                    .when_some(self.icon, |this, icon| {
                        this.child(icon.with_size(self.size))
                    })
                    .child(self.title),
            )
            .when(!self.disabled, |this| {
                let (hover, held) = crate::press_fills(gpui::transparent_black(), cx);
                this.hover(|style| self.hover_style.unwrap_or_else(|| style.bg(hover)))
                    .active(|style| style.bg(held))
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .xsmall()
                            .flex_none()
                            .text_color(cx.theme().muted_foreground)
                            // Turns with the panel's reveal rather than snapping.
                            .rotate(percentage(0.5 * progress.clamp(0., 1.))),
                    )
                    .when_some(self.on_toggle_click, |this, on_toggle_click| {
                        this.on_change(move |open, event, window, cx| {
                            if matches!(event, ClickEvent::Keyboard(_)) {
                                keyboard_toggles.update(cx, |count, _| {
                                    *count = count.wrapping_add(1)
                                });
                            }
                            on_toggle_click(&open, window, cx);
                        })
                    })
            });

        div().flex_1().child(
            BaseAccordionItem::new()
                .open(self.open)
                .disabled(self.disabled)
                .header(
                    BaseAccordionHeader::new(trigger)
                        .id(("header", self.index))
                        .w_full(),
                )
                .panel(
                    BaseAccordionPanel::new()
                        .id(("panel", self.index))
                        .open(self.open)
                        // Mounted while the reveal moves; a settled closed panel
                        // unmounts, so its content costs no layout or paint. A
                        // settled spring returns exactly 0, and `!=` keeps a
                        // bouncy theme spring mounted while it dips below 0.
                        // Reduced motion reopens straight to full progress, which
                        // needs the reveal's height from a mounted frame.
                        .keep_mounted(progress != 0. || cx.reduce_motion())
                        .w_full()
                        .child(MotionReveal::new(
                            ("content", self.index),
                            progress,
                            div()
                                .text_color(crate::look::ink::muted(cx))
                                .map(|this| match self.size {
                                    Size::XSmall => this.pb_1().px_1p5(),
                                    Size::Small => this.pb_1p5().px_2(),
                                    Size::Large => this.pb_3().px_4(),
                                    _ => this.pb_2().px_3(),
                                })
                                .refine_style(&self.content_style)
                                .children(self.children)
                                .into_any_element(),
                        )),
                )
                .v_flex()
                .w_full()
                .bg(cx.theme().tokens.accordion)
                .overflow_hidden()
                .when(!self.last, |this| {
                    this.border_b_1()
                        .border_color(crate::look::ink::hairline(cx))
                })
                .text_size(text_size)
                .line_height(px(20.))
                .refine_style(&self.style),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Context, Render, TestAppContext, div, px};

    use super::*;

    #[test]
    fn one_at_a_time_opening_replaces_the_open_item() {
        assert_eq!(next_open_items(&[0], 2, true, false, true), Some(vec![2]));
        assert_eq!(next_open_items(&[], 1, true, false, false), Some(vec![1]));
    }

    #[test]
    fn multiple_opening_adds_and_closing_removes() {
        assert_eq!(next_open_items(&[0], 2, true, true, true), Some(vec![0, 2]));
        assert_eq!(
            next_open_items(&[0, 2], 0, false, true, true),
            Some(vec![2])
        );
        assert_eq!(next_open_items(&[2], 2, true, true, true), Some(vec![2]));
    }

    #[test]
    fn a_non_collapsible_accordion_keeps_its_last_item_open() {
        assert_eq!(next_open_items(&[1], 1, false, false, false), None);
        assert_eq!(next_open_items(&[1], 1, false, false, true), Some(vec![]));
        // Multiple accordions ignore the setting.
        assert_eq!(next_open_items(&[1], 1, false, true, false), Some(vec![]));
    }

    #[test]
    fn plain_text_titles_name_the_trigger() {
        assert_eq!(
            plain_text(&"Is it accessible?").as_deref(),
            Some("Is it accessible?")
        );
        assert_eq!(
            plain_text(&String::from("Billing")).as_deref(),
            Some("Billing")
        );
        assert_eq!(
            plain_text(&SharedString::from("Plans")).as_deref(),
            Some("Plans")
        );
        assert_eq!(plain_text(&42u8), None);
    }

    struct Harness;

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Accordion::new("accordion-layout")
                .w(px(240.))
                .h(px(100.))
                .item(|item| {
                    item.open(true)
                        .title(div().debug_selector(|| "first-title".into()).child("First"))
                        .child(div().debug_selector(|| "first-content".into()).h(px(60.)))
                })
                .item(|item| {
                    item.title(
                        div()
                            .debug_selector(|| "second-title".into())
                            .child("Second"),
                    )
                })
        }
    }

    #[gpui::test]
    fn expanded_panel_keeps_content_between_its_header_and_the_next_item(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Harness);
        cx.update(|window, cx| crate::test_redraw(window, cx));

        let first = cx.debug_bounds("first-title").unwrap();
        let content = cx.debug_bounds("first-content").unwrap();
        let second = cx.debug_bounds("second-title").unwrap();
        assert!(first.origin.y < content.origin.y);
        assert!(content.origin.y + content.size.height <= second.origin.y);
    }

    struct Toggle(bool);

    impl Render for Toggle {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Accordion::new("accordion-toggle")
                .w(px(240.))
                .item(|item| {
                    item.open(self.0)
                        .title("Item")
                        .child(div().debug_selector(|| "toggle-content".into()).h(px(60.)))
                })
                .item(|item| item.title("Next"))
        }
    }

    fn content_height(cx: &mut gpui::VisualTestContext) -> Option<gpui::Pixels> {
        cx.update(|window, cx| crate::test_redraw(window, cx));
        cx.debug_bounds("toggle-content")
            .map(|bounds| bounds.size.height)
    }

    #[gpui::test]
    fn settled_closed_panel_unmounts_its_content(cx: &mut TestAppContext) {
        cx.update(crate::theme::init);
        let (view, cx) = cx.add_window_view(|_, _| Toggle(false));
        assert_eq!(content_height(cx), None);

        view.update(cx, |view, cx| {
            view.0 = true;
            cx.notify();
        });
        assert_eq!(content_height(cx), Some(px(60.)));
        for _ in 0..100 {
            cx.executor().advance_clock(Duration::from_millis(16));
            assert_eq!(content_height(cx), Some(px(60.)));
        }

        // The closing reveal keeps the content until the spring settles.
        view.update(cx, |view, cx| {
            view.0 = false;
            cx.notify();
        });
        let mut closing_frames = 0;
        while content_height(cx).is_some() {
            closing_frames += 1;
            assert!(closing_frames < 100, "closed content stayed mounted");
            cx.executor().advance_clock(Duration::from_millis(16));
        }
        assert!(
            closing_frames > 1,
            "content unmounted before the reveal ran"
        );
    }
}
