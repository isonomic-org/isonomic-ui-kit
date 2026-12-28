// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::BTreeMap, ops::Range, sync::Arc};

use gpui::SharedString;
use markdown::{
    ParseOptions,
    mdast::{self, Node},
    unist::Point,
};

use crate::text::{
    document::ParsedDocument,
    markdown_ext::MarkdownParseContext,
    node::{
        self, BlockNode, CodeBlock, ImageNode, InlineNode, LinkMark, NodeContext, Paragraph,
        SourceSegment, Span, Table, TableRow, TextMark,
    },
};

/// The HTML tags Markdown text may hold that are drawn: as formatting, as
/// the block they make, or as the words inside them.
const DRAWN_HTML_TAGS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "article",
    "aside",
    "b",
    "blockquote",
    "body",
    "br",
    "center",
    "cite",
    "code",
    "dd",
    "del",
    "details",
    "dfn",
    "dialog",
    "div",
    "dl",
    "dt",
    "em",
    "fieldset",
    "figcaption",
    "figure",
    "font",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "html",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "main",
    "mark",
    "nav",
    "ol",
    "p",
    "pre",
    "q",
    "s",
    "samp",
    "section",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "u",
    "ul",
    "var",
    "wbr",
];

enum InlineGroup<'a> {
    Node(&'a Node),
    Marked(TextMark, &'a [Node]),
}

use helpers::aligned_source_segments;
use helpers::html_shows_as_text;
use helpers::merge_children_with_mark;
pub(crate) use helpers::parse;
use helpers::parse_table_cell;
use helpers::source_segments;
use helpers_2::ast_to_document;
use helpers_2::code_source_segments;
use helpers_2::decoded_entity;
use helpers_2::parse_paragraph;
use helpers_2::push_source_segment;
use helpers_3::ast_to_node;
use helpers_3::new_span;
use helpers_3::take_surface_marker;
use helpers_3::to_mdast_guarded;
use layout::append_inline_html_blocks;
use layout::collapse_white_space;
use layout::inline_groups;
use layout::mapped_inline;
use layout::may_hold_inline_markup;
use layout::parse_inline_children;
use layout::parse_table_row;
use layout::shift_positions;
use layout::source_char_offset;
mod helpers;
mod helpers_2;
mod helpers_3;
mod layout;

#[cfg(test)]
mod tests;
