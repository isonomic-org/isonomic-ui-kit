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

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, InteractiveElement as _, IntoElement,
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
        Some(n) => format!("{label}, {n}{live}"),
        None => format!("{label}{live}"),
    }
}

/// A badge's height and side padding: the small pill, the medium pill, or
/// the tag.
fn shape(medium: bool, tag: bool) -> (f32, f32) {
    match (tag, medium) {
        (true, _) => (18., 6.),
        (false, true) => (24., 10.),
        (false, false) => (20., 8.),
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

    /// Show a pulsing dot for something in progress.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    /// Show a count, capped at `max`.
    pub fn count(mut self, count: u32, max: u32) -> Self {
        self.count = Some(count);
        self.max = max.max(1);
        self
    }

    /// Lead with a still dot in the tone. A live badge's pulsing dot takes
    /// its place.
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

    /// Use the medium size: 24px tall with 12px text and a 14px icon, in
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
                    |_, cx| cx.focus_handle().tab_stop(true),
                )
                .read(cx)
                .clone()
        });
        let theme = cx.theme();
        let ring = theme.ring;
        let color = match self.tone {
            Tone::Neutral => theme.foreground,
            tone => tone.color(cx),
        };
        // Tinted: the tone at 15% behind the tone's ink; neutral is a faint
        // ink wash behind quiet text.
        let (bg, fg) = match (self.solid, self.tone) {
            (true, _) => (color, theme.background),
            (false, Tone::Neutral) => (color.opacity(0.07), theme.muted_foreground),
            (false, _) => (color.opacity(0.15), color),
        };
        let tag = self.tag;
        let medium = self.medium && !tag;
        let dot = !tag;
        let label = self.label.clone();
        let (height, pad_x) = shape(medium, tag);
        h_flex()
            .id(self.id.clone())
            .flex_none()
            .gap(px(if medium { 6. } else { 4. }))
            .h(px(height))
            .px(px(pad_x))
            .when(self.on_remove.is_some(), |this| this.pr_0p5())
            .map(|this| {
                if tag {
                    this.rounded(corner::sm(cx))
                } else {
                    // A soft rectangle rather than a pill.
                    this.rounded(if medium {
                        corner::md(cx)
                    } else {
                        corner::md(cx) * (5. / 6.)
                    })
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
            .when(self.live && dot, |this| {
                this.child(
                    div()
                        .size(px(6.))
                        .rounded_full_style(cx)
                        .bg(fg)
                        .with_animation(
                            ElementId::NamedChild(self.id.clone().into(), "pulse".into()),
                            Animation::new(std::time::Duration::from_millis(1200)).repeat(),
                            |dot, delta| dot.opacity(0.35 + 0.65 * (1. - (delta * 2. - 1.).abs())),
                        ),
                )
            })
            .when(
                dot && !self.live && matches!(self.lead, Lead::Dot),
                |this| this.child(div().flex_none().size(px(6.)).rounded_full_style(cx).bg(fg)),
            )
            .when_some(
                match self.lead.clone() {
                    Lead::Icon(icon) if !self.live => Some(*icon),
                    Lead::ToneIcon if !self.live => Some(Icon::new(tone_icon(self.tone))),
                    _ => None,
                },
                |this, icon| {
                    this.child(icon.size(px(if medium { 14. } else { 12. })).text_color(fg))
                },
            )
            .child(label)
            .children(self.count.map(|n| {
                div()
                    .px_1()
                    .rounded_full_style(cx)
                    .bg(fg.opacity(0.15))
                    .child(capped(n, self.max))
            }))
            .children(self.on_remove.zip(remove_focus).map(|(remove, focus)| {
                let on_key = remove.clone();
                let focused = focus.is_focused(window);
                let remove_id = ElementId::NamedChild(self.id.clone().into(), "remove".into());
                let hovered = window.use_keyed_state(
                    ElementId::NamedChild(self.id.clone().into(), "remove-hover".into()),
                    cx,
                    |_, _| false,
                );
                let fade = look::hover_fade(remove_id.clone(), *hovered.read(cx), window, cx);
                div()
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
                    .aria_label(format!("Remove {}", self.label))
                    .on_click(move |_, window, cx| remove(window, cx))
                    .child(Icon::new(IconName::Close).xsmall())
            }))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_shorter_and_tighter_than_the_pill() {
        assert_eq!(shape(false, false), (20., 8.));
        assert_eq!(shape(true, false), (24., 10.));
        assert_eq!(shape(false, true), (18., 6.));
        assert_eq!(shape(true, true), (18., 6.));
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
