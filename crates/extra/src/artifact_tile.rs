// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Artifact tile: a rendered preview of a document, table or picture, with its name and a quiet line under it, for a grid of artifacts.
//!
//! The preview is whatever the caller draws, clipped to a rounded box on a
//! faint fill; the name and the line sit below it, not on it, and each ends
//! in an ellipsis when space runs out. A tile with a click handler is one
//! target: the preview's edge firms up under the pointer, it is a Tab stop
//! that Enter or Space opens, and keyboard focus draws the ring around the
//! preview.

use std::rc::Rc;

use isonomic_ui::base::{PressableExt as _, TestSupportExt as _};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::{ActiveTheme as _, StyledExt as _, look, v_flex};
use isonomic_ui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

/// The preview's width to height, as the design's 266 by 149 tile.
pub const ARTIFACT_TILE_ASPECT: f32 = 266. / 149.;
/// Room between tiles in a grid.
pub const ARTIFACT_TILE_GAP: Pixels = px(14.);

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A preview of one artifact with its name and a line under it.
#[derive(IntoElement)]
pub struct ArtifactTile {
    id: ElementId,
    style: StyleRefinement,
    name: SharedString,
    line: Option<SharedString>,
    preview: Option<AnyElement>,
    on_click: Option<ClickHandler>,
}

impl ArtifactTile {
    /// A tile named `name`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            name: name.into(),
            line: None,
            preview: None,
            on_click: None,
        }
    }

    /// The quiet line under the name, such as "Document · today".
    pub fn line(mut self, line: impl Into<SharedString>) -> Self {
        self.line = Some(line.into());
        self
    }

    /// What the preview box shows: a scaled-down page, a chart, a picture.
    pub fn preview(mut self, preview: impl IntoElement) -> Self {
        self.preview = Some(preview.into_any_element());
        self
    }

    /// Open the artifact.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for ArtifactTile {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ArtifactTile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let clickable = self.on_click.is_some();
        let (fade, on_hover) = look::tracked_hover(
            ElementId::NamedChild(self.id.clone().into(), "hover".into()),
            clickable,
            window,
            cx,
        );
        let focus = clickable.then(|| {
            window
                .use_keyed_state(
                    ElementId::NamedChild(self.id.clone().into(), "focus".into()),
                    cx,
                    |_, cx| cx.focus_handle().tab_stop(true),
                )
                .read(cx)
                .clone()
        });
        let focused = focus.as_ref().is_some_and(|f| f.is_focused(window));
        let theme = cx.theme();
        let radius = theme.radius_lg;
        let wash = look::ink::wash(cx);
        let shadow = look::mix_shadows(
            &look::surface::resting(cx),
            &look::surface::resting_hover(cx),
            fade,
        );
        let spoken: SharedString = match &self.line {
            Some(line) => format!("{}, {line}", self.name).into(),
            None => self.name.clone(),
        };
        let click = self.on_click.clone();

        // The box clips what it shows; the ring and shadow sit on a frame
        // around it that doesn't, so keyboard focus can draw outside.
        let preview = div()
            .relative()
            .w_full()
            .aspect_ratio(ARTIFACT_TILE_ASPECT)
            .rounded(radius)
            .bg(wash)
            .shadow(shadow)
            .debug_selector(|| "artifact-tile-preview".into())
            .child(
                div()
                    .size_full()
                    .rounded(radius)
                    .overflow_hidden()
                    .children(self.preview),
            )
            .when(focused, |this| this.focus_ring_style(window, cx));

        v_flex()
            .id(self.id.clone())
            .test_support()
            .when(clickable, |this| this.role(Role::Button))
            .aria_label(spoken)
            .min_w_0()
            .gap_2()
            .when_some(focus, |this, focus| this.track_focus(&focus))
            .when(clickable, |this| {
                this.pressable(true)
                    // Held down, the whole tile dips a little.
                    .active(|this| this.opacity(0.85))
                    .on_hover(on_hover)
                    .on_click(move |event, window, cx| {
                        if let Some(click) = &click {
                            click(event, window, cx);
                        }
                    })
            })
            .child(preview)
            .child(
                v_flex()
                    .min_w_0()
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_label()
                            .child(self.name.clone()),
                    )
                    .when_some(self.line, |this, line| {
                        this.child(
                            div()
                                .w_full()
                                .truncate()
                                .text_caption()
                                .text_color(theme.muted_foreground)
                                .child(line),
                        )
                    }),
            )
            .refine_style(&self.style)
    }
}
