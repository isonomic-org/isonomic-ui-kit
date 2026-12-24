// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the Petri net.

use crate::Story;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
};
use isonomic_ui_extra::petri_net::{PetriNet, PetriPlace, PetriTransition, PlaceKind, RunStep};

/// A made-up release where a backend and a frontend agent build in
/// parallel, a tester joins their work and you approve the ship; and a
/// small net you fire by hand.
pub struct PetriNetStory {
    release: Entity<PetriNet>,
    by_hand: Entity<PetriNet>,
}

impl PetriNetStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let release = cx.new(|cx| {
                PetriNet::new(
                    "petri-release",
                    "Launch 3.1",
                    vec![
                        PetriPlace::new("api-todo", "Sync to write", 0., 0.).tokens(1),
                        PetriPlace::new("ui-todo", "Page to draw", 0., 1.).tokens(1),
                        PetriPlace::new("api-ready", "Sync done", 2., 0.),
                        PetriPlace::new("ui-ready", "Page done", 2., 1.),
                        PetriPlace::new("tested", "Checks pass", 4., 0.5),
                        PetriPlace::new("live", "Live", 6., 0.5).kind(PlaceKind::End),
                    ],
                    vec![
                        PetriTransition::new("api", "Write sync", 1., 0.)
                            .inputs(["api-todo"])
                            .outputs(["api-ready"])
                            .agent("Backend", None),
                        PetriTransition::new("ui", "Draw page", 1., 1.)
                            .inputs(["ui-todo"])
                            .outputs(["ui-ready"])
                            .agent("Frontend", None),
                        PetriTransition::new("test", "Integrate", 3., 0.5)
                            .inputs(["api-ready", "ui-ready"])
                            .outputs(["tested"])
                            .agent("Tester", None),
                        PetriTransition::new("ship", "Approve ship", 5., 0.5)
                            .inputs(["tested"])
                            .outputs(["live"])
                            .person("Dana"),
                    ],
                    cx,
                )
                .run([RunStep::from(["api", "ui"]), "test".into(), "ship".into()])
            });
            let by_hand = cx.new(|cx| {
                PetriNet::new(
                    "petri-hand",
                    "Draft and check",
                    vec![
                        PetriPlace::new("brief", "Brief", 0., 0.).tokens(2),
                        PetriPlace::new("draft", "Draft", 2., 0.).tokens(1),
                        PetriPlace::new("done", "Checked", 4., 0.).kind(PlaceKind::End),
                    ],
                    vec![
                        PetriTransition::new("write", "Write", 1., 0.)
                            .inputs(["brief"])
                            .outputs(["draft"])
                            .agent("Writer", None),
                        PetriTransition::new("check", "Check", 3., 0.)
                            .inputs(["draft"])
                            .outputs(["done"])
                            .agent("Checker", None),
                    ],
                    cx,
                )
            });
            Self { release, by_hand }
        })
    }
}

impl Story for PetriNetStory {
    fn title() -> &'static str {
        "Petri net"
    }

    fn description() -> &'static str {
        "Agents working in parallel and waiting on each other: tokens in places, steps that fire only when every input is ready, and a person's step that waits for approval."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for PetriNetStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_6()
            .child(self.release.clone())
            .child(self.by_hand.clone())
    }
}
