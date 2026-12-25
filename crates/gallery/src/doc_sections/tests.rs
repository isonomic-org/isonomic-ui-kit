// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

// The glob also carries GPUI's `test` attribute; keep the built-in one for `#[test]`.
use super::*;
use core::prelude::v1::test;
use isonomic_ui::component::scroll::ScrollableElement as _;

const SAMPLE: &str = "\
# Stepper

Moves a number up and down.

## Usage

Give it a range.

```sh
# not a heading
stepper --min 0
```

### Details

Stays in its section.

## `Options` and *more* ##

| Name | Default |
|---|---|
| min | 0 |

## Notes

- one
- two
";

#[test]
fn the_documentation_draws_headings_in_sans_text_in_serif_and_code_in_mono() {
    assert_eq!(HEADING_FONT, "IBM Plex Sans");
    assert_eq!(BODY_FONT, "IBM Plex Serif");
    assert_eq!(CODE_FONT, "IBM Plex Mono");
}

#[test]
fn a_document_is_cut_at_its_sections_under_the_title() {
    let document = parse(SAMPLE);

    assert_eq!(
        document.lead.as_ref(),
        "# Stepper\n\nMoves a number up and down."
    );
    let titles: Vec<&str> = document
        .sections
        .iter()
        .map(|section| section.title.as_ref())
        .collect();
    assert_eq!(titles, ["Usage", "Options and more", "Notes"]);
    let usage = &document.sections[0].body;
    assert!(usage.starts_with("Give it a range."));
    assert!(usage.contains("# not a heading"), "a fence keeps its lines");
    assert!(usage.ends_with("Stays in its section."));
    assert_eq!(document.sections[2].body.as_ref(), "- one\n- two");
}

#[test]
fn the_shallowest_headings_cut_when_there_is_no_title() {
    let document = parse("Before.\n\n# One\n\na\n\n## Inside\n\nb\n\n# Two\n\nc\n");
    assert_eq!(document.lead.as_ref(), "Before.");
    assert_eq!(document.sections.len(), 2);
    assert_eq!(document.sections[0].body.as_ref(), "a\n\n## Inside\n\nb");
    assert_eq!(document.sections[1].title.as_ref(), "Two");

    // A lone heading is a section, not a title with nothing under it.
    let document = parse("# Only\n\ntext\n");
    assert!(document.lead.is_empty());
    assert_eq!(document.sections.len(), 1);

    // No heading at all: everything is the lead.
    let document = parse("Just text.\n\n#hashtag and #another\n");
    assert_eq!(
        document.lead.as_ref(),
        "Just text.\n\n#hashtag and #another"
    );
    assert!(document.sections.is_empty());
}

/// `files` as built-in documents: `<panel>.md` documents `<panel>`, a
/// panel of the kit with its demo in the usual place.
fn docs<'a>(files: &[(&'a str, &'a str)]) -> Vec<(&'a str, bool, &'static str, &'a str)> {
    files
        .iter()
        .map(|(file, text)| {
            let panel = file.strip_suffix(".md").expect("a Markdown file");
            (
                panel,
                false,
                "crates/gallery/src/stories/stepper_story.rs",
                *text,
            )
        })
        .collect()
}

#[test]
fn a_panel_without_a_file_or_with_an_empty_one_has_no_document() {
    let docs = docs(&[("stepper.md", SAMPLE), ("blank.md", " \n\n")]);

    assert_eq!(read(&docs, "stepper").map(|d| d.sections.len()), Some(4));
    assert_eq!(read(&docs, "blank"), None);
    assert_eq!(read(&docs, "missing"), None);
    assert_eq!(read(&[], "stepper"), None);
}

#[test]
fn a_document_opens_with_the_lines_that_install_this_library() {
    let docs = docs(&[("stepper.md", SAMPLE)]);
    let document = read(&docs, "stepper").expect("the file is read");
    let install = &document.sections[0];
    assert_eq!(install.title.as_ref(), "Install");
    assert!(
        install
            .body
            .contains(&format!("isonomic-ui = {{ git = \"{REPOSITORY}\" }}"))
    );
    assert!(
        install
            .body
            .contains(&format!("cargo add isonomic-ui --git {REPOSITORY}"))
    );
    assert!(install.body.contains("gpui-pre-macros"));
    assert!(!install.body.contains("isonomic-ui-extra"));
    assert!(install.body.contains(&format!(
        "{REPOSITORY}/blob/main/crates/gallery/src/stories/stepper_story.rs"
    )));

    // A component of the extra crate needs that crate too.
    let body = super::install(true, "crates/gallery/src/stories/extra/usage_meter.rs");
    assert!(body.contains(&format!("cargo add isonomic-ui-extra --git {REPOSITORY}")));
    assert!(body.contains(&format!("isonomic-ui-extra = {{ git = \"{REPOSITORY}\" }}")));

    // So does a screen built from them, and a screen built from the kit
    // alone does not.
    let body = super::install(true, "crates/gallery/src/stories/screens/chat_screen.rs");
    assert!(body.contains("isonomic-ui-extra"));
    let body = super::install(
        false,
        "crates/gallery/src/stories/screens/data_answer_screen.rs",
    );
    assert!(!body.contains("isonomic-ui-extra"));
}

#[test]
fn every_built_in_document_names_a_demo_that_exists() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (panel, extra, story, text) in COMPONENT_DOCS {
        let source = std::fs::read_to_string(root.join(story))
            .unwrap_or_else(|_| panic!("{panel}: {story} is missing"));
        // The extra crate is asked for exactly when the demo uses it.
        assert_eq!(
            *extra,
            story.contains("/stories/extra/") || source.contains("isonomic_ui_extra"),
            "{panel}"
        );
        assert!(read(COMPONENT_DOCS, panel).is_some(), "{panel} is empty");
        assert!(!text.contains("ISONOMIC_COMPONENT_DOCS_DIR"));
    }
}

/// A panel in small: a demo's worth of room, then the documentation, in one
/// scroll area 300 high, in the app's family.
struct Host {
    scroll_handle: ScrollHandle,
    docs: Option<Entity<DocSections>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The app's family, as the window's root sets it.
        div()
            .font_family(cx.theme().font_family.clone())
            .w(px(600.))
            .h(px(300.))
            .child(
                v_flex()
                    .size_full()
                    .overflow_y_scrollbar()
                    .track_scroll(&self.scroll_handle)
                    .child(div().h(px(40.)).flex_none())
                    .children(self.docs.clone()),
            )
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn click(selector: &str, cx: &mut VisualTestContext) {
    let bounds = cx
        .debug_bounds(Box::leak(selector.to_owned().into_boxed_str()))
        .unwrap_or_else(|| panic!("{selector} is drawn"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    draw(cx);
}

/// Opens a window on the documentation of `klass` out of `files`.
fn host<'a>(
    files: &[(&str, &str)],
    klass: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Host>, &'a mut VisualTestContext) {
    let docs = docs(files);
    cx.update(isonomic_ui::init);
    let (host, cx) = cx.add_window_view(|_, cx| {
        let scroll_handle = ScrollHandle::default();
        let docs = DocSections::from_docs(&docs, klass, &scroll_handle, cx);
        Host {
            scroll_handle,
            docs,
        }
    });
    draw(cx);
    (host, cx)
}

/// Three sections, each taller than the window.
fn long_document() -> String {
    let body = "A line of text.\n\n".repeat(30);
    format!("Lead.\n\n## First\n\n{body}## Second\n\n{body}## Third\n\n{body}")
}

#[isonomic_ui::test]
fn a_panel_without_a_file_draws_nothing(cx: &mut TestAppContext) {
    let (host, cx) = host(&[("other.md", SAMPLE)], "StepperStory", cx);

    assert!(host.read_with(cx, |host, _| host.docs.is_none()));
    assert!(cx.debug_bounds("doc-toggle-0").is_none());
}

#[isonomic_ui::test]
fn a_section_closes_and_opens_from_its_heading(cx: &mut TestAppContext) {
    let (host, cx) = host(&[("otp_input.md", SAMPLE)], "OtpInputStory", cx);
    let docs = host.read_with(cx, |host, _| host.docs.clone().expect("the file is read"));

    // Every section starts open, under its own heading.
    assert_eq!(docs.read_with(cx, |docs, _| docs.open.clone()), [true; 4]);
    let heading = cx
        .debug_bounds("doc-toggle-0")
        .expect("the heading is drawn");
    let body = cx.debug_bounds("doc-body-0").expect("the body is drawn");
    assert!(heading.bottom() <= body.top());
    assert!(body.size.height > px(0.));

    click("doc-toggle-0", cx);
    assert_eq!(
        docs.read_with(cx, |docs, _| docs.open.clone()),
        [false, true, true, true]
    );

    click("doc-toggle-0", cx);
    assert_eq!(docs.read_with(cx, |docs, _| docs.open.clone()), [true; 4]);

    // The button at the end of the row closes them all, then opens them all.
    click("doc-all", cx);
    assert_eq!(docs.read_with(cx, |docs, _| docs.open.clone()), [false; 4]);
    click("doc-all", cx);
    assert_eq!(docs.read_with(cx, |docs, _| docs.open.clone()), [true; 4]);
}

#[isonomic_ui::test]
fn a_name_in_the_row_brings_its_section_to_the_top(cx: &mut TestAppContext) {
    let long = long_document();
    let (host, cx) = host(&[("stepper.md", &long)], "StepperStory", cx);
    let (docs, scroll_handle) = host.read_with(cx, |host, _| {
        (
            host.docs.clone().expect("the file is read"),
            host.scroll_handle.clone(),
        )
    });
    assert_eq!(scroll_handle.offset().y, px(0.));
    let view_top = scroll_handle.bounds().top();

    click("doc-jump-2", cx);
    for _ in 0..3 {
        draw(cx);
    }
    let heading = cx
        .debug_bounds("doc-toggle-2")
        .expect("the heading is drawn");
    assert_eq!(heading.top(), view_top + px(JUMP_MARGIN));
    assert!(scroll_handle.offset().y < px(0.));
    assert!(docs.read_with(cx, |docs, _| docs.jump.get().is_none()));

    // A closed section opens when the page jumps to it.
    scroll_handle.set_offset(point(px(0.), px(0.)));
    cx.update(|window, _| window.refresh());
    draw(cx);
    click("doc-all", cx);
    assert_eq!(docs.read_with(cx, |docs, _| docs.open.clone()), [false; 4]);
    click("doc-jump-3", cx);
    assert_eq!(
        docs.read_with(cx, |docs, _| docs.open.clone()),
        [false, false, false, true]
    );
}

#[test]
fn a_fence_closes_only_on_a_run_as_long_as_its_own() {
    let titles = |source: &str| -> Vec<String> {
        parse(source)
            .sections
            .iter()
            .map(|section| section.title.to_string())
            .collect()
    };

    // A shorter run inside a longer fence is code, and so is what follows it.
    let source = "## One\n\n````md\n```\n# inside\n```\n# still inside\n````\n\n## Two\n";
    assert_eq!(titles(source), ["One", "Two"]);

    // A run set in four or more spaces neither closes a fence nor opens one.
    assert_eq!(
        titles("## One\n\n```\n    ```\n# inside\n```\n\n## Two\n"),
        ["One", "Two"]
    );
    assert_eq!(titles("## One\n\n    ```\n\n## Two\n"), ["One", "Two"]);

    // A fence closes on its own character, with nothing after the run.
    assert_eq!(
        titles("## One\n\n~~~\n```\n# inside\n~~~ no\n# inside\n~~~~\n\n## Two\n"),
        ["One", "Two"]
    );

    // Backticks with a backtick after them are text on one line, not a fence.
    assert_eq!(titles("## One\n\n```a``` b\n\n## Two\n"), ["One", "Two"]);
}

#[test]
fn a_heading_keeps_a_hash_that_is_part_of_its_text() {
    assert_eq!(heading("## C#"), Some((2, "C#")));
    assert_eq!(heading("## C# ##"), Some((2, "C#")));
    assert_eq!(heading("## Closed ##"), Some((2, "Closed")));
    assert_eq!(heading("## ##"), Some((2, "")));
    assert_eq!(heading("#"), Some((1, "")));
    assert_eq!(heading("#hashtag"), None);
    assert_eq!(heading("    # code"), None);
}

#[isonomic_ui::test]
fn a_story_without_a_built_in_document_has_none(cx: &mut TestAppContext) {
    cx.update(|cx| {
        assert!(DocSections::for_story("NoSuchStory", &ScrollHandle::default(), cx).is_none());
    });
}

fn clipboard_text(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[isonomic_ui::test]
fn every_code_block_copies_its_own_code(cx: &mut TestAppContext) {
    // Two blocks of the same length and the same characters.
    let source = "## Usage\n\n```rust\na.b()\n```\n\nThen:\n\n```rust\nb.a()\n```\n";
    let (_, cx) = host(&[("stepper.md", source)], "StepperStory", cx);
    // The "Install" part comes first: the page jumps to the blocks.
    click("doc-jump-1", cx);
    for _ in 0..3 {
        draw(cx);
    }

    click("doc-copy-a.b()", cx);
    assert_eq!(clipboard_text(cx).as_deref(), Some("a.b()"));

    // The first button now shows that it copied; the second still copies.
    click("doc-copy-b.a()", cx);
    assert_eq!(clipboard_text(cx).as_deref(), Some("b.a()"));
}

#[isonomic_ui::test]
fn a_jump_that_cannot_reach_the_top_gives_the_page_back(cx: &mut TestAppContext) {
    let body = "A line of text.\n\n".repeat(30);
    let source = format!("## First\n\n{body}## Last\n\nShort.\n");
    let (host, cx) = host(&[("stepper.md", &source)], "StepperStory", cx);
    let (docs, scroll_handle) = host.read_with(cx, |host, _| {
        (
            host.docs.clone().expect("the file is read"),
            host.scroll_handle.clone(),
        )
    });
    let view_top = scroll_handle.bounds().top();

    click("doc-jump-2", cx);
    for _ in 0..(JUMP_STILL_FRAMES + 2) {
        draw(cx);
    }
    // The page is at its end, the heading short of the top, and the jump over.
    let heading = cx
        .debug_bounds("doc-toggle-2")
        .expect("the heading is drawn");
    assert!(heading.top() > view_top + px(JUMP_MARGIN));
    let end = scroll_handle.offset().y;
    assert!(end < px(0.));
    assert!(docs.read_with(cx, |docs, _| docs.jump.get().is_none()));

    // So the page stays where the reader scrolls it next.
    scroll_handle.set_offset(point(px(0.), end + px(100.)));
    cx.update(|window, _| window.refresh());
    draw(cx);
    draw(cx);
    assert_eq!(scroll_handle.offset().y, end + px(100.));
}

#[test]
fn a_jump_ends_once_the_page_stops_moving() {
    let start = Jump {
        section: 0,
        frames: JUMP_FRAMES,
        seen: None,
        still: 0,
    };

    // The heading stays 100 down and the page where it is, as at the end of
    // a page: the jump gives up after a few frames.
    let mut jump = Some(start);
    for _ in 0..JUMP_STILL_FRAMES {
        jump = advance(jump.expect("the jump is under way"), px(100.), px(-40.));
    }
    assert!(jump.is_some());
    assert_eq!(advance(jump.unwrap(), px(100.), px(-40.)), None);

    // A page that keeps moving keeps its jump, until the heading is there.
    let mut jump = Some(start);
    for frame in 0..10u8 {
        let at = px(-10. * f32::from(frame));
        jump = advance(jump.expect("the jump is under way"), px(100.), at);
    }
    assert_eq!(jump.map(|jump| jump.frames), Some(JUMP_FRAMES - 10));
    assert_eq!(advance(jump.unwrap(), px(0.), px(-100.)), None);

    // And no jump outlasts its frames.
    let last = Jump { frames: 0, ..start };
    assert_eq!(advance(last, px(100.), px(-40.)), None);
}

/// A text system that tells the families apart: each family gets its own font
/// id, and every line laid out is kept with the families its runs are in.
#[derive(Default)]
struct FamilyRecorder {
    families: std::sync::Mutex<Vec<String>>,
    lines: std::sync::Mutex<Vec<(String, Vec<String>)>>,
}

impl FamilyRecorder {
    /// The families of every line laid out whose text is `text`.
    fn families_of(&self, text: &str) -> Vec<String> {
        let lines = self.lines.lock().unwrap();
        let mut found: Vec<String> = lines
            .iter()
            .filter(|(line, _)| line.trim() == text)
            .flat_map(|(_, families)| families.iter().cloned())
            .collect();
        found.sort();
        found.dedup();
        found
    }
}

impl PlatformTextSystem for FamilyRecorder {
    fn add_fonts(&self, fonts: Vec<std::borrow::Cow<'static, [u8]>>) -> anyhow::Result<()> {
        NoopTextSystem.add_fonts(fonts)
    }

    fn all_font_names(&self) -> Vec<String> {
        vec![HEADING_FONT.into(), BODY_FONT.into(), CODE_FONT.into()]
    }

    fn font_id(&self, descriptor: &Font) -> anyhow::Result<FontId> {
        let mut families = self.families.lock().unwrap();
        let family = descriptor.family.to_string();
        let ix = match families.iter().position(|known| *known == family) {
            Some(ix) => ix,
            None => {
                families.push(family);
                families.len() - 1
            }
        };
        Ok(FontId(ix))
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        NoopTextSystem.font_metrics(font_id)
    }

    fn typographic_bounds(
        &self,
        font_id: FontId,
        glyph_id: GlyphId,
    ) -> anyhow::Result<Bounds<f32>> {
        NoopTextSystem.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> anyhow::Result<Size<f32>> {
        NoopTextSystem.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        NoopTextSystem.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(
        &self,
        params: &RenderGlyphParams,
    ) -> anyhow::Result<Bounds<DevicePixels>> {
        NoopTextSystem.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> anyhow::Result<(Size<DevicePixels>, Vec<u8>)> {
        NoopTextSystem.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let families = self.families.lock().unwrap();
        let used = runs
            .iter()
            .filter_map(|run| families.get(run.font_id.0).cloned())
            .collect();
        drop(families);
        self.lines.lock().unwrap().push((text.to_string(), used));
        NoopTextSystem.layout_line(text, font_size, runs)
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        NoopTextSystem.recommended_rendering_mode(font_id, font_size)
    }
}

#[test]
fn the_text_is_drawn_in_the_serif_and_headings_code_and_the_row_are_not() {
    let recorder = std::sync::Arc::new(FamilyRecorder::default());
    let app_font = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn({
            let recorder = recorder.clone();
            move || {
                let mut app =
                    TestAppContext::build_with_text_system(TestDispatcher::new(0), None, recorder);
                let (_, cx) = host(&[("otp_input.md", SAMPLE)], "OtpInputStory", &mut app);
                draw(cx);
                let app_font = cx.update(|_, cx| cx.theme().font_family.to_string());
                // Quit through the app's own context: quitting frees the
                // window's context, so it cannot be the one that quits.
                app.quit();
                app_font
            }
        })
        .expect("the test thread starts")
        .join()
        .expect("the documentation draws");

    // The row that lists the parts keeps the app's own family.
    assert_ne!(app_font, BODY_FONT);
    assert_eq!(
        recorder.families_of("On this page"),
        std::slice::from_ref(&app_font)
    );
    for body in [
        "Moves a number up and down.",
        "Give it a range.",
        "Stays in its section.",
    ] {
        assert_eq!(recorder.families_of(body), [BODY_FONT], "{body:?}");
    }
    // The document's title and a heading inside a part's Markdown.
    for heading in ["Stepper", "Details"] {
        assert_eq!(recorder.families_of(heading), [HEADING_FONT], "{heading:?}");
    }
    // A part's name is both the heading that opens and closes it and a
    // button in the row.
    let mut title_and_row = vec![HEADING_FONT.to_string(), app_font];
    title_and_row.sort();
    title_and_row.dedup();
    for title in ["Usage", "Notes"] {
        assert_eq!(recorder.families_of(title), title_and_row, "{title:?}");
    }
    assert_eq!(recorder.families_of("stepper --min 0"), [CODE_FONT]);
}
