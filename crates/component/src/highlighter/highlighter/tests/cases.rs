use super::*;

#[test]
fn test_parse_input_bytes_inside_multibyte_char() {
    // Stale trees make tree-sitter read from offsets inside a character;
    // the read callback must return bytes instead of panicking.
    let rope = Rope::from("let s = \"你好\";");
    let start = "let s = \"".len();
    assert_eq!(
        parse_input_bytes(&rope, start + 1),
        &"你好\";".as_bytes()[1..]
    );
    assert_eq!(parse_input_bytes(&rope, rope.len()), b"");
    assert_eq!(parse_input_bytes(&rope, rope.len() + 4), b"");
}

#[test]
fn test_injection_ranges_inside_multibyte_char() {
    // Injection ranges come from a tree that can be stale relative to the
    // text, so they may start or end inside a character.
    let rope = Rope::from("# 你\n*a*");
    let inside = "# ".len() + 1;

    assert!(!markdown_inline_range_has_trigger(
        &rope,
        inside..inside + 1
    ));
    assert!(markdown_inline_range_has_trigger(&rope, inside..rope.len()));
    assert!(markdown_inline_range_has_trigger(
        &rope,
        inside..rope.len() + 4
    ));
    assert!(!markdown_inline_range_has_trigger(
        &rope,
        rope.len() + 1..rope.len() + 4
    ));

    assert_eq!(captured_injection_language(&rope, inside..rope.len()), None);
    assert_eq!(
        captured_injection_language(&rope, "# ".len()..inside + 2),
        Some("你".into())
    );
}

#[test]
fn test_plain_text_never_parses() {
    // "text" has no grammar, the highlighter shouldn't parse.
    let mut highlighter = SyntaxHighlighter::new("text");
    let rope = Rope::from("hello {\"a\": 1}\nworld");
    assert!(highlighter.update(None, &rope, None));
    assert!(highlighter.tree().is_none());
    assert_eq!(highlighter.text().to_string(), rope.to_string());

    let theme = HighlightTheme::default_dark();
    let styles = highlighter.styles(&(0..rope.len()), theme.as_ref());
    assert_eq!(styles, vec![(0..rope.len(), HighlightStyle::default())]);

    // Unregistered languages fall back to plain text.
    let mut highlighter = SyntaxHighlighter::new("no-such-language");
    assert!(highlighter.update(None, &rope, None));
    assert!(highlighter.tree().is_none());
}

/// While a background reparse is pending (sync-parse timeout, or the
/// large-text `edit_tree` path), `styles()` serves ranges from a stale
/// tree. Those must still land on char boundaries of the current text,
/// or text shaping panics on multi-byte characters.
#[cfg(feature = "tree-sitter-languages")]
#[test]
fn test_stale_tree_styles_snap_to_char_boundaries() {
    let mut highlighter = SyntaxHighlighter::new("markdown");
    let old = Rope::from("# hello world\n*emphasis* and `code` here\n");
    assert!(highlighter.update(None, &old, None));
    assert!(highlighter.tree().is_some());

    // Swap the text without reparsing: the tree is now stale and its node
    // offsets point into the middle of the new text's CJK characters.
    let new = Rope::from("# 你好，世界\n你好，*世界* 与 `代码`\n");
    highlighter.edit_tree(None, &new);

    let theme = HighlightTheme::default_dark();
    let styles = highlighter.styles(&(0..new.len()), theme.as_ref());
    assert!(!styles.is_empty());
    for (range, _) in &styles {
        assert!(
            new.is_char_boundary(range.start) && new.is_char_boundary(range.end),
            "style range {range:?} is not on char boundaries of the current text"
        );
    }
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_markdown_fenced_code_injects_captured_language() {
    let markdown = "```rs\nfn first() {}\n```\n\n```rust\nfn second() {}\n```\n";
    let rope = Rope::from_str(markdown);
    let mut highlighter = SyntaxHighlighter::new("markdown");

    assert!(highlighter.update(None, &rope, None));

    let rust_layers = highlighter
        .injection_layers
        .iter()
        .filter(|layer| layer.language_name.as_ref() == "rust")
        .collect::<Vec<_>>();
    assert_eq!(rust_layers.len(), 2);
    assert!(
        Arc::ptr_eq(
            &rust_layers[0].highlight_query,
            &rust_layers[1].highlight_query
        ),
        "fences using the same canonical language should share one highlight query"
    );

    let highlights = highlighter.match_styles(0..markdown.len());
    for function in ["first", "second"] {
        assert!(
            has_highlight_covering(&highlights, markdown, function, "function"),
            "Rust function {function:?} should be highlighted inside its fence"
        );
    }

    let theme = HighlightTheme::default_dark();
    let styles = highlighter.styles(&(0..markdown.len()), theme.as_ref());
    let keyword_start = markdown.find("fn first").unwrap();
    let keyword_color = theme.style("keyword").and_then(|style| style.color);
    assert!(styles.iter().any(|(range, style)| {
        range.start <= keyword_start
            && range.end >= keyword_start + 2
            && style.color == keyword_color
    }));
}

/// Injection layers are edited along with the text and reused as old
/// trees. Every edit must highlight exactly like a from-scratch parse.
#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_incremental_injection_layers_match_fresh_parse() {
    fn point_at(text: &str, offset: usize) -> Point {
        let before = &text[..offset];
        let row = before.matches('\n').count();
        let column = offset - before.rfind('\n').map_or(0, |ix| ix + 1);
        Point::new(row, column)
    }

    let mut source = String::from(
        "# Title\n\nSome *emphasis* and `code`.\n\n```rust\nfn first() {}\n```\n\n\
             More **bold** text.\n\n```html\n<b>x</b>\n```\n",
    );
    let mut highlighter = SyntaxHighlighter::new("markdown");
    assert!(highlighter.update(None, &Rope::from_str(&source), None));

    let theme = HighlightTheme::default_dark();
    for (target, replacement) in [
        // Before every layer, shifting all of them.
        ("# Title", "# Longer title"),
        // Inside a fence.
        ("fn first", "fn renamed_first"),
        // Inside the combined inline text.
        ("*emphasis*", "*more emphasis*"),
        // Adds a new inline range to the combined layer.
        ("text.", "text with `span`."),
        // Inside the last fence, adding a line.
        ("<b>x</b>", "<i>y</i>\n<b>x</b>"),
        // A deletion before every layer.
        ("# Longer title\n\n", ""),
    ] {
        let start = source.find(target).expect("target should exist in source");
        let end = start + target.len();
        let new_source = format!("{}{}{}", &source[..start], replacement, &source[end..]);
        let new_end = start + replacement.len();
        let edit = InputEdit {
            start_byte: start,
            old_end_byte: end,
            new_end_byte: new_end,
            start_position: point_at(&source, start),
            old_end_position: point_at(&source, end),
            new_end_position: point_at(&new_source, new_end),
        };
        source = new_source;

        let rope = Rope::from_str(&source);
        assert!(highlighter.update(Some(edit), &rope, None));
        let mut fresh = SyntaxHighlighter::new("markdown");
        assert!(fresh.update(None, &rope, None));
        assert_eq!(
            highlighter.styles(&(0..rope.len()), theme.as_ref()),
            fresh.styles(&(0..rope.len()), theme.as_ref()),
            "styles differ after replacing {target:?} with {replacement:?}"
        );
    }
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_markdown_unknown_fence_language_does_not_allocate_layer() {
    let markdown = "```not-a-registered-language\nplain content\n```\n";
    let rope = Rope::from_str(markdown);
    let mut highlighter = SyntaxHighlighter::new("markdown");

    assert!(highlighter.update(None, &rope, None));
    assert!(
        highlighter
            .injection_layers
            .iter()
            .all(|layer| { layer.language_name.as_ref() != "not-a-registered-language" })
    );
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_markdown_fenced_code_injection_layers_are_bounded() {
    const FENCE_COUNT: usize = MAX_NON_COMBINED_INJECTION_PARSES + 128;
    // The paragraph trails the fences so the combined match is only reached
    // once the non-combined budget is already exhausted.
    let markdown = format!(
        "{}\nparagraph *inline*\n",
        (0..FENCE_COUNT)
            .map(|i| format!("```rust\nfn function_{i}() {{}}\n```\n"))
            .collect::<String>()
    );
    let rope = Rope::from_str(&markdown);
    let mut highlighter = SyntaxHighlighter::new("markdown");

    assert!(highlighter.update(None, &rope, None));
    assert_eq!(
        highlighter
            .injection_layers
            .iter()
            .filter(|layer| layer.language_name.as_ref() == "rust")
            .count(),
        MAX_NON_COMBINED_INJECTION_PARSES
    );
    assert!(
        highlighter
            .injection_layers
            .iter()
            .any(|layer| layer.language_name.as_ref() == "markdown_inline"),
        "the non-combined budget should not starve combined injection layers"
    );

    let highlights = highlighter.match_styles(0..markdown.len());
    assert!(has_highlight_covering(
        &highlights,
        &markdown,
        "function_0",
        "function"
    ));
    assert!(
        !has_highlight_covering(
            &highlights,
            &markdown,
            &format!("function_{}", FENCE_COUNT - 1),
            "function"
        ),
        "fences past the budget keep host highlighting but get no injected tokens"
    );
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_php_combined_injection_closing_tags() {
    let php_code = r#"<?php
$x = 1;
?>
<html>
<body>
  <h1><?php echo "Hello"; ?></h1>
  <ul>
    <?php foreach ($items as $item): ?>
      <li><?php echo $item; ?></li>
    <?php endforeach; ?>
  </ul>
</body>
</html>
"#;

    let rope = Rope::from_str(php_code);
    let mut highlighter = SyntaxHighlighter::new("php");
    highlighter.update(None, &rope, None);

    let full_range = 0..php_code.len();
    let highlights = highlighter.match_styles(full_range);

    // Verify all closing HTML tags are highlighted
    let closing_tags = ["</h1>", "</li>", "</ul>", "</body>", "</html>"];
    for tag in closing_tags {
        let pos = php_code.find(tag).unwrap();
        let tag_name_start = pos + 2; // after "</"
        let tag_name_end = tag_name_start + tag.len() - 3; // before ">"

        let has_highlight = highlights
            .iter()
            .any(|item| item.range.start <= tag_name_start && item.range.end >= tag_name_end);

        assert!(
            has_highlight,
            "closing tag {} at byte {} should be highlighted",
            tag, pos
        );
    }
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_markdown_inline_injection_layers_are_bounded() {
    let markdown = (0..(MAX_INJECTION_RANGES + 1024))
        .map(|i| format!("paragraph {i} *x*\n\n"))
        .collect::<String>();
    let rope = Rope::from_str(markdown.as_str());
    let mut highlighter = SyntaxHighlighter::new("markdown");

    assert!(highlighter.update(None, &rope, None));
    assert!(
        highlighter.injection_layers.len() <= 1,
        "markdown_inline should be combined instead of one layer per inline node"
    );

    if let Some(layer) = highlighter
        .injection_layers
        .iter()
        .find(|layer| layer.language_name.as_ref() == "markdown_inline")
    {
        assert!(layer.ranges.len() <= MAX_INJECTION_RANGES);
        assert!(injection_ranges_byte_count(&layer.ranges) <= MAX_INJECTION_BYTES);
    }

    let plain_markdown = (0..1024)
        .map(|i| format!("paragraph {i} plain\n\n"))
        .collect::<String>();
    let plain_rope = Rope::from_str(plain_markdown.as_str());
    let mut plain_highlighter = SyntaxHighlighter::new("markdown");

    assert!(plain_highlighter.update(None, &plain_rope, None));
    assert!(
        plain_highlighter
            .injection_layers
            .iter()
            .all(|layer| layer.language_name.as_ref() != "markdown_inline"),
        "plain inline ranges should not create markdown_inline injection layers"
    );
}

#[test]
#[cfg(feature = "tree-sitter-languages")]
fn test_markdown_inline_code_spans_in_list_items() {
    let markdown = "- `one`\n- `two`\n- `three`\n\nLater `four`\n";
    let rope = Rope::from_str(markdown);
    let mut highlighter = SyntaxHighlighter::new("markdown");
    highlighter.update(None, &rope, None);

    let highlights = highlighter.match_styles(0..markdown.len());
    for text in ["one", "two", "three", "four"] {
        assert!(
            has_highlight_covering(&highlights, markdown, text, "text.code.span"),
            "{text:?} should be highlighted as a code span"
        );
    }

    let prose_start = markdown.find("Later").unwrap();
    let prose_end = prose_start + "Later".len();
    assert!(
        !highlights.iter().any(|item| {
            item.name.as_ref() == "text.code.span"
                && item.range.start <= prose_start
                && item.range.end >= prose_end
        }),
        "plain prose after the list should not be highlighted as a code span"
    );
}

#[test]
fn test_unique_styles() {
    let red = color_style(gpui::red());
    let green = color_style(gpui::green());
    let blue = color_style(gpui::blue());
    let clean = HighlightStyle::default();

    assert_unique_styles(
        0..65,
        vec![
            (2..10, clean),
            (2..10, clean),
            (5..11, red),
            (2..6, clean),
            (10..15, green),
            (15..30, clean),
            (29..35, blue),
            (35..40, green),
            (45..60, blue),
        ],
        vec![
            (0..5, clean),
            (5..6, red),
            (6..10, red),
            (10..11, green),
            (11..15, green),
            (15..29, clean),
            (29..30, blue),
            (30..35, blue),
            (35..40, green),
            (40..45, clean),
            (45..60, blue),
            (60..65, clean),
        ],
    );

    assert_unique_styles(
        0..10,
        vec![(2..2, red), (4..6, green)],
        vec![(0..4, clean), (4..6, green), (6..10, clean)],
    );
}
