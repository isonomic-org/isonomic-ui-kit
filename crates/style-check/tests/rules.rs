// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each rule finds and leaves alone, and how the allow file and the
//! baseline decide what fails.

use std::{fs, path::PathBuf, process::Command};

use isonomic_ui_style_check::{
    Baseline, Config, Rule, check, parse_baseline, render_baseline, scan_source,
};

fn found(text: &str) -> Vec<(Rule, usize)> {
    let config = Config::default();
    scan_source("x.rs", text, &|rule| config.runs(rule))
        .into_iter()
        .map(|f| (f.rule, f.line))
        .collect()
}

#[test]
fn fixed_colours_are_found_and_theme_colours_are_not() {
    let text = "\
fn a() -> Hsla { rgb(0x111827).into() }
fn b() -> Hsla { rgba(color).into() }
fn c() -> Hsla { gpui::hsla(0., 0., 0., 0.5) }
fn d() -> Hsla { black() }
fn e() -> Hsla { Hsla { h: 0., s: 0., l: 0., a: 1. } }
fn f(cx: &App) -> Hsla { cx.theme().foreground }
fn g(cx: &App) -> Hsla { look::ink::muted(cx) }
fn hsla(h: f32) -> Hsla { todo!() }
// rgb(0xffffff) in a comment
fn h() -> &'static str { \"rgb(0xffffff) in a string\" }
";
    assert_eq!(
        found(text),
        [1, 2, 3, 4, 5].map(|line| (Rule::FixedColour, line))
    );
}

#[test]
fn raw_text_sizes_and_weights_are_found_and_roles_are_not() {
    let text = "\
div().text_size(px(13.)).line_height(px(20.))
div().text_size(metrics::greeting_size())
div().line_height(px(18.))
div().text_size(cx.theme().font_size)
div().text_label().text_sm().line_height(relative(1.2))
div().font_weight(FontWeight::MEDIUM)
div().font_weight(FontWeight::NORMAL)
div().font_weight(weight)
";
    assert_eq!(
        found(text),
        [
            (Rule::RawTextSize, 1),
            (Rule::RawTextSize, 2),
            (Rule::RawTextSize, 3),
            (Rule::RawFontWeight, 6),
        ]
    );
}

#[test]
fn fixed_corners_are_found_and_theme_corners_are_not() {
    let text = "\
div().rounded(px(8.))
div().rounded_tl(px(4.))
div().rounded_md()
div().rounded_full()
div().rounded(cx.theme().radius)
div().rounded(radius + px(2.))
div().rounded_full_style(cx)
div().rounded_none()
div().rounded(RADIUS)
";
    assert_eq!(
        found(text),
        [1, 2, 3, 4].map(|line| (Rule::FixedCorner, line))
    );
}

#[test]
fn a_hint_names_the_role_or_token_for_the_value() {
    let config = Config::default();
    let runs = |rule| config.runs(rule);
    let hint = |text: &str| scan_source("x.rs", text, &runs).remove(0).hint;
    assert!(hint("div().text_size(px(18.))").contains("text_subheading"));
    assert!(hint("div().text_size(px(13.))").contains("text_body"));
    assert!(hint("div().rounded(px(8.))").contains("radius_lg"));
    assert!(hint("div().rounded(px(999.))").contains("rounded_full_style"));
    assert!(hint("div().font_weight(FontWeight::SEMIBOLD)").contains("text_heading"));
    assert!(hint("div().cursor_pointer()").contains(".pressable(enabled)"));
}

#[test]
fn fixed_sizes_are_found_only_when_enabled() {
    let text = "div().gap(px(12.)).w(px(320.))\nconst WIDE: Pixels = px(640.);\n";
    assert!(found(text).is_empty());
    let config = Config::parse("enable fixed-size").unwrap();
    let hits = scan_source("x.rs", text, &|rule| config.runs(rule));
    assert_eq!(hits.len(), 2);
    assert!(
        hits[0].hint.contains("spacing_tokens().md"),
        "{}",
        hits[0].hint
    );
}

#[test]
fn press_handlers_without_a_cursor_are_counted_per_function() {
    let text = "\
fn bad() -> Div {
    div().id(\"a\").on_click(|_, _, _| {})
}
fn good() -> Div {
    div().id(\"b\").pressable(true).hover(|s| s).on_click(|_, _, _| {})
}
fn bare() -> Div {
    div().id(\"c\").pressable(true).on_click(|_, _, _| {})
}
fn control() -> Button {
    Button::new(\"d\").on_click(|_, _, _| {})
}
fn hand() -> Div {
    div().cursor_pointer().hover(|s| s).on_click(|_, _, _| {})
}
";
    let config = Config::default();
    let hits: Vec<_> = scan_source("x.rs", text, &|rule| config.runs(rule))
        .into_iter()
        .map(|f| (f.rule, f.key))
        .collect();
    assert_eq!(
        hits,
        [
            (Rule::PressCursor, "x.rs::bad".to_string()),
            (Rule::PressHover, "x.rs::bare".to_string()),
            (Rule::PointerCursor, "x.rs".to_string()),
        ]
    );
}

#[test]
fn a_trailing_test_module_is_left_out() {
    let text =
        "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() -> Hsla { rgb(0x111827).into() }\n}\n";
    assert!(found(text).is_empty());
}

#[test]
fn a_test_module_declaration_does_not_end_the_file() {
    let text = "\
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = \"x_tests.rs\"]
mod more_tests;
fn a() -> Hsla { rgb(0x111827).into() }
#[cfg(test)]
mod inline {
    fn b() -> Hsla { rgb(0x111827).into() }
    fn c() { let s = \"}\"; let c = '}'; }
}
fn d() -> Hsla { rgb(0x111827).into() }
";
    assert_eq!(found(text), [6, 12].map(|line| (Rule::FixedColour, line)));
}

#[test]
fn colour_literals_over_several_lines_and_named_colours_are_found() {
    let text = "\
fn a() -> Hsla {
    Hsla {
        h: 0.,
        s: 0.,
        l: 0.,
        a: 1.,
    }
}
fn b() -> gpui::Rgba { Style { fill: gpui::Rgba { r: 1., g: 1., b: 1., a: 1. } } }
impl From<Rgba> for Hsla {
    fn from(c: Rgba) -> Hsla { c.into() }
}
impl Hsla {
}
fn c() -> Hsla { red() }
fn d() -> Hsla { transparent_black() }
fn e(c: Hsla) -> Hsla { c.red() }
fn f() -> Rgba { Rgba::try_from(\"#ff0000\").unwrap() }
fn g() -> Rgba { \"#00ff00\".parse::<Rgba>().unwrap() }
fn h(s: &str) -> Rgba { Rgba::try_from(s).unwrap() }
fn i() -> &'static str { \"Rgba { r: 1. }\" }
";
    assert_eq!(
        found(text),
        [2, 9, 15, 16, 18, 19].map(|line| (Rule::FixedColour, line))
    );
}

#[test]
fn strings_and_characters_keep_their_state_over_lines() {
    let text = "\
fn a() -> u8 { b'\"' }
fn b() -> char { '\"' }
fn c() -> Hsla { rgb(0x111827).into() }
fn d() -> &'static str { r#\"a \"quoted\" rgb(0x111827) \"# }
fn e() -> Hsla { rgb(0x111827).into() }
fn f() -> &'static str {
    \"a long message
     with rgb(0x111827) in it\"
}
fn g() -> Hsla { rgb(0x111827).into() }
fn h<'a>(s: &'a str) -> &'a str { s }
/* rgb(0x111827) in a block
   comment */ fn i() -> Hsla { rgb(0x111827).into() }
fn j() -> char { '\\'' }
fn k() -> Hsla { rgb(0x111827).into() }
";
    assert_eq!(
        found(text),
        [3, 5, 10, 13, 15].map(|line| (Rule::FixedColour, line))
    );
}

#[test]
fn arguments_on_the_next_line_are_read() {
    let text = "\
div().rounded(
    px(4.),
)
div().text_size(
    cx.theme().font_size,
)
div()
    .text_size(
        px(13.),
    )
";
    assert_eq!(
        found(text),
        [(Rule::FixedCorner, 1), (Rule::RawTextSize, 8)]
    );
}

#[test]
fn the_allow_file_needs_a_reason_and_a_known_rule() {
    assert!(Config::parse("allow fixed-colour crates/ui/src/logo.rs").is_err());
    assert!(Config::parse("allow no-such-rule x.rs # why").is_err());
    assert!(Config::parse("skip crates/x").is_err());
    let config = Config::parse(
        "skip crates/stories # harness\nallow fixed-colour crates/ui/src/art/ # art\n\
         allow * crates/ui/src/logo.rs # the mark\ndisable pointer-cursor # elsewhere\n",
    )
    .unwrap();
    assert!(config.skips("crates/stories/src/a.rs"));
    assert!(!config.skips("crates/stories2/src/a.rs"));
    assert!(config.allows(Rule::FixedColour, "crates/ui/src/art/a.rs"));
    assert!(!config.allows(Rule::FixedCorner, "crates/ui/src/art/a.rs"));
    assert!(config.allows(Rule::FixedCorner, "crates/ui/src/logo.rs"));
    assert!(!config.runs(Rule::PointerCursor));
    assert!(!config.runs(Rule::FixedSize));
}

#[test]
fn the_baseline_reads_back_what_it_writes() {
    let mut counts = Baseline::new();
    counts.insert((Rule::FixedColour, "crates/a/src/b.rs".into()), 3);
    counts.insert((Rule::PressCursor, "crates/a/src/b.rs::render".into()), 1);
    assert_eq!(parse_baseline(&render_baseline(&counts)).unwrap(), counts);
    assert!(parse_baseline("fixed-colour three x.rs").is_err());
}

/// A small app on disk: two crates, one of them onboarding with a fixed
/// colour, plus tests and build output that must not be read.
fn app(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("style-check-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "crates/shell/src/lib.rs",
        "fn a() { div().rounded(px(8.)); }\n",
    );
    write(
        "crates/ui/src/onboarding.rs",
        "fn page() -> Hsla { rgb(0xffffff).into() }\nfn ink() -> Hsla { rgb(0x111827).into() }\n",
    );
    write(
        "crates/ui/tests/look.rs",
        "fn a() -> Hsla { rgb(0x000000).into() }\n",
    );
    write(
        "target/debug/build/x.rs",
        "fn a() -> Hsla { rgb(0x000000).into() }\n",
    );
    root
}

#[test]
fn every_crate_is_read_and_only_new_findings_fail() {
    let root = app("baseline");
    let config = Config::default();
    let report = check(&root, &config, &Baseline::new()).unwrap();
    let paths: Vec<_> = report.findings.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "crates/shell/src/lib.rs",
            "crates/ui/src/onboarding.rs",
            "crates/ui/src/onboarding.rs"
        ]
    );
    assert!(!report.passes(false));

    // Adopting the check: the baseline holds today's findings.
    let baseline = report.counts();
    assert!(check(&root, &config, &baseline).unwrap().passes(true));

    // One more colour fails, naming the file and the line.
    fs::write(
        root.join("crates/ui/src/onboarding.rs"),
        "fn page() -> Hsla { rgb(0xffffff).into() }\nfn ink() -> Hsla { rgb(0x111827).into() }\n\
         fn line() -> Hsla { rgb(0xe5e7eb).into() }\n",
    )
    .unwrap();
    let report = check(&root, &config, &baseline).unwrap();
    assert!(!report.passes(false));
    let text = report.render(false);
    assert!(text.contains("crates/ui/src/onboarding.rs:3:"), "{text}");
    assert!(text.contains("fix: take colours from the theme"), "{text}");

    // Fixing one passes, and only a strict run asks to lower the count.
    fs::write(
        root.join("crates/ui/src/onboarding.rs"),
        "fn page() -> Hsla { rgb(0xffffff).into() }\n",
    )
    .unwrap();
    let report = check(&root, &config, &baseline).unwrap();
    assert!(report.passes(false));
    assert!(!report.passes(true));

    // An allowed file does not count.
    let config =
        Config::parse("allow fixed-colour crates/ui/src/onboarding.rs # brand art\n").unwrap();
    let report = check(&root, &config, &Baseline::new()).unwrap();
    assert_eq!(report.allowed, 1);
    assert_eq!(report.findings.len(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_command_reads_the_files_at_the_root_and_fails_on_new_findings() {
    let root = app("command");
    let bin = env!("CARGO_BIN_EXE_isonomic-style-check");
    let run = |args: &[&str]| Command::new(bin).arg(&root).args(args).output().unwrap();

    let out = run(&[]);
    assert_eq!(out.status.code(), Some(1));
    let out = run(&["--write-baseline"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(root.join("kit-style-baseline.txt").exists());
    let out = run(&[]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );

    fs::write(
        root.join("crates/shell/src/new.rs"),
        "fn a() { div().text_size(px(18.)); }\n",
    )
    .unwrap();
    let out = run(&["--format", "github"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout.contains(
            "::error file=crates/shell/src/new.rs,line=1,title=kit style%3A raw-text-size::"
        ),
        "{stdout}"
    );
    assert!(stdout.contains("text_subheading"), "{stdout}");

    fs::write(
        root.join("kit-style.txt"),
        "allow raw-text-size crates/shell/src/new.rs\n",
    )
    .unwrap();
    assert_eq!(
        run(&[]).status.code(),
        Some(2),
        "an allow line with no reason is an error"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn annotations_name_files_from_the_repository_root() {
    let root = app("prefix");
    let bin = env!("CARGO_BIN_EXE_isonomic-style-check");
    let out = Command::new(bin)
        .arg(&root)
        .args(["--format", "github", "--path-prefix", "./apps/desk/"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(
            "::error file=apps/desk/crates/shell/src/lib.rs,line=1,title=kit style%3A fixed-corner::"
        ),
        "{stdout}"
    );
    // A comma or a colon in a value would end it early.
    assert!(!stdout.contains("title=kit style:"), "{stdout}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_unreadable_allow_file_or_baseline_is_an_error() {
    let root = app("unreadable");
    let bin = env!("CARGO_BIN_EXE_isonomic-style-check");
    let run = || Command::new(bin).arg(&root).output().unwrap();
    fs::create_dir_all(root.join("kit-style.txt")).unwrap();
    assert_eq!(run().status.code(), Some(2));
    fs::remove_dir_all(root.join("kit-style.txt")).unwrap();
    fs::create_dir_all(root.join("kit-style-baseline.txt")).unwrap();
    assert_eq!(run().status.code(), Some(2));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn writing_the_baseline_for_some_rules_keeps_the_others() {
    let root = app("only");
    let bin = env!("CARGO_BIN_EXE_isonomic-style-check");
    let run = |args: &[&str]| Command::new(bin).arg(&root).args(args).output().unwrap();
    assert_eq!(run(&["--write-baseline"]).status.code(), Some(0));
    let full = fs::read_to_string(root.join("kit-style-baseline.txt")).unwrap();
    assert!(
        full.contains("fixed-corner 1 crates/shell/src/lib.rs"),
        "{full}"
    );
    assert!(
        full.contains("fixed-colour 2 crates/ui/src/onboarding.rs"),
        "{full}"
    );

    assert_eq!(
        run(&["--only", "fixed-colour", "--write-baseline"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        fs::read_to_string(root.join("kit-style-baseline.txt")).unwrap(),
        full
    );

    // A rule the allow file turns off keeps its counts too, and `--only`
    // turns it back on.
    fs::write(
        root.join("kit-style.txt"),
        "disable fixed-corner # checked elsewhere\n",
    )
    .unwrap();
    assert_eq!(run(&["--write-baseline"]).status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(root.join("kit-style-baseline.txt")).unwrap(),
        full
    );
    fs::write(root.join("crates/shell/src/lib.rs"), "fn a() {}\n").unwrap();
    let out = run(&["--only", "fixed-corner", "--strict"]);
    assert_eq!(out.status.code(), Some(1), "the fixed corner is now stale");
    let _ = fs::remove_dir_all(&root);
}
