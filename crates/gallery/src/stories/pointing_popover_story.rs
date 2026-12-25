// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Placement, StyledExt as _,
    button::{Button, ButtonGroup, ButtonVariants as _},
    look::ink,
    pointing_popover::PointingPopover,
    v_flex,
};
use isonomic_ui::*;

use super::sample_pictures::landscape;
use crate::section;

pub struct PointingPopoverStory {
    open: bool,
    bearing: f32,
}

impl super::Story for PointingPopoverStory {
    fn title() -> &'static str {
        "Pointing Popover"
    }

    fn description() -> &'static str {
        "A popover that points at a spot, such as a place on a map."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self {
            open: true,
            bearing: 30.,
        })
    }
}

/// A dot at the spot a popover points at.
fn spot(x: f32, y: f32, cx: &App) -> impl IntoElement {
    div()
        .absolute()
        .left(px(x - 3.))
        .top(px(y - 3.))
        .size(px(6.))
        .rounded_full()
        .bg(cx.theme().primary)
}

impl Render for PointingPopoverStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let place = PointingPopover::new("place")
            .accessibility_label("Mill bridge")
            .at(point(px(230.), px(190.)))
            .offset(px(6.))
            .on_close({
                let story = cx.entity();
                move |_, cx| {
                    story.update(cx, |story, cx| {
                        story.open = false;
                        cx.notify();
                    })
                }
            })
            .child(div().font_semibold().child("Mill bridge"))
            .child(
                div()
                    .text_color(ink::muted(cx))
                    .child("Open to walkers until dusk."),
            );
        v_flex()
            .gap_3()
            .child(
                section("On a map")
                    .description("With a group of plain buttons and a compass that turns.")
                    .child(
                        div()
                            .relative()
                            .w(px(460.))
                            .h(px(280.))
                            .child(
                                img(landscape(2, 920, 560))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(spot(230., 190., cx))
                            .children(self.open.then_some(place))
                            .child(
                                v_flex()
                                    .absolute()
                                    .top_2()
                                    .right_2()
                                    .gap_2()
                                    .child(self.zoom(cx))
                                    .child(self.north(cx)),
                            ),
                    ),
            )
            .child(section("Sides").child(self.sides(cx)))
    }
}

impl PointingPopoverStory {
    fn zoom(&self, _: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("zoom")
            .plain()
            .floating()
            .layout(Axis::Vertical)
            .accessibility_label("Zoom")
            .child(
                Button::new("zoom-in")
                    .ghost()
                    .icon(IconName::Plus)
                    .tooltip("Zoom in"),
            )
            .child(
                Button::new("zoom-out")
                    .ghost()
                    .icon(IconName::Minus)
                    .tooltip("Zoom out")
                    .disabled(true),
            )
    }

    fn north(&self, cx: &mut Context<Self>) -> impl IntoElement {
        ButtonGroup::new("north").plain().floating().child(
            Button::new("turn")
                .ghost()
                .icon(Icon::compass(self.bearing))
                .tooltip("Turn the map")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.bearing = (this.bearing + 45.) % 360.;
                    cx.notify();
                })),
        )
    }

    fn sides(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sides = [
            (Placement::Top, "Above"),
            (Placement::Bottom, "Below"),
            (Placement::Left, "Left"),
            (Placement::Right, "Right"),
        ];
        div()
            .relative()
            .w(px(460.))
            .h(px(140.))
            .children(sides.iter().enumerate().flat_map(|(ix, (side, name))| {
                let x = 60. + 115. * ix as f32;
                [
                    spot(x, 70., cx).into_any_element(),
                    PointingPopover::new(*name)
                        .side(*side)
                        .at(point(px(x), px(70.)))
                        .offset(px(5.))
                        .px_2()
                        .py_1()
                        .child(*name)
                        .into_any_element(),
                ]
            }))
    }
}
