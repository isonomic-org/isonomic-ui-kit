// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Status badge: a labelled pill in a tone, with an optional live dot, a capped count and a remove button.
//!
//! The kit's badge marks a count or dot on something else; this one stands
//! on its own as a word: "Running", "Needs review", "Paid". A live dot
//! pulses while something is in progress. A count is capped ("99+"), and a
//! removable badge has a named close button, for filters and tags.
//!
//! Each of the five tones (neutral, info, success, warning, danger) can lead
//! with a still dot or an icon: its own icon from [`tone_icon`], or any other.

use std::{cell::Cell, rc::Rc};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{LogicalStyledExt as _, PressableExt as _};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::common::Tone;

/// Write a count with a cap: 7, 99, "99+".
pub fn capped(count: u32, max: u32) -> String {
    if count > max {
        format!("{max}+")
    } else {
        count.to_string()
    }
}

/// The icon a tone leads with when it is asked to show its own.
pub fn tone_icon(tone: Tone) -> CatalogIcon {
    match tone {
        Tone::Neutral => CatalogIcon::CircleDash,
        Tone::Info => CatalogIcon::Information,
        Tone::Success => CatalogIcon::CheckmarkOutline,
        Tone::Warning => CatalogIcon::WarningAlt,
        Tone::Danger => CatalogIcon::Error,
    }
}

/// What a screen reader hears: the label, the count, and "in progress"
/// while live.
pub fn spoken_label(label: &str, count: Option<u32>, live: bool) -> String {
    let live = if live { ", in progress" } else { "" };
    match count {
        Some(n) if label.is_empty() => format!("{n}{live}"),
        Some(n) => format!("{label}, {n}{live}"),
        None => format!("{label}{live}"),
    }
}

/// A badge's height and side padding: the small pill, the medium pill, or
/// the tag.
fn shape(medium: bool, tag: bool) -> (f32, f32) {
    match (tag, medium) {
        (true, _) => (18., 6.),
        (false, true) => (22., 9.),
        (false, false) => (20., 8.),
    }
}

/// Keep the tone, including on the extra layer behind a count.
fn colors(tone: Tone, solid: bool, cx: &App) -> (Hsla, Hsla) {
    let theme = cx.theme();
    if solid {
        let fill = match tone {
            Tone::Neutral => theme.foreground,
            _ => tone.color(cx),
        };
        return (fill, theme.background);
    }
    if tone == Tone::Neutral {
        let ink = theme.muted_foreground.blend(theme.foreground.opacity(0.16));
        return (theme.foreground.opacity(0.07), ink);
    }
    (tone.tint(cx), tone.color(cx))
}

fn count_colors(ink: Hsla, solid: bool, cx: &App) -> (Hsla, Hsla) {
    // On a solid pill, washing with the reversed text color would make
    // the count less legible. Deepen the fill instead.
    let strong = cx.theme().foreground;
    if solid {
        (strong.opacity(0.15), ink)
    } else {
        (ink.opacity(0.15), ink.blend(strong.opacity(0.20)))
    }
}

/// What leads the label.
#[derive(Clone)]
enum Lead {
    /// Nothing.
    None,
    /// A still dot in the tone.
    Dot,
    /// An icon in the tone.
    Icon(Box<Icon>),
    /// The tone's own icon, whatever the tone ends up being.
    ToneIcon,
}

/// A labelled status pill.
#[derive(IntoElement)]
pub struct StatusBadge {
    id: ElementId,
    style: StyleRefinement,
    label: SharedString,
    tone: Tone,
    live: bool,
    count: Option<u32>,
    max: u32,
    solid: bool,
    lead: Lead,
    medium: bool,
    tag: bool,
    /// Whether it reads as a status of its own. Off inside something that
    /// already says the state in its name.
    spoken: bool,
    on_remove: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl StatusBadge {
    /// Create a neutral badge.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            label: label.into(),
            tone: Tone::Neutral,
            live: false,
            count: None,
            max: 99,
            solid: false,
            lead: Lead::None,
            medium: false,
            tag: false,
            spoken: true,
            on_remove: None,
        }
    }

    /// Set its tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Show a steady dot with a pulsing halo for something in progress.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    /// Show a count, capped at `max`. With an empty label the count is
    /// centered in the pill and the full value remains available to speech.
    pub fn count(mut self, count: u32, max: u32) -> Self {
        self.count = Some(count);
        self.max = max.max(1);
        self
    }

    /// Lead with a steady dot in the tone. A live badge also has a halo.
    pub fn dot(mut self) -> Self {
        self.lead = Lead::Dot;
        self
    }

    /// Lead with an icon in the tone.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.lead = Lead::Icon(Box::new(icon.into()));
        self
    }

    /// Lead with the tone's own icon (see [`tone_icon`]).
    pub fn tone_icon(mut self) -> Self {
        self.lead = Lead::ToneIcon;
        self
    }

    /// Use the medium size: 22px tall with 12px text and a 13px icon, in
    /// place of the small 20px pill.
    pub fn medium(mut self) -> Self {
        self.medium = true;
        self
    }

    /// Draw it as a small tag rather than a pill: 18px tall, 4px corners,
    /// 6px side padding, 11/16 medium text and no dot, even while live (a
    /// live tag still says "in progress" to a screen reader). For a state
    /// beside a title, such as a task's in a list or a card.
    pub fn tag(mut self) -> Self {
        self.tag = true;
        self
    }

    /// Draw it without a status of its own for assistive technology, for a
    /// badge inside a control whose name already says the state.
    pub(crate) fn unspoken(mut self) -> Self {
        self.spoken = false;
        self
    }

    /// Fill it with the tone instead of tinting it.
    pub fn solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }

    /// Give it a remove button.
    pub fn on_remove(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

impl Styled for StatusBadge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for StatusBadge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let remove_focus = self.on_remove.is_some().then(|| {
            window
                .use_keyed_state(
                    ElementId::NamedChild(self.id.clone().into(), "remove-focus".into()),
                    cx,
                    |_, cx| (cx.focus_handle().tab_stop(true), Rc::new(Cell::new(false))),
                )
                .read(cx)
                .clone()
        });
        let theme = cx.theme();
        let ring = theme.ring;
        let (bg, fg) = colors(self.tone, self.solid, cx);
        let tag = self.tag;
        let medium = self.medium && !tag;
        let dot = !tag;
        let standalone = self.label.is_empty() && self.count.is_some();
        let (label, trailing_count) = match self.count {
            Some(n) if standalone => (SharedString::from(capped(n, self.max)), None),
            count => (self.label.clone(), count),
        };
        let (height, pad_x) = shape(medium, tag);
        let has_lead = !tag && (self.live || !matches!(self.lead, Lead::None));
        h_flex()
            .flex_row_dir(cx)
            .id(self.id.clone())
            .flex_none()
            .max_w_full()
            .gap(px(if medium { 5. } else { 4. }))
            .h(px(height))
            .px(px(pad_x))
            .when(standalone && !has_lead, |this| {
                this.min_w(px(height)).px(px(pad_x - 2.)).justify_center()
            })
            .when(has_lead, |this| this.ps(px(pad_x - 2.), cx))
            .when(self.on_remove.is_some(), |this| this.pe(px(2.), cx))
            .map(|this| {
                if tag {
                    this.rounded(corner::sm(cx))
                } else {
                    this.rounded_full_style(cx)
                }
            })
            .bg(bg)
            .text_color(fg)
            .when(medium, |this| this.text_label_small())
            .when(!medium, |this| this.text_badge())
            .when(self.spoken, |this| {
                this.role(Role::Status)
                    .aria_label(spoken_label(&self.label, self.count, self.live))
            })
            .when(
                dot && (self.live || matches!(self.lead, Lead::Dot)),
                |this| {
                    let dot_color = if !self.solid && self.tone == Tone::Neutral {
                        look::mix(fg, theme.background, 0.4)
                    } else {
                        fg
                    };
                    let mark = div()
                        .relative()
                        .flex_none()
                        .size(px(6.))
                        .mx(px(1.))
                        .rounded_full_style(cx)
                        .bg(dot_color);
                    this.child(mark.when(self.live && !cx.reduce_motion(), |mark| {
                        let ease = isonomic_ui::base::animation::cubic_bezier(0.22, 1., 0.36, 1.);
                        mark.child(
                            div()
                                .absolute()
                                .rounded_full_style(cx)
                                .bg(dot_color)
                                .with_animation(
                                    ElementId::NamedChild(self.id.clone().into(), "pulse".into()),
                                    Animation::new(std::time::Duration::from_millis(1800))
                                        .repeat()
                                        .with_easing(move |t| ease((t / 0.7).min(1.))),
                                    |halo, delta| {
                                        let outset = 4.8 * delta;
                                        halo.top(px(-outset))
                                            .left(px(-outset))
                                            .size(px(6. + 2. * outset))
                                            .opacity(0.5 * (1. - delta))
                                    },
                                ),
                        )
                    }))
                },
            )
            .when_some(
                match self.lead.clone() {
                    Lead::Icon(icon) if !self.live => Some(*icon),
                    Lead::ToneIcon if !self.live => Some(Icon::new(tone_icon(self.tone))),
                    _ => None,
                },
                |this, icon| {
                    this.child(icon.size(px(if medium { 13. } else { 12. })).text_color(fg))
                },
            )
            .child(div().min_w_0().truncate().child(label.clone()))
            .children(trailing_count.map(|n| {
                let (fill, ink) = count_colors(fg, self.solid, cx);
                div()
                    .px_1()
                    .rounded_full_style(cx)
                    .bg(fill)
                    .text_color(ink)
                    .child(capped(n, self.max))
            }))
            .children(self.on_remove.zip(remove_focus).map(|(remove, focus)| {
                let on_key = remove.clone();
                let (focus, was_focused) = focus;
                let focused = focus.is_focused(window);
                let entered = !was_focused.replace(focused) && focused;
                let remove_id = ElementId::NamedChild(self.id.clone().into(), "remove".into());
                let hovered = window.use_keyed_state(
                    ElementId::NamedChild(self.id.clone().into(), "remove-hover".into()),
                    cx,
                    |_, _| false,
                );
                let fade = look::hover_fade(remove_id.clone(), *hovered.read(cx), window, cx);
                div()
                    // Signal the surrounding scroll owner once on keyboard entry.
                    // Subsequent frames must allow the user to scroll away.
                    .when(entered && window.last_input_was_keyboard(), |this| {
                        this.on_children_prepainted(|children, window, _| {
                            if let Some(icon) = children.first() {
                                window.request_autoscroll(*icon);
                            }
                        })
                    })
                    .id(remove_id)
                    .role(Role::Button)
                    .track_focus(&focus)
                    .when(focused, |this| this.border_1().border_color(ring))
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        // Enter and Space already click a focused element.
                        if matches!(event.keystroke.key.as_str(), "backspace" | "delete") {
                            cx.stop_propagation();
                            on_key(window, cx);
                        }
                    })
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full_style(cx)
                    .pressable(true)
                    .bg(look::mix(fg.opacity(0.), fg.opacity(0.15), fade))
                    .on_hover(move |over, window, cx| {
                        hovered.update(cx, |state, cx| {
                            if *state != *over {
                                *state = *over;
                                cx.notify();
                            }
                        });
                        window.refresh();
                    })
                    .aria_label(format!("Remove {label}"))
                    .on_click(move |_, window, cx| remove(window, cx))
                    .child(Icon::new(IconName::Close).xsmall())
            }))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct LiveBadge;

    impl isonomic_ui::Render for LiveBadge {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut isonomic_ui::Context<Self>,
        ) -> impl IntoElement {
            StatusBadge::new("job", "Running")
                .tone(Tone::Info)
                .live(true)
        }
    }

    #[isonomic_ui::test]
    fn a_live_dot_needs_no_animation_frames_under_reduced_motion(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        cx.update(isonomic_ui::component::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let (_, cx) = cx.add_window_view(|_, _| LiveBadge);
        cx.update(|window, cx| {
            assert_eq!(window.simulate_next_frame(cx), 0);
            cx.set_reduce_motion(false);
            window.refresh();
            window.draw(cx).clear(cx);
            assert!(window.simulate_next_frame(cx) > 0);
            cx.set_reduce_motion(true);
            window.refresh();
            window.draw(cx).clear(cx);
            assert_eq!(window.simulate_next_frame(cx), 0);
        });
    }

    #[isonomic_ui::test]
    fn labels_and_counts_are_readable_on_each_fill(cx: &mut isonomic_ui::TestAppContext) {
        use crate::contrast_color_picker::contrast_ratio;
        use isonomic_ui::component::{Theme, ThemeMode};
        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                for tone in [
                    Tone::Neutral,
                    Tone::Info,
                    Tone::Success,
                    Tone::Warning,
                    Tone::Danger,
                ] {
                    for solid in [false, true] {
                        let (fill, ink) = colors(tone, solid, cx);
                        let pill = cx.theme().background.blend(fill);
                        let (wash, number) = count_colors(ink, solid, cx);
                        for (text, backdrop) in [(ink, pill), (number, pill.blend(wash))] {
                            let ratio = contrast_ratio(text, backdrop);
                            assert!(ratio >= 4.5, "{mode:?} {tone:?} solid={solid}: {ratio}");
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn a_tag_is_shorter_and_tighter_than_the_pill() {
        assert_eq!(shape(false, false), (20., 8.));
        assert_eq!(shape(true, false), (22., 9.));
        assert_eq!(shape(false, true), (18., 6.));
        assert_eq!(shape(true, true), (18., 6.));
    }

    #[test]
    fn a_standalone_count_keeps_the_full_value_for_speech() {
        assert_eq!(spoken_label("", Some(140), false), "140");
        assert_eq!(spoken_label("", Some(6), true), "6, in progress");
    }

    #[test]
    fn counts_are_capped() {
        assert_eq!(capped(7, 99), "7");
        assert_eq!(capped(99, 99), "99");
        assert_eq!(capped(140, 99), "99+");
    }

    #[test]
    fn every_tone_has_its_own_icon() {
        let icons = [
            Tone::Neutral,
            Tone::Info,
            Tone::Success,
            Tone::Warning,
            Tone::Danger,
        ]
        .map(tone_icon);
        for (ix, icon) in icons.iter().enumerate() {
            assert!(!icons[ix + 1..].contains(icon), "{icon:?} is used twice");
        }
    }

    #[test]
    fn spoken_label_says_count_and_progress() {
        assert_eq!(spoken_label("Paid", None, false), "Paid");
        assert_eq!(spoken_label("Overdue", Some(7), false), "Overdue, 7");
        assert_eq!(
            spoken_label("Running", Some(3), true),
            "Running, 3, in progress"
        );
        assert_eq!(spoken_label("Running", None, true), "Running, in progress");
    }
}
