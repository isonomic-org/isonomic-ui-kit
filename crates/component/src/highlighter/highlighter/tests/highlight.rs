use super::*;

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_html_style_injects_css_highlights() {
    let html = r#"<style>
.card { color: #336699; }
</style>
"#;

    let rope = Rope::from_str(html);
    let mut highlighter = SyntaxHighlighter::new("html");
    highlighter.update(None, &rope, None);

    let highlights = highlighter.match_styles(0..html.len());

    assert!(
        has_highlight_covering(&highlights, html, "color", "property"),
        "CSS property names inside style elements should be highlighted"
    );
    assert!(
        has_highlight_covering(&highlights, html, "#336699", "string.special"),
        "CSS color values inside style elements should be highlighted"
    );
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_html_script_injects_javascript_highlights() {
    let html = r#"<script>
const answer = 42;
console.log(answer);
</script>
"#;

    let rope = Rope::from_str(html);
    let mut highlighter = SyntaxHighlighter::new("html");
    highlighter.update(None, &rope, None);

    let highlights = highlighter.match_styles(0..html.len());

    assert!(
        has_highlight_covering(&highlights, html, "const", "keyword"),
        "JavaScript keywords inside script elements should be highlighted"
    );
    assert!(
        has_highlight_covering(&highlights, html, "answer", "variable"),
        "JavaScript identifiers inside script elements should be highlighted"
    );
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_kotlin_highlights_string_templates() {
    let kotlin = "fun greet(name: String) = \"hi $name, ${name.length}\"\n";

    let rope = Rope::from_str(kotlin);
    let mut highlighter = SyntaxHighlighter::new("kotlin");
    highlighter.update(None, &rope, None);

    let highlights = highlighter.match_styles(0..kotlin.len());

    assert!(
        has_highlight_covering(&highlights, kotlin, "fun", "keyword"),
        "Kotlin keywords should be highlighted"
    );
    assert!(
        has_highlight_covering(&highlights, kotlin, "$", "punctuation.special"),
        "A string template's `$` should be highlighted"
    );
    assert!(
        has_highlight_covering(&highlights, kotlin, "${", "punctuation.special"),
        "A string template's `${{` should be highlighted"
    );
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_markdown_fenced_code_highlights_blocks_beyond_previous_limit() {
    const FENCE_COUNT: usize = 384;
    const _: () = assert!(FENCE_COUNT <= MAX_NON_COMBINED_INJECTION_PARSES);
    let markdown = (0..FENCE_COUNT)
        .map(|i| format!("```rust\nfn function_{i}() {{}}\n```\n"))
        .collect::<String>();
    let rope = Rope::from_str(&markdown);
    let mut highlighter = SyntaxHighlighter::new("markdown");

    assert!(highlighter.update(None, &rope, None));
    assert_eq!(highlighter.injection_layers.len(), FENCE_COUNT);
    assert!(
        highlighter
            .injection_layers
            .iter()
            .all(|layer| layer.language_name.as_ref() == "rust")
    );

    let highlights = highlighter.match_styles(0..markdown.len());
    assert!(has_highlight_covering(
        &highlights,
        &markdown,
        "function_383",
        "function"
    ));
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_highlight_allow_overlap_property_combines_nested_captures() {
    let markdown = "This has **_bold and italic_** and **bold _with_ italic** text.";
    let rope = Rope::from_str(markdown);
    let mut highlighter = SyntaxHighlighter::new("markdown");
    highlighter.update(None, &rope, None);

    let theme = HighlightTheme::default_dark();
    let styles = highlighter.styles(&(0..markdown.len()), theme.as_ref());
    for text in ["bold and italic", "with"] {
        let start = markdown.find(text).unwrap();
        let end = start + text.len();

        assert!(
            styles.iter().any(|(range, style)| {
                range.start <= start
                    && range.end >= end
                    && style.font_weight == Some(gpui::FontWeight::BOLD)
                    && style.font_style == Some(gpui::FontStyle::Italic)
            }),
            "{text:?} should combine bold and italic styles"
        );
    }

    let highlights = highlighter.match_styles(0..markdown.len());
    let delimiter_start = markdown.find("_with_").unwrap();
    let delimiter_end = delimiter_start + "_".len();

    assert!(
        highlights.iter().any(|item| {
            item.name.as_ref() == "punctuation.delimiter"
                && item.range.start <= delimiter_start
                && item.range.end >= delimiter_end
        }),
        "overlap-enabled captures should not hide nested delimiter highlights"
    );
}
