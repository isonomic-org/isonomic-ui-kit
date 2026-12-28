use super::*;
use gpui::ParentElement;

use crate::text::{MarkdownExtensions, MarkdownNode, MarkdownPlugin};

fn first_paragraph(block: &BlockNode) -> Option<&Paragraph> {
    match block {
        BlockNode::Paragraph(paragraph)
        | BlockNode::Heading {
            children: paragraph,
            ..
        } => Some(paragraph),
        BlockNode::Root { children, .. }
        | BlockNode::Blockquote { children, .. }
        | BlockNode::List { children, .. }
        | BlockNode::ListItem { children, .. } => children.iter().find_map(first_paragraph),
        _ => None,
    }
}

fn first_code_block(block: &BlockNode) -> Option<&CodeBlock> {
    match block {
        BlockNode::CodeBlock(code) => Some(code),
        BlockNode::Root { children, .. }
        | BlockNode::Blockquote { children, .. }
        | BlockNode::List { children, .. }
        | BlockNode::ListItem { children, .. } => children.iter().find_map(first_code_block),
        _ => None,
    }
}

fn selected_rendered_range(source: &str, selection: Range<usize>) -> Option<Range<usize>> {
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let paragraph = document
        .blocks
        .iter()
        .find_map(first_paragraph)
        .expect("expected paragraph");
    let rendered = paragraph.text();
    let mut state = paragraph.state.lock().unwrap();
    state.set_text(rendered.into());
    state.selection = Some(selection.into());
    drop(state);
    document.selected_source_range()
}

fn select_rendered_range(source: &str, selection: Range<usize>) -> Range<usize> {
    selected_rendered_range(source, selection).expect("source range")
}

fn selected_code_range(source: &str, selection: Range<usize>) -> Option<Range<usize>> {
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let code = document
        .blocks
        .iter()
        .find_map(first_code_block)
        .expect("expected code block");
    code.set_selection(selection);
    document.selected_source_range()
}

fn selected_mdx_rendered_range(source: &str, selection: Range<usize>) -> Option<Range<usize>> {
    let mut cx = NodeContext {
        markdown_extensions: Arc::new(MarkdownExtensions::default().mdx()),
        ..Default::default()
    };
    let document = parse(source, &mut cx).unwrap();
    let paragraph = document
        .blocks
        .iter()
        .find_map(first_paragraph)
        .expect("expected MDX paragraph");
    let rendered = paragraph.text();
    let mut state = paragraph.state.lock().unwrap();
    state.set_text(rendered.into());
    state.selection = Some(selection.into());
    drop(state);
    document.selected_source_range()
}

fn selected_mdx_code(source: &str, selected_text: &str) -> Option<Range<usize>> {
    let mut cx = NodeContext {
        markdown_extensions: Arc::new(MarkdownExtensions::default().mdx()),
        ..Default::default()
    };
    let document = parse(source, &mut cx).unwrap();
    let code = document
        .blocks
        .iter()
        .find_map(first_code_block)
        .expect("expected MDX code block");
    let code_text = code.code();
    let start = code_text.find(selected_text).expect("selected MDX code");
    code.set_selection(start..start + selected_text.len());
    document.selected_source_range()
}

fn task_markers(block: &BlockNode, markers: &mut Vec<Range<usize>>) {
    match block {
        BlockNode::ListItem {
            children,
            task_marker,
            ..
        } => {
            markers.extend(task_marker.map(|span| span.start..span.end));
            children
                .iter()
                .for_each(|child| task_markers(child, markers));
        }
        BlockNode::Root { children, .. }
        | BlockNode::Blockquote { children, .. }
        | BlockNode::List { children, .. } => children
            .iter()
            .for_each(|child| task_markers(child, markers)),
        _ => {}
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Ticker {
    symbol: String,
}

fn parse_ticker_block(node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
    let Node::Paragraph(paragraph) = node else {
        return None;
    };
    let [Node::Text(text)] = paragraph.children.as_slice() else {
        return None;
    };
    let symbol = text.value.strip_prefix('$')?.to_string();
    let node_text = format!("${symbol}");

    Some(
        MarkdownNode::new("ticker", Ticker { symbol })
            .text(node_text)
            .markdown(cx.node_source(node).unwrap_or_default()),
    )
}

struct TickerPlugin {
    name: &'static str,
}

fn bold_runs(paragraph: &Paragraph) -> Vec<String> {
    paragraph
        .children
        .iter()
        .flat_map(|node| {
            node.marks
                .iter()
                .filter(|(_, mark)| mark.bold)
                .map(|(range, _)| node.text[range.clone()].to_string())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn highlight_runs(paragraph: &Paragraph) -> Vec<(String, gpui::Hsla)> {
    paragraph
        .children
        .iter()
        .flat_map(|node| {
            node.marks
                .iter()
                .filter_map(|(range, mark)| {
                    mark.highlight
                        .map(|color| (node.text[range.clone()].to_string(), color))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

mod cases;
mod layout;
mod render;
mod selection;
