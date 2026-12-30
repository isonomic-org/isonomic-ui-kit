// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One gallery page per set of similar components: the members of a set
//! side by side, each under its component name, so they can be compared
//! without going from page to page. Each member is drawn by its own story.
//!
//! The pages add nothing to press: a column's heading is a label, and what
//! can be pressed inside a column belongs to the member's story.

mod sets;

use crate::StoryContainer;
use isonomic_ui::component::{
    ActiveTheme as _, StyledExt as _, dock::PanelControl, h_flex, scroll::ScrollableElement as _,
    v_flex,
};
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use isonomic_ui_extra::common::{panel, shell};
pub(crate) use sets::{DuplicateSet, Member, SETS, Shown, set_for};
use std::sync::LazyLock;

/// What each page says under its name, in the order of [`SETS`].
static DESCRIPTIONS: LazyLock<Vec<String>> = LazyLock::new(|| {
    SETS.iter()
        .map(|set| {
            let names: Vec<_> = set.members.iter().map(|member| member.name).collect();
            format!(
                "Set {} of similar components, side by side: {}. Each member keeps \
                 its own page.",
                set.id,
                names.join(", ")
            )
        })
        .collect()
});

/// What the page of `set` says under its name: its set and its members.
fn description(set: &DuplicateSet) -> &'static str {
    SETS.iter()
        .position(|other| other.klass == set.klass)
        .map_or("", |ix| DESCRIPTIONS[ix].as_str())
}

/// A page has no edge of its own: its columns run to the panel's edges and
/// scroll by themselves.
pub(crate) const PADDINGS: f32 = 0.;

/// Tells the members of a page that its panel became active or stopped
/// being so, as each member's own page tells its story.
fn on_active(view: AnyView, active: bool, window: &mut Window, cx: &mut App) {
    if let Ok(page) = view.downcast::<DuplicateSetPage>() {
        page.update(cx, |page, cx| page.set_active(active, window, cx));
    }
}

/// The narrowest a member's column gets; a row with more members than fit
/// scrolls sideways.
const COLUMN_MIN_WIDTH: f32 = 400.;

/// The narrowest a member's story is laid out. Stories centre rows of a fixed
/// width, which a narrower column would cut at both ends; below this width
/// the column scrolls sideways instead.
const STORY_MIN_WIDTH: f32 = 600.;

/// Whether `klass` is the story type name of a duplicate-set page.
pub(crate) fn is_page(klass: &str) -> bool {
    set_for(klass).is_some()
}

/// A gallery panel for every duplicate set, in the order of [`SETS`].
pub(crate) fn panels(window: &mut Window, cx: &mut App) -> Vec<Entity<StoryContainer>> {
    SETS.iter()
        .map(|set| {
            let page: AnyView = DuplicateSetPage::view(set, cx).into();
            cx.new(|cx| {
                let mut container = StoryContainer::new(window, cx)
                    .story(page, set.klass, cx)
                    .on_active(on_active);
                container.name = set.title.into();
                container.description = description(set).into();
                container.paddings = px(PADDINGS);
                container
            })
        })
        .collect()
}

/// What `StoryState::to_story` needs for the duplicate-set page named
/// `klass`: the same name, words and `on_active` as [`panels`] gives it.
#[allow(clippy::type_complexity)]
pub(crate) fn story_for(
    klass: &str,
    _: &mut Window,
    cx: &mut App,
) -> Option<(
    &'static str,
    &'static str,
    bool,
    Option<PanelControl>,
    AnyView,
    fn(AnyView, bool, &mut Window, &mut App),
)> {
    let set = set_for(klass)?;
    Some((
        set.title,
        description(set),
        true,
        Some(PanelControl::default()),
        DuplicateSetPage::view(set, cx).into(),
        on_active,
    ))
}

/// The page of one duplicate set.
pub(crate) struct DuplicateSetPage {
    set: &'static DuplicateSet,
    /// The members' story views, built the first time the page is drawn so
    /// the gallery does not start every member a second time at launch.
    views: Option<Vec<Option<AnyView>>>,
}

/// The names a test finds the members' columns by; no row has more members.
const COLUMN_SELECTORS: [&str; 8] = [
    "duplicate-column-0",
    "duplicate-column-1",
    "duplicate-column-2",
    "duplicate-column-3",
    "duplicate-column-4",
    "duplicate-column-5",
    "duplicate-column-6",
    "duplicate-column-7",
];

fn column_selector(ix: usize) -> &'static str {
    COLUMN_SELECTORS.get(ix).copied().unwrap_or_default()
}

impl DuplicateSetPage {
    fn view(set: &'static DuplicateSet, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { set, views: None })
    }

    /// The members' story views, one per member in the row's order and none
    /// for a sample, built on the first call.
    fn member_views(&mut self, window: &mut Window, cx: &mut App) -> Vec<Option<AnyView>> {
        let set = self.set;
        self.views
            .get_or_insert_with(|| {
                set.members
                    .iter()
                    .map(|member| match member.shown_by {
                        Shown::Story(story) => Some((story.build)(window, cx)),
                        Shown::Sample(_) => None,
                    })
                    .collect()
            })
            .clone()
    }

    /// Passes the panel's `on_active` to every member's story. A page that
    /// was never shown has no stories yet: going active builds them, and
    /// there is nobody to tell that it stopped.
    fn set_active(&mut self, active: bool, window: &mut Window, cx: &mut App) {
        if !active && self.views.is_none() {
            return;
        }
        let views = self.member_views(window, cx);
        for (member, view) in self.set.members.iter().zip(views) {
            if let (Shown::Story(story), Some(view)) = (member.shown_by, view) {
                (story.on_active)(view, active, window, cx);
            }
        }
    }

    /// The heading of a member's column: its name.
    fn heading(member: &Member, cx: &App) -> impl IntoElement {
        v_flex()
            .flex_shrink_0()
            .gap_1()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_base()
                    .font_semibold()
                    .child(member.name),
            )
    }
}

impl Render for DuplicateSetPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let set = self.set;
        let views = self.member_views(window, cx);

        let last = set.members.len().saturating_sub(1);
        let columns = set
            .members
            .iter()
            .zip(views)
            .enumerate()
            .map(|(ix, (member, view))| {
                let body: AnyElement = match (view, member.shown_by) {
                    (Some(view), _) => view.into_any_element(),
                    (None, Shown::Sample(sample)) => sample(cx),
                    (None, Shown::Story(_)) => div().into_any_element(),
                };
                v_flex()
                    .h_full()
                    .flex_1()
                    .min_w(px(COLUMN_MIN_WIDTH))
                    .when(cfg!(test), |this| {
                        this.debug_selector(|| column_selector(ix).into())
                    })
                    .when(ix < last, |this| {
                        this.border_r_1().border_color(cx.theme().border)
                    })
                    .child(Self::heading(member, cx))
                    .child(
                        div().flex_1().min_h_0().child(
                            div()
                                .id(("duplicate-member", ix))
                                .size_full()
                                .overflow_scrollbar()
                                .child(
                                    div()
                                        .size_full()
                                        .min_w(px(STORY_MIN_WIDTH))
                                        .p_4()
                                        .child(body),
                                ),
                        ),
                    )
            })
            .collect::<Vec<_>>();

        div().size_full().child(
            h_flex()
                .id("duplicate-set")
                .size_full()
                .items_start()
                .overflow_x_scroll()
                .children(columns),
        )
    }
}

/// K28's third member: the `shell` and `panel` surfaces of the extra crate's
/// `common` module, which no story shows by themselves.
pub(crate) fn shell_sample(cx: &App) -> AnyElement {
    let quiet = cx.theme().muted_foreground;
    shell(cx)
        .child(
            div()
                .px_3()
                .pt_2()
                .pb_3()
                .text_sm()
                .text_color(quiet)
                .child("shell: the outer frame, with a header in its padding"),
        )
        .child(
            panel(cx)
                .p_4()
                .text_sm()
                .child("panel: the content area inside the shell"),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    // The glob also carries GPUI's `test` attribute; keep the built-in one for `#[test]`.
    use super::*;
    use crate::stories::in_app;
    use core::prelude::v1::test;
    use isonomic_ui::VisualTestContext;

    /// Which members of a page have a story view: `None` before the page
    /// built them.
    fn built(page: &Entity<DuplicateSetPage>, cx: &mut VisualTestContext) -> Option<Vec<bool>> {
        page.read_with(cx, |page, _| {
            let views = page.views.as_ref()?;
            Some(views.iter().map(Option::is_some).collect())
        })
    }

    fn with_story(set: &DuplicateSet) -> Vec<bool> {
        set.members
            .iter()
            .map(|member| matches!(member.shown_by, Shown::Story(_)))
            .collect()
    }

    #[test]
    fn every_page_draws_its_members_side_by_side() {
        in_app(|cx| {
            for set in SETS {
                assert!(set.members.len() < COLUMN_SELECTORS.len(), "{}", set.id);
                // As in the gallery, the page is drawn under the kit's root,
                // which the members' stories read.
                let mut page = None;
                let window = cx.add_window(|window, cx| {
                    let view = DuplicateSetPage::view(set, cx);
                    page = Some(view.clone());
                    isonomic_ui::component::Root::new(view, window, cx)
                });
                let page = page.expect("the window was built");
                let cx = &mut VisualTestContext::from_window(window.into(), cx);
                cx.run_until_parked();

                // Drawing the page built one story per member, and none for
                // a member drawn as a sample.
                assert_eq!(built(&page, cx), Some(with_story(set)), "{}", set.id);

                // Every member has a column, each no narrower than the
                // minimum, starting where the one before it ends.
                let columns: Vec<_> = (0..set.members.len())
                    .map(|ix| {
                        cx.debug_bounds(column_selector(ix))
                            .unwrap_or_else(|| panic!("{}: no column {ix}", set.id))
                    })
                    .collect();
                assert!(
                    cx.debug_bounds(column_selector(columns.len())).is_none(),
                    "{}: one column per member",
                    set.id
                );
                for (ix, column) in columns.iter().enumerate() {
                    assert!(
                        column.size.width >= px(COLUMN_MIN_WIDTH),
                        "{}: column {ix} is {:?} wide",
                        set.id,
                        column.size.width
                    );
                    assert!(column.size.height > px(0.), "{}: column {ix}", set.id);
                    assert_eq!(column.top(), columns[0].top(), "{}: column {ix}", set.id);
                    if ix > 0 {
                        assert_eq!(
                            column.left(),
                            columns[ix - 1].right(),
                            "{}: column {ix} sits beside column {}",
                            set.id,
                            ix - 1
                        );
                    }
                }
                cx.update(|window, _| window.remove_window());
                cx.run_until_parked();
            }
        });
    }

    #[test]
    fn only_the_shell_of_k28_is_drawn_as_a_sample() {
        let set = set_for("DuplicatesK28Story").expect("set K28");
        assert_eq!(with_story(set), [true, true, false]);
        assert!(
            SETS.iter()
                .filter(|other| other.id != "K28")
                .all(|other| with_story(other).iter().all(|story| *story)),
            "every other member has a story"
        );
    }

    #[test]
    fn a_restored_page_matches_the_one_in_the_sidebar() {
        in_app(|cx| {
            let (_, cx) = cx.add_window_view(|_, _| isonomic_ui::Empty);
            let listed = cx.update(|window, cx| {
                panels(window, cx)
                    .into_iter()
                    .map(|panel| {
                        let panel = panel.read(cx);
                        (
                            panel.name.clone(),
                            panel.description.clone(),
                            panel.on_active,
                            panel.paddings,
                        )
                    })
                    .collect::<Vec<_>>()
            });
            assert_eq!(listed.len(), SETS.len());

            for (set, (name, description, listed_on_active, paddings)) in SETS.iter().zip(listed) {
                let (title, restored, _, _, view, restored_on_active) = cx
                    .update(|window, cx| story_for(set.klass, window, cx))
                    .expect("a page");
                assert_eq!(title, name.as_ref());
                assert_eq!(restored, description.as_ref());
                assert_eq!(paddings, px(PADDINGS));
                assert!(restored.contains(&format!("Set {} ", set.id)));
                for member in set.members {
                    assert!(restored.contains(member.name), "{}: {restored}", set.id);
                }

                // Both pass the panel's `on_active` on to the members. Going
                // active builds their stories; a page nobody opened stays
                // unbuilt when it is told it is not active.
                assert!(listed_on_active.is_some(), "{}", set.id);
                let page = view.clone().downcast::<DuplicateSetPage>().expect("a page");
                cx.update(|window, cx| restored_on_active(view.clone(), false, window, cx));
                assert_eq!(built(&page, cx), None, "{}", set.id);
                if matches!(set.id, "K1" | "K28" | "E3") {
                    cx.update(|window, cx| restored_on_active(view.clone(), true, window, cx));
                    assert_eq!(built(&page, cx), Some(with_story(set)), "{}", set.id);
                    cx.update(|window, cx| restored_on_active(view, false, window, cx));
                }
            }
            assert!(
                cx.update(|window, cx| story_for("ButtonStory", window, cx))
                    .is_none()
            );
        });
    }
}
