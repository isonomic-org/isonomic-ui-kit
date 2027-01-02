// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the commit trail.

use std::time::Duration;

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::commit_trail::{CommitPerson, CommitTrail, CommitTrailEvent, TrailCommit};

/// A recipe app's main branch, where people and an agent both commit, at
/// full width and at phone width.
pub struct CommitTrailStory {
    wide: Entity<CommitTrail>,
    narrow: Entity<CommitTrail>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn helper() -> CommitPerson {
    CommitPerson::agent("Sous")
}

fn main_commits(pending: bool) -> Vec<TrailCommit> {
    let mut list = Vec::new();
    if pending {
        list.push(
            TrailCommit::new("p1", "Scale servings in `recipe.rs`", helper())
                .kind("feat")
                .pending(true),
        );
    }
    list.extend([
        TrailCommit::new(
            "c9",
            "Retry image uploads in `upload.rs`",
            CommitPerson::new("Noor Haddad"),
        )
        .with(helper())
        .kind("fix")
        .when("12m", "Nov 29, 2026, 9:48 AM")
        .change("8f2c1a0", 2, 31, 6)
        .body("Uploads that time out now try twice more before showing the error."),
        TrailCommit::new(
            "c8",
            "Bump version in `Cargo.toml`",
            CommitPerson::new("Teo Varga"),
        )
        .kind("release")
        .tag("v2.4.0")
        .when("40m", "Nov 29, 2026, 9:20 AM")
        .change("c71e9d4", 1, 1, 1),
        TrailCommit::new(
            "m2",
            "Merge `shopping-list` into `main`",
            CommitPerson::new("Teo Varga"),
        )
        .kind("merge")
        .when("1h", "Nov 29, 2026, 9:01 AM")
        .commits(vec![
            TrailCommit::new("s3", "Group items by aisle", helper())
                .when("1h", "Nov 29, 2026, 8:55 AM")
                .change("4b0a7e2", 3, 88, 14),
            TrailCommit::new(
                "s2",
                "Share a list by link in `share.rs`",
                CommitPerson::new("Noor Haddad"),
            )
            .when("2h", "Nov 29, 2026, 8:12 AM")
            .change("d19f3c5", 2, 64, 0),
            TrailCommit::new("s1", "Add the list screen", helper())
                .with(CommitPerson::new("Noor Haddad"))
                .when("3h", "Nov 29, 2026, 7:30 AM")
                .change("70ac2b8", 5, 210, 3),
        ]),
        TrailCommit::new(
            "c7",
            "Speed up search over tags",
            CommitPerson::new("Ama Boateng"),
        )
        .kind("perf")
        .when("5h", "Nov 29, 2026, 5:02 AM")
        .change("e2d8b61", 2, 40, 52)
        .body("Tags are indexed once at start-up instead of on every key press."),
        TrailCommit::new(
            "c6",
            "Document the import format",
            CommitPerson::new("Ama Boateng"),
        )
        .kind("docs")
        .when("1d", "Nov 28, 2026, 4:40 PM")
        .change("1a9e044", 1, 72, 8),
    ]);
    list
}

fn older_commits() -> Vec<TrailCommit> {
    vec![
        TrailCommit::new(
            "c5",
            "Read recipes from `import.json`",
            CommitPerson::new("Ama Boateng"),
        )
        .with(helper())
        .kind("feat")
        .when("2d", "Nov 27, 2026, 3:15 PM")
        .change("9c4b2e1", 3, 120, 12),
        TrailCommit::new("c4", "Cover the unit converter", helper())
            .kind("test")
            .when("3d", "Nov 26, 2026, 11:02 AM")
            .change("3f70d9a", 1, 58, 0),
    ]
}

fn other_branch() -> Vec<TrailCommit> {
    vec![
        TrailCommit::new("o2", "Draft the meal planner", helper())
            .kind("feat")
            .when("3h", "Nov 29, 2026, 7:00 AM")
            .change("aa31c07", 4, 150, 0),
        TrailCommit::new("o1", "Branch from `main`", CommitPerson::new("Teo Varga"))
            .kind("chore")
            .when("4h", "Nov 29, 2026, 6:10 AM"),
    ]
}

impl CommitTrailStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let wide = cx.new(|cx| {
                let mut trail = CommitTrail::new("main", "main", window, cx)
                    .branches(&["main", "meal-planner"])
                    .commits(main_commits(true))
                    .has_more(true);
                trail.set_unfolded(&"m2".into(), true, cx);
                trail
            });
            let narrow = cx.new(|cx| {
                let mut trail = CommitTrail::new("narrow", "main", window, cx)
                    .branches(&["main", "meal-planner"])
                    .commits(main_commits(false))
                    .has_more(true);
                trail.set_unfolded(&"m2".into(), true, cx);
                // One commit starts open, with its hash to copy.
                trail.open_commit(Some("c9".into()), cx);
                trail
            });
            // The agent's pending commit lands after a moment.
            let target = wide.downgrade();
            cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(2400))
                    .await;
                _ = target.update(cx, |trail, cx| {
                    let mut list = main_commits(false);
                    list.insert(
                        0,
                        TrailCommit::new("p1", "Scale servings in `recipe.rs`", helper())
                            .kind("feat")
                            .when("now", "Nov 29, 2026, 10:00 AM")
                            .change("5e6d7f8", 2, 47, 9),
                    );
                    trail.set_commits(list, cx);
                });
            })
            .detach();
            let events = [&wide, &narrow]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, trail, event: &CommitTrailEvent, _, cx| {
                            this.last = match event {
                                CommitTrailEvent::Open(Some(id)) => format!("Opened {id}"),
                                CommitTrailEvent::Open(None) => "Closed the commit".into(),
                                CommitTrailEvent::Fold(id, open) => {
                                    format!("{} {id}", if *open { "Unfolded" } else { "Folded" })
                                }
                                CommitTrailEvent::More => {
                                    trail.update(cx, |t, cx| {
                                        t.append_commits(older_commits(), false, cx)
                                    });
                                    "Showing older commits".into()
                                }
                                CommitTrailEvent::Branch(name) => {
                                    let commits = if name.as_ref() == "main" {
                                        main_commits(false)
                                    } else {
                                        other_branch()
                                    };
                                    let name = name.clone();
                                    trail.update(cx, |t, cx| {
                                        t.set_branch(name.clone(), commits, cx)
                                    });
                                    format!("Showing {name}")
                                }
                            }
                            .into();
                            cx.notify();
                        },
                    )
                })
                .collect();
            Self {
                wide,
                narrow,
                last: "Open a commit, unfold a merge, or Tab in and use the arrows.".into(),
                _events: events,
            }
        })
    }
}

impl Story for CommitTrailStory {
    fn title() -> &'static str {
        "Commit trail"
    }

    fn description() -> &'static str {
        "A branch's commits on one trail: who wrote what, kinds of change, folded merges."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for CommitTrailStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(48.))
            .pb(px(160.))
            .child(div().max_w(px(452.)).child(self.wide.clone()))
            .child(div().w_full().max_w(px(360.)).child(self.narrow.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
