// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The card a reply links a task with, for the row under a turn
//! ([`ThreadMessage::below`](super::ThreadMessage::below)): a raised card
//! 40 high with 10px corners, the task's state icon, its title in the sans
//! at 13/20 medium, the state as a coloured tag, and a chevron.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::{ActiveTheme as _, Icon, StyledExt as _, button::Button, h_flex};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::Tone;
use crate::status_badge::{StatusBadge, tone_icon};

/// How tall the card is.
pub const TASK_CARD_HEIGHT: Pixels = px(40.);

type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A task a reply started or points to, opened with a click.
#[derive(IntoElement)]
pub struct TaskCard {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    state: Option<(SharedString, Tone)>,
    icon: Option<Icon>,
    on_click: Option<ClickHandler>,
}

impl TaskCard {
    /// A card for the task with this title.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            state: None,
            icon: None,
            on_click: None,
        }
    }

    /// The task's state, such as "Working" in the info tone: a tag after the
    /// title, and the tone's icon before it unless [`icon`](Self::icon) sets
    /// one.
    pub fn state(mut self, label: impl Into<SharedString>, tone: Tone) -> Self {
        self.state = Some((label.into(), tone));
        self
    }

    /// The icon before the title, in place of the state's own.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Run when the card is pressed: open the task.
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for TaskCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TaskCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let tone = self.state.as_ref().map_or(Tone::Neutral, |(_, tone)| *tone);
        let lead_ink = match tone {
            Tone::Neutral => quiet,
            tone => tone.color(cx),
        };
        let icon = self
            .icon
            .unwrap_or_else(|| Icon::new(tone_icon(tone)))
            .size(px(16.))
            .text_color(lead_ink);
        let spoken = match &self.state {
            Some((label, _)) => format!("{}, {label}", self.title),
            None => self.title.to_string(),
        };
        let badge_id = ElementId::NamedChild(self.id.clone().into(), "state".into());
        let click = self.on_click;
        let mut card = Button::new(self.id)
            .debug_selector(|| "task-card".into())
            .accessibility_label(spoken)
            .h(TASK_CARD_HEIGHT)
            .max_w_full()
            .rounded(theme.radius_lg)
            .pl(px(12.))
            .pr(px(10.))
            .font_family(theme.font_family.clone())
            .child(
                h_flex()
                    .min_w_0()
                    .gap_2()
                    .child(icon)
                    .child(div().min_w_0().truncate().child(self.title))
                    // The card's name already says the state, so the tag is
                    // only seen, not read a second time.
                    .when_some(self.state, |this, (label, tone)| {
                        this.child(
                            StatusBadge::new(badge_id, label)
                                .tone(tone)
                                .tag()
                                .unspoken(),
                        )
                    })
                    .child(
                        Icon::new(CatalogIcon::ChevronRight)
                            .size(px(14.))
                            .text_color(quiet),
                    ),
            );
        if let Some(click) = click {
            card = card.on_click(move |_, window, cx| click(window, cx));
        }
        card.refine_style(&self.style)
    }
}
