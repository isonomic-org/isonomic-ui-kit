// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The desktop app switcher (the design kit's "Tab Bar"): a rail down the left edge of every window, one
//! tab per app at the top and the person's picture or settings at the foot.

use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, hsla, point, prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::{PressableExt as _, TestSupportExt as _};
use rust_i18n::t;

use crate::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, ThemeStyled as _, badge::Badge, look,
    tooltip::Tooltip, v_flex,
};

/// The hover group each tab draws its icon under.
const TAB_GROUP: &str = "app-rail-tab";
/// The rail's width with labelled tabs.
const LABELLED_WIDTH: Pixels = px(64.);
/// The rail's width with icon-only tabs.
const COMPACT_WIDTH: Pixels = px(48.);

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How a [`AppRail`] draws its tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppRailLook {
    /// A 48 by 46 tab with an 18 px icon over its name, on a 64 px rail. The
    /// chosen tab sits on a raised white card. The default.
    #[default]
    Labelled,
    /// A 30 px square with a 16 px icon, on a 48 px rail with its own fill.
    /// The name shows as a tooltip.
    Compact,
}

/// The desktop app switcher, a rail down the left edge of the window.
///
/// Tabs go at the top. [`AppRail::header`] puts something above them, such as
/// a search button; [`AppRail::footer`] puts the person's picture or a
/// settings tab at the foot. Stretch it to the window's height.
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use isonomic_ui::component::{IconName, app_rail::{AppRail, AppRailTab}};
///
/// let _ = AppRail::new("apps")
///     .tab(AppRailTab::new("chat", IconName::Inbox, "Chat").selected(true))
///     .tab(AppRailTab::new("agent", IconName::Bot, "Agent"));
/// ```
#[derive(IntoElement)]
pub struct AppRail {
    id: ElementId,
    look: AppRailLook,
    label: SharedString,
    header: Vec<AnyElement>,
    tabs: Vec<AppRailTab>,
    footer: Vec<AnyElement>,
    style: StyleRefinement,
}

impl AppRail {
    /// An empty rail. Screen readers hear it as "Apps", in the person's language.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            look: AppRailLook::default(),
            label: t!("AppRail.label").into(),
            header: Vec::new(),
            tabs: Vec::new(),
            footer: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Labelled or icon-only tabs. The default is [`AppRailLook::Labelled`].
    pub fn look(mut self, look: AppRailLook) -> Self {
        self.look = look;
        self
    }

    /// Icon-only tabs on the narrow rail: [`AppRailLook::Compact`].
    pub fn compact(self) -> Self {
        self.look(AppRailLook::Compact)
    }

    /// The rail's name for screen readers, default "Apps".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Add a tab under the ones already there.
    pub fn tab(mut self, tab: AppRailTab) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Add several tabs.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = AppRailTab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    /// Put something above the tabs, such as a search button.
    pub fn header(mut self, element: impl IntoElement) -> Self {
        self.header.push(element.into_any_element());
        self
    }

    /// Put something at the foot of the rail, such as the person's picture.
    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer.push(element.into_any_element());
        self
    }
}

impl Styled for AppRail {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AppRail {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = self.look;
        let compact = look == AppRailLook::Compact;
        let tabs = v_flex()
            .id("tabs")
            .items_center()
            .flex_shrink_0()
            .role(Role::TabList)
            .aria_label(self.label.clone())
            .gap(if compact { px(0.) } else { px(4.) })
            .children(self.tabs.into_iter().map(move |tab| tab.look(look)));

        v_flex()
            .id(self.id)
            .test_support()
            .h_full()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .overflow_hidden()
            .map(|this| {
                if compact {
                    this.w(COMPACT_WIDTH)
                        .pt(px(10.))
                        .pb(px(8.))
                        .bg(cx.theme().sidebar)
                } else {
                    this.w(LABELLED_WIDTH).pt(px(8.)).pb(px(12.)).px(px(8.))
                }
            })
            .refine_style(&self.style)
            .child(
                v_flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(12.))
                    .children(self.header)
                    .child(tabs),
            )
            .child(
                v_flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .children(self.footer),
            )
    }
}

/// What a [`AppRailTab`] shows to ask for attention.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Attention {
    #[default]
    None,
    Dot,
    Count(usize),
}

/// One app in a [`AppRail`]: an icon and the app's name.
///
/// Tab reaches it and Enter or Space opens it. A compact rail shows the name
/// as a tooltip; screen readers always hear it.
#[derive(IntoElement)]
pub struct AppRailTab {
    id: ElementId,
    icon: Icon,
    label: SharedString,
    selected: bool,
    disabled: bool,
    attention: Attention,
    look: AppRailLook,
    on_click: Option<ClickHandler>,
}

impl AppRailTab {
    /// A tab for the app called `label`, drawn with `icon`.
    pub fn new(
        id: impl Into<ElementId>,
        icon: impl Into<Icon>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            label: label.into(),
            selected: false,
            disabled: false,
            attention: Attention::None,
            look: AppRailLook::default(),
            on_click: None,
        }
    }

    /// Whether this is the app on screen.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// A disabled tab is drawn faded, takes no clicks and no Tab stop.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A dot at the icon's corner: the app has something new.
    pub fn dot(mut self) -> Self {
        self.attention = Attention::Dot;
        self
    }

    /// A count at the icon's corner, such as unread messages. Zero shows
    /// nothing.
    pub fn count(mut self, count: usize) -> Self {
        self.attention = if count == 0 {
            Attention::None
        } else {
            Attention::Count(count)
        };
        self
    }

    /// Called when the tab is clicked, or pressed with Enter or Space.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    fn look(mut self, look: AppRailLook) -> Self {
        self.look = look;
        self
    }
}

/// The raised card under the chosen labelled tab: a hairline and a soft drop.
fn card_shadow(cx: &App) -> Vec<BoxShadow> {
    let shadow = |y: f32, blur: f32, spread: f32, alpha: f32| BoxShadow {
        color: hsla(0., 0., 0., alpha),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };
    if !cx.theme().shadow {
        return Vec::new();
    }
    if cx.theme().mode.is_dark() {
        vec![shadow(1., 1., -1., 0.4), shadow(1., 1., 0., 0.2)]
    } else {
        vec![shadow(1., 1., -1., 0.10), shadow(1., 1., 0., 0.05)]
    }
}

/// The card's edge.
fn card_edge(cx: &App) -> Hsla {
    if cx.theme().mode.is_dark() {
        hsla(0., 0., 1., 0.10)
    } else {
        hsla(0., 0., 0., 0.06)
    }
}

impl RenderOnce for AppRailTab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let compact = self.look == AppRailLook::Compact;
        let enabled = !self.disabled;
        let selected = self.selected;
        let focus_handle = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(enabled);
        let focused = focus_handle.is_focused(window);

        let strong = look::ink::strong(cx);
        let quiet = if compact {
            look::ink::icon(cx)
        } else {
            look::ink::subtle(cx)
        };
        let ink = if selected { strong } else { quiet };
        // Under the pointer an unchosen tab takes the light wash and full
        // ink; held, the strong wash. The chosen compact tab keeps the strong
        // wash, the chosen labelled tab its card.
        let hover = look::ink::wash(cx);
        let held = look::ink::wash_strong(cx);
        let live = enabled && !selected;
        let chosen_fill = if compact {
            look::ink::wash_strong(cx)
        } else {
            cx.theme().popover
        };
        let radius = cx.theme().radius * (4. / 3.);
        let label = self.label.clone();
        let tooltip = compact.then(|| self.label.clone());

        let icon_size = if compact { px(16.) } else { px(18.) };
        let glyph = |color: Hsla| self.icon.clone().with_size(icon_size).text_color(color);
        // An icon's colour is fixed when it is drawn, so a live tab carries a
        // second, full-ink copy that the pointer swaps in.
        let icon = div()
            .relative()
            .size(icon_size)
            .child(
                div()
                    .when(live, |this| {
                        this.group_hover(TAB_GROUP, |this| this.invisible())
                    })
                    .child(glyph(ink)),
            )
            .when(live, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .invisible()
                        .group_hover(TAB_GROUP, |this| this.visible())
                        .child(glyph(strong)),
                )
            });
        let icon = match self.attention {
            Attention::None => icon.into_any_element(),
            Attention::Dot => Badge::new().dot().child(icon).into_any_element(),
            Attention::Count(n) => Badge::new().count(n).child(icon).into_any_element(),
        };

        div()
            .id(self.id)
            .test_support()
            .track_focus(&focus_handle)
            .tab_stop(enabled)
            .role(Role::Tab)
            .aria_label(label.clone())
            .aria_selected(selected)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .rounded(radius)
            .text_color(ink)
            .map(|this| {
                if compact {
                    this.size(px(30.))
                } else {
                    this.w(px(48.)).h(px(46.)).gap(px(3.))
                }
            })
            .when(selected, |this| {
                this.bg(chosen_fill).when(!compact, |this| {
                    this.border_1()
                        .border_color(card_edge(cx))
                        .shadow(card_shadow(cx))
                })
            })
            .group(TAB_GROUP)
            .when(live, |this| {
                this.hover(move |this| this.bg(hover).text_color(strong))
                    .active(move |this| this.bg(held).text_color(strong))
            })
            .when(!enabled, |this| this.opacity(0.4))
            .pressable(enabled)
            .when(focused && enabled, |this| this.focus_ring_style(window, cx))
            .when_some(tooltip, |this, tooltip| {
                this.tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            })
            .child(icon)
            .when(!compact, |this| {
                this.child(
                    div()
                        .text_size(px(10.))
                        .line_height(px(10.))
                        .font_medium()
                        .whitespace_nowrap()
                        .child(label),
                )
            })
            .when_some(self.on_click.filter(|_| enabled), |this, on_click| {
                this.on_click(move |event, window, cx| on_click(event, window, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui::{
        Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext,
        VisualTestContext, point, px,
    };

    use super::*;
    use crate::IconName;

    struct Harness {
        look: AppRailLook,
        pressed: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let tab = |id: &'static str, icon: IconName, label: &'static str| {
                let pressed = self.pressed.clone();
                AppRailTab::new(id, icon, label)
                    .on_click(move |_, _, _| pressed.borrow_mut().push(id))
            };
            AppRail::new("apps")
                .look(self.look)
                .tab(tab("chat", IconName::Inbox, "Chat").selected(true))
                .tab(tab("off", IconName::Settings, "Off").disabled(true))
                .tab(tab("agent", IconName::Bot, "Agent").count(3))
        }
    }

    fn harness(
        cx: &mut TestAppContext,
        look: AppRailLook,
    ) -> (&mut VisualTestContext, Rc<RefCell<Vec<&'static str>>>) {
        cx.update(crate::init);
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let pressed = pressed.clone();
            move |_, _| Harness { look, pressed }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (cx, pressed)
    }

    fn press(cx: &mut VisualTestContext, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }

    #[gpui::test]
    fn a_labelled_tab_is_48_by_46_on_a_64_rail(cx: &mut TestAppContext) {
        let (cx, pressed) = harness(cx, AppRailLook::Labelled);
        // First tab: 8 px top and side padding.
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        assert_eq!(*pressed.borrow(), ["chat"]);
        // Third tab starts at 8 + 46 + 4 + 46 + 4 = 108.
        cx.simulate_click(point(px(32.), px(130.)), Modifiers::default());
        assert_eq!(*pressed.borrow(), ["chat", "agent"]);
        // The rail's own edge, outside the 48 px tab, takes no click.
        cx.simulate_click(point(px(60.), px(20.)), Modifiers::default());
        assert_eq!(pressed.borrow().len(), 2);
    }

    #[gpui::test]
    fn a_compact_tab_is_a_30_square(cx: &mut TestAppContext) {
        let (cx, pressed) = harness(cx, AppRailLook::Compact);
        // Tabs start 10 px down, centred in 48: x 9..39.
        cx.simulate_click(point(px(24.), px(20.)), Modifiers::default());
        // Third tab: 10 + 30 + 30 = 70..100.
        cx.simulate_click(point(px(24.), px(85.)), Modifiers::default());
        // Second, disabled tab takes no click.
        cx.simulate_click(point(px(24.), px(55.)), Modifiers::default());
        assert_eq!(*pressed.borrow(), ["chat", "agent"]);
    }

    #[gpui::test]
    fn tab_skips_the_disabled_tab_and_enter_opens(cx: &mut TestAppContext) {
        let (cx, pressed) = harness(cx, AppRailLook::Labelled);
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        press(cx, "enter");
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        press(cx, "space");
        assert_eq!(*pressed.borrow(), ["chat", "agent"]);
    }
}
