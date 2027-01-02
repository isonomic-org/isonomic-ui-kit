// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_call_header_reads_tool_summary_and_state() {
    assert_eq!(
        call_name(
            "ledger.search",
            Some("Search March"),
            ToolCallStatus::Success,
            Some("1.4s")
        ),
        "ledger.search, Search March, done in 1.4s"
    );
    assert_eq!(
        call_name("rates.fetch", None, ToolCallStatus::Failed, Some("Failed")),
        "rates.fetch, failed"
    );
    assert_eq!(
        call_name("post", None, ToolCallStatus::Running, None),
        "post, running"
    );
}

#[test]
fn durations_read_in_the_right_unit() {
    assert_eq!(format_duration(Duration::from_millis(380), false), "380ms");
    assert_eq!(format_duration(Duration::from_millis(380), true), "0.3s");
    assert_eq!(format_duration(Duration::ZERO, false), "1ms");
    assert_eq!(
        format_duration(Duration::from_millis(12_340), false),
        "12.3s"
    );
    assert_eq!(format_duration(Duration::from_secs(125), false), "2m 05s");
    assert_eq!(
        format_duration(Duration::from_secs(3 * 3600 + 12 * 60), false),
        "3h 12m"
    );
    assert_eq!(
        format_duration(Duration::from_secs(52 * 3600), false),
        "2d 4h"
    );
}

#[test]
fn json_is_laid_out_one_value_per_line() {
    let pretty = pretty_json(r#"{"query":"vat, 2026","limit":5,"tags":[],"deep":{"a":[1,2]}}"#);
    let expected = [
        "{",
        "  \"query\": \"vat, 2026\",",
        "  \"limit\": 5,",
        "  \"tags\": [],",
        "  \"deep\": {",
        "    \"a\": [",
        "      1,",
        "      2",
        "    ]",
        "  }",
        "}",
    ]
    .join("\n");
    assert_eq!(pretty.as_deref(), Some(expected.as_str()));
}

#[test]
fn text_that_is_not_json_is_left_alone() {
    assert_eq!(pretty_json("3 rows updated"), None);
    assert_eq!(pretty_json("{\"open\": [1, 2"), None);
    assert_eq!(pretty_json("]"), None);
    // Brackets and quotes inside strings do not count.
    assert_eq!(
        pretty_json(r#"["a \"}\" b"]"#).as_deref(),
        Some("[\n  \"a \\\"}\\\" b\"\n]")
    );
}

#[test]
fn a_preview_is_one_compact_line() {
    assert_eq!(
        one_line(r#"{"posted":true,"tags":["a","b"]}"#, 80),
        r#"{"posted": true, "tags": ["a", "b"]}"#
    );
    assert_eq!(one_line("3 rows\n  updated", 80), "3 rows updated");
    assert_eq!(one_line("abcdefghij", 4), "abcd\u{2026}");
}

#[test]
fn a_result_says_how_much_came_back() {
    assert_eq!(
        result_size(r#"{"a":1,"b":{"c":2,"d":3}}"#).as_deref(),
        Some("2 fields")
    );
    assert_eq!(
        result_size(r#"[1,[2,3],"x,y"]"#).as_deref(),
        Some("3 items")
    );
    assert_eq!(result_size("[]").as_deref(), Some("0 items"));
    assert_eq!(result_size(r#"{"only":1}"#).as_deref(), Some("1 field"));
    assert_eq!(result_size("one\ntwo").as_deref(), Some("2 lines"));
    assert_eq!(result_size("0.9214"), None);
}

#[test]
fn folded_arguments_name_their_fields() {
    assert_eq!(
        field_names(r#"{"period":"2026-03","filter":{"status":"x"},"limit":50}"#),
        ["period", "filter", "limit"]
    );
    assert_eq!(field_names(r#"{"say \"hi\"":1}"#), ["say \"hi\""]);
    assert!(field_names("[1, 2]").is_empty());
    assert!(field_names("plain").is_empty());
    assert_eq!(arguments_words(false, 3), "Arguments, 3 fields, collapsed");
    assert_eq!(arguments_words(true, 0), "Arguments, expanded");
}

#[test]
fn a_failed_call_opens_and_closes_by_itself() {
    use ToolCallStatus::{Failed, Running, Success};
    // Failing opens a closed card and remembers that it did.
    assert_eq!(
        after_status_change(Running, Failed, false, false),
        (true, true)
    );
    // The next run closes it again.
    assert_eq!(
        after_status_change(Failed, Running, true, true),
        (false, false)
    );
    // A card someone opened by hand stays open.
    assert_eq!(
        after_status_change(Failed, Running, true, false),
        (true, false)
    );
    assert_eq!(
        after_status_change(Running, Success, false, false),
        (false, false)
    );
}

#[test]
fn a_group_adds_up_only_complete_durations() {
    let second = Some(Duration::from_secs(1));
    assert_eq!(
        total_duration(&[second, second]),
        Some(Duration::from_secs(2))
    );
    assert_eq!(total_duration(&[second, None]), None);
    assert_eq!(total_duration(&[]), None);
    assert_eq!(count_label(1), "Used 1 tool");
    assert_eq!(count_label(3), "Used 3 tools");
}

#[test]
fn a_group_reads_what_its_calls_did() {
    assert_eq!(
        summary_label([Some("Read plans.pdf"), Some("Searched the web")]).as_deref(),
        Some("Read plans.pdf, searched the web")
    );
    // A call that says nothing, too many calls, or none: the count instead.
    assert_eq!(summary_label([Some("Read plans.pdf"), None]), None);
    assert_eq!(
        summary_label([Some("a"), Some("b"), Some("c"), Some("d")]),
        None
    );
    assert_eq!(summary_label([Some("  ")]), None);
    assert_eq!(summary_label(Vec::<Option<&str>>::new()), None);
}

#[test]
fn names_and_acronyms_keep_their_capitals_mid_sentence() {
    assert_eq!(
        summary_label([
            Some("Read plans.pdf"),
            Some("GitHub search"),
            Some("PR opened")
        ])
        .as_deref(),
        Some("Read plans.pdf, GitHub search, PR opened")
    );
    assert_eq!(
        summary_label([Some("Read a file"), Some("Ran Python tests")]).as_deref(),
        Some("Read a file, ran Python tests")
    );
}

#[isonomic_ui::test]
fn a_call_and_its_group_track_running_time_across_retries(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::Render;
    use isonomic_ui::test::{TestQueryExt as _, TestWindowExt as _};

    struct Calls(ToolCallStatus);

    impl Render for Calls {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            v_flex()
                .child(ToolCallCard::new("single", "lookup", self.0))
                .child(
                    ToolCallGroup::new("batch")
                        .label("Checks")
                        .running_label("Checking")
                        .call(ToolCallCard::new("one", "check", self.0)),
                )
        }
    }

    use ToolCallStatus::{Running, Success};
    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (view, cx) = cx.add_window_view(|_, _| Calls(Running));
    cx.update(|window, cx| window.render_frame(cx));
    for (delay, status, single, group) in [
        (500, Running, "lookup, running, 0.5s", "Checking, 0.5s"),
        (1000, Success, "lookup, done in 1.5s", "Checks, 1.5s"),
        // Time spent idle does not count. Only the group keeps the earlier run.
        (2000, Running, "lookup, running, 0.0s", "Checking, 1.5s"),
        (500, Success, "lookup, done in 500ms", "Checks, 2.0s"),
        (500, Success, "lookup, done in 500ms", "Checks, 2.0s"),
    ] {
        cx.executor().advance_clock(Duration::from_millis(delay));
        view.update(cx, |view, cx| {
            view.0 = status;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert!(window.try_find_by_label(single).is_some(), "{single}");
            assert!(window.try_find_by_label(group).is_some(), "{group}");
        });
    }
}

#[isonomic_ui::test]
fn folding_the_group_preserves_each_calls_time(cx: &mut isonomic_ui::TestAppContext) {
    use ToolCallStatus::{Running, Success};
    use isonomic_ui::Render;
    use isonomic_ui::test::{TestQueryExt as _, TestWindowExt as _};

    struct Calls(ToolCallStatus);
    impl Render for Calls {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ToolCallGroup::new("batch")
                .default_open(true)
                .call(ToolCallCard::new("one", "lookup", self.0))
        }
    }

    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (view, cx) = cx.add_window_view(|_, _| Calls(Running));
    let toggle = |window: &mut Window, cx: &mut App| {
        window.click((ElementId::from("batch"), "head"), cx);
        window.render_frame(cx);
    };
    cx.update(|window, cx| window.render_frame(cx));
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.update(toggle);
    cx.executor().advance_clock(Duration::from_millis(1000));
    cx.update(|window, cx| {
        toggle(window, cx);
        window.find_by_label("lookup, running, 1.5s");
        toggle(window, cx);
    });
    // Finish while the card is out of the tree. Time spent idle must
    // neither lengthen this result nor carry into the next run.
    for (delay, status, expected) in [
        (500, Success, None),
        (1000, Success, Some("lookup, done in 2.0s")),
        (500, Running, Some("lookup, running, 0.0s")),
    ] {
        cx.executor().advance_clock(Duration::from_millis(delay));
        view.update(cx, |view, cx| {
            view.0 = status;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            if let Some(expected) = expected {
                toggle(window, cx);
                window.find_by_label(expected);
                toggle(window, cx);
            }
        });
    }
}

#[isonomic_ui::test]
fn tool_headers_choose_the_interface_family_inside_prose(cx: &mut isonomic_ui::TestAppContext) {
    cx.update(isonomic_ui::init);
    cx.update(|cx| {
        isonomic_ui::component::Theme::update(cx, |theme| {
            theme.font_family = "Interface".into();
            theme.serif_font_family = "Prose".into();
            theme.mono_font_family = "Code".into();
        });
        let mut header = style_call_header(Pressable::new("call"), cx);
        assert_eq!(
            header.style().text.font_family.as_deref(),
            Some("Interface")
        );
    });
}

#[isonomic_ui::test]
fn one_summary_spans_the_reply_and_opens_both_calls(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::Render;
    use isonomic_ui::test::{TestQueryExt as _, TestWindowExt as _};

    struct Reply;
    impl Render for Reply {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(408.)).child(
                ToolCallGroup::new("group")
                    .in_reply(true)
                    .duration(Duration::from_secs(6))
                    .call(
                        ToolCallCard::new("read", "read", ToolCallStatus::Success)
                            .summary("Read plans.pdf"),
                    )
                    .call(
                        ToolCallCard::new("search", "search", ToolCallStatus::Success)
                            .summary("Searched the web"),
                    ),
            )
        }
    }

    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_, view) = cx.add_window_view(|_, _| Reply);
    view.update(|window, cx| {
        window.render_frame(cx);
        let label = "Read plans.pdf, searched the web, 6.0s";
        let summary = window.find_by_label(label);
        assert_eq!(summary.bounds().size.width, px(408.));
        assert_eq!(summary.bounds().size.height, px(46.));
        assert_eq!(summary.expanded(), Some(false));
        let head = |id: &'static str| ElementId::from((ElementId::from(id), "head"));
        for id in ["read", "search"] {
            assert!(window.try_find(head(id)).is_none());
        }
        window.click(head("group"), cx);
        window.render_frame(cx);
        assert_eq!(window.find_by_label(label).expanded(), Some(true));
        for id in ["read", "search"] {
            assert!(window.try_find(head(id)).is_some());
        }
    });
}

#[isonomic_ui::test]
fn an_open_group_leaves_eight_pixels_before_the_first_card(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::Render;
    use isonomic_ui::test::{TestQueryExt as _, TestWindowExt as _};

    struct Standalone;
    impl Render for Standalone {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ToolCallGroup::new("tools")
                .label("One check")
                .default_open(true)
                .call(ToolCallCard::new("first", "check", ToolCallStatus::Success))
        }
    }
    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_, view) = cx.add_window_view(|_, _| Standalone);
    let head = view.update(|window, cx| {
        window.render_frame(cx);
        window.find_by_label("One check").bounds()
    });
    assert_eq!(head.size.height, px(36.));
    let card = view.debug_bounds("tool-call-card").expect("first card");
    assert_eq!(card.top() - head.bottom(), px(8.));
}

#[cfg(debug_assertions)]
#[isonomic_ui::test]
fn a_compact_group_fits_its_contents_and_overlaps_its_tiles(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::Render;
    use isonomic_ui::test::{TestQueryExt as _, TestWindowExt as _};

    struct Three;
    impl Render for Three {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(408.)).child(
                ToolCallGroup::new("checks")
                    .label("Checked")
                    .call(ToolCallCard::new("a", "first", ToolCallStatus::Success))
                    .call(ToolCallCard::new("b", "second", ToolCallStatus::Success))
                    .call(ToolCallCard::new("c", "third", ToolCallStatus::Success)),
            )
        }
    }
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Three);
    let head = view.update(|window, cx| {
        window.render_frame(cx);
        window.find_by_label("Checked").bounds()
    });
    let stack = view
        .debug_bounds("tool-call-stack")
        .expect("the tool icons");
    assert!(head.size.width < px(408.));
    assert_eq!(stack.left() - head.left(), px(5.));
    assert_eq!(stack.size.width, px(62.));
    assert_eq!(stack.size.height, px(24.));
    assert_eq!(stack.center().y, head.center().y);
}

#[isonomic_ui::test]
fn reopening_a_group_keeps_its_manual_disclosure(cx: &mut isonomic_ui::TestAppContext) {
    use isonomic_ui::Render;
    use isonomic_ui::test::TestWindowExt as _;
    struct Calls;
    impl Render for Calls {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ToolCallGroup::new("group")
                .default_open(true)
                .call(
                    ToolCallCard::new("manual", "lookup", ToolCallStatus::Success).result("found"),
                )
                .call(ToolCallCard::new("controlled", "poll", ToolCallStatus::Success).open(false))
        }
    }
    cx.update(isonomic_ui::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_, view) = cx.add_window_view(|_, _| Calls);
    view.update(|window, cx| {
        window.render_frame(cx);
        let head = |id: &'static str| ElementId::from((ElementId::from(id), "head"));
        window.click(head("manual"), cx);
        assert_eq!(window.find(head("manual")).expanded(), Some(true));
        window.click(head("group"), cx);
        window.render_frame(cx);
        assert!(window.try_find(head("manual")).is_none());
        window.click(head("group"), cx);
        window.render_frame(cx);
        assert_eq!(window.find(head("manual")).expanded(), Some(true));
        assert_eq!(window.find(head("controlled")).expanded(), Some(false));
    });
}

#[isonomic_ui::test]
fn copy_actions_name_their_section_even_with_a_separate_disclosure(
    cx: &mut isonomic_ui::TestAppContext,
) {
    use isonomic_ui::Render;
    use isonomic_ui::test::TestWindowExt as _;
    struct Open(bool);
    impl Render for Open {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let call = ToolCallCard::new("lookup", "lookup", ToolCallStatus::Success)
                .arguments(r#"{"key":"stock"}"#)
                .result("available")
                .default_open(true);
            if self.0 {
                call.foldable_arguments(true)
            } else {
                call
            }
        }
    }
    cx.update(isonomic_ui::init);
    for disclosure in [false, true] {
        let (_, view) = cx.add_window_view(|_, _| Open(disclosure));
        view.update(|window, cx| {
            window.render_frame(cx);
            for (section, label) in [("arguments", "Copy arguments"), ("result", "Copy result")] {
                let id = ElementId::from((ElementId::from("lookup"), section));
                assert_eq!(window.find((id, "copy")).label(), Some(label));
            }
        });
    }
}
