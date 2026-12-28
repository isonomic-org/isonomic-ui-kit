use super::*;

/// Total row width for code of `width` in the current mode.
pub(super) fn code_width(
    width: Pixels,
    gutter_width: Pixels,
    lane_width: Pixels,
    rem: Pixels,
    mode: DiffMode,
) -> Pixels {
    if mode == DiffMode::Split {
        (width + gutter_width + lane_width + rem * 2.) * 2.
    } else {
        width + gutter_width * 2. + lane_width + rem * 2.
    }
}

/// Estimates content width from the lines widest in display cells, then
/// shapes those candidates with the code font for resolved geometry.
#[allow(clippy::too_many_arguments)]
pub(super) fn measure_code_width(
    files: &[DiffFile],
    font_size: Pixels,
    family: &SharedString,
    gutter_width: Pixels,
    lane_width: Pixels,
    mode: DiffMode,
    window: &mut Window,
    cx: &App,
) -> Pixels {
    // Glyph widths vary within a font, so shape several candidates rather
    // than trusting the single widest by cell count.
    const CANDIDATES: usize = 8;
    let mut candidates: Vec<(usize, &SharedString)> = Vec::with_capacity(CANDIDATES + 1);
    for file in files {
        for side in [DiffSide::Original, DiffSide::Modified] {
            for line in file.lines(side) {
                let cells = unicode_width::UnicodeWidthStr::width(line.display().as_str());
                if candidates.len() == CANDIDATES
                    && candidates
                        .last()
                        .is_some_and(|(widest, _)| *widest >= cells)
                {
                    continue;
                }
                let ix = candidates.partition_point(|(widest, _)| *widest >= cells);
                candidates.insert(ix, (cells, line.display()));
                candidates.truncate(CANDIDATES);
            }
        }
    }
    let font = gpui::Font {
        family: family.clone(),
        ..Default::default()
    };
    let width = candidates
        .into_iter()
        .map(|(_, text)| {
            window
                .text_system()
                .shape_line(
                    text.clone(),
                    font_size,
                    &[TextRun {
                        len: text.len(),
                        font: font.clone(),
                        color: cx.theme().foreground,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    }],
                    None,
                )
                .width
        })
        .fold(px(0.), Pixels::max);
    code_width(width, gutter_width, lane_width, window.rem_size(), mode)
}

/// Syntax colors with inline-change and selection emphasis layered over them.
#[allow(clippy::too_many_arguments)]
pub(super) fn line_highlights(
    file: usize,
    side: DiffSide,
    ix: usize,
    changed: bool,
    selected: bool,
    status: Hsla,
    code: &CodePresentation,
    cx: &App,
) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    let line = &code.files[file].lines(side)[ix];
    let presentation = code.presentations.get(file).and_then(Option::as_ref);
    let mut highlights = match presentation {
        Some(presentation) if code.syntax_highlight => {
            presentation.syntax_highlights(line, side, ix, cx.theme().highlight_theme.as_ref())
        }
        _ => Vec::new(),
    };
    if changed && let Some(presentation) = presentation {
        highlights.extend(presentation.inline_changes(line, side, ix).map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(status.opacity(0.3)),
                    ..Default::default()
                },
            )
        }));
    }
    if selected {
        highlights.push((
            0..line.display().len(),
            HighlightStyle {
                background_color: Some(cx.theme().selection),
                ..Default::default()
            },
        ));
    }
    highlights
}

#[allow(clippy::too_many_arguments)]
pub(super) fn code_line(
    file: usize,
    side: DiffSide,
    ix: usize,
    changed: bool,
    code: Rc<CodePresentation>,
    gutters: [Option<(DiffSide, Option<usize>)>; 2],
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let document = &code.files[file];
    let line = &document.lines(side)[ix];
    let conflict_part = (document.status() == DiffFileStatus::Conflicted && changed)
        .then(|| {
            document
                .conflicts()
                .iter()
                .find(|conflict| conflict.source_lines().contains(&ix))
                .and_then(|conflict| conflict.part_of(ix))
        })
        .flatten();
    let status = if conflict_part.is_some() {
        conflict_tint(conflict_part, cx)
    } else if side == DiffSide::Original {
        cx.theme().danger
    } else {
        cx.theme().success
    };
    let selected = code.is_selected(file, side, ix)
        || (code.mode == DiffMode::Unified
            && !changed
            && gutters
                .iter()
                .flatten()
                .any(|(side, ix)| ix.is_some_and(|ix| code.is_selected(file, *side, ix))));
    let highlights = line_highlights(file, side, ix, changed, selected, status, &code, cx);
    // An unchanged Unified row shows one source line for both sides; follow
    // the side a text selection started on so its offsets stay consistent.
    let (text_side, text_ix) = if code.mode == DiffMode::Unified
        && !changed
        && let Some((selected_file, selected_side, _)) =
            selection::selected_source_range(&code.selection, cx)
        && selected_file == file
        && selected_side != side
        && let Some(other_ix) = line.counterpart()
    {
        (selected_side, other_ix)
    } else {
        (side, ix)
    };
    let position = code.position(file, text_side, text_ix);
    let source_line = &document.lines(text_side)[text_ix];
    // Wrapped text must be one run to break across the column; unwrapped
    // long lines stay chunked to bound shaping and selection projection.
    let ranges: Vec<_> = if code.soft_wrap {
        vec![0..source_line.display().len()]
    } else {
        source_line.chunk_ranges().collect()
    };
    let split_offset = code
        .split_offset
        .filter(|_| code.mode == DiffMode::Split && !document.is_single_column());
    // A block container gives wrapped text a definite width to break at.
    let text = div()
        .map(|this| {
            if code.soft_wrap {
                this.w_full()
            } else {
                this.flex().flex_row().flex_shrink_0()
            }
        })
        .children(ranges.into_iter().enumerate().map(|(chunk_ix, range)| {
            CodeText::new(
                ("code", chunk_ix).into(),
                document.clone(),
                file,
                text_side,
                text_ix,
                range,
                highlights.clone(),
                code.selection.clone(),
                code.geometry.clone(),
            )
        }));
    let gutters_width = if code.line_number {
        code.gutter_width * gutters.iter().flatten().count() as f32
    } else {
        px(0.)
    };
    let indicator = match code.change_indicator {
        DiffChangeIndicator::Signs => div()
            .w_4()
            .flex_shrink_0()
            .text_color(if changed {
                status
            } else {
                cx.theme().muted_foreground
            })
            .child(match (changed && conflict_part.is_none(), side) {
                (false, _) => " ",
                (true, DiffSide::Original) => "−",
                (true, DiffSide::Modified) => "+",
            }),
        DiffChangeIndicator::Bars => div().w_4().h_full().flex_shrink_0().when(changed, |this| {
            this.child(div().w(px(3.)).h_full().bg(status))
        }),
        DiffChangeIndicator::None => div().w_2().flex_shrink_0(),
    };
    let hover_line = matches!(
        code.hover_highlight,
        DiffHoverHighlight::Line | DiffHoverHighlight::Both
    );
    let add_button = add_annotation_button(
        file,
        side,
        ix,
        gutters_width + code.lane_width + code.rem / 2.,
        &code,
        cx,
    );
    // Unified rows of unchanged lines carry both sides; either may be targeted.
    let positions: Vec<_> = gutters
        .iter()
        .flatten()
        .filter_map(|(side, ix)| ix.map(|ix| code.position(file, *side, ix)))
        .collect();
    let decoration = positions
        .iter()
        .find_map(|position| code.decorations.at(position))
        .filter(|_| !selected)
        .map(|decoration| {
            decoration
                .background()
                .unwrap_or_else(|| cx.theme().warning.opacity(0.2))
        });
    let marker_lane = code.gutter_marker_content.clone().map(|render| {
        let marker = positions
            .iter()
            .find_map(|position| code.gutter_markers.at(position));
        div()
            .id("marker-lane")
            .flex_shrink_0()
            .size(code.row_height)
            .flex()
            .items_center()
            .justify_center()
            // Keep presses on a marker from starting a text or line selection.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when_some(marker, |this, marker| {
                this.child(render(marker, window, cx))
            })
    });
    let source = div()
        .id("source")
        .test_support()
        .map(|this| {
            if code.soft_wrap {
                this.flex_1().min_w_0()
            } else {
                this.flex_shrink_0()
            }
        })
        .when_some(split_offset, |this, offset| this.relative().left(-offset))
        .role(gpui::accesskit::Role::Label)
        .aria_label(source_line.text().clone())
        .aria_description(
            t!(
                if changed {
                    if side == DiffSide::Original {
                        "Diff.RemovedLine"
                    } else {
                        "Diff.AddedLine"
                    }
                } else {
                    "Diff.SourceLine"
                },
                side = side_label(text_side),
                line = position.line()
            )
            .to_string(),
        )
        .when_some(code.on_line_click.clone(), |this, handler| {
            let position = position.clone();
            this.on_click(move |event, window, cx| {
                // A drag selects text; only a stationary press is a click.
                if let ClickEvent::Mouse(mouse) = event {
                    let moved = mouse.up.position - mouse.down.position;
                    if moved.x.abs() > px(3.) || moved.y.abs() > px(3.) {
                        return;
                    }
                }
                handler(&position, event, window, cx)
            })
        })
        .child(text);
    h_flex()
        .id("line-row")
        .group("diff-line")
        .relative()
        .w_full()
        .px_2()
        .map(|this| {
            if code.soft_wrap {
                this.min_h(code.row_height)
                    .items_start()
                    .whitespace_normal()
            } else {
                this.h(code.row_height).whitespace_nowrap()
            }
        })
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(code.font_size)
        .line_height(code.row_height)
        .when(changed && code.change_background, |this| {
            this.bg(status.opacity(0.12))
        })
        // An overlay, so the change background shows through a translucent fill.
        .when_some(decoration, |this, background| {
            this.child(div().absolute().inset_0().bg(background))
        })
        .when(selected, |this| this.bg(cx.theme().selection))
        .when(hover_line && !selected, |this| {
            this.hover(|this| this.bg(cx.theme().list_hover))
        })
        .when_some(code.on_line_hover.clone(), |this, handler| {
            let position = position.clone();
            this.on_hover(move |hovered, window, cx| {
                handler(hovered.then_some(&position), window, cx)
            })
        })
        .when(code.line_number, |this| {
            this.children(
                gutters
                    .into_iter()
                    .flatten()
                    .map(|(side, ix)| render_gutter(file, side, ix, &code, cx)),
            )
        })
        .children(marker_lane)
        .child(indicator)
        .map(|this| {
            if split_offset.is_some() {
                this.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .child(source),
                )
            } else {
                this.child(source)
            }
        })
        .children(add_button)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn line_extras(
    file: usize,
    side: DiffSide,
    ix: usize,
    other_ix: Option<usize>,
    changed: bool,
    code: &CodePresentation,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let mut extras = Vec::new();
    let document = &code.files[file];
    let line = &document.lines(side)[ix];
    let ending = &document.source(side)[line.content_end()..line.source().end];
    let ending_only = changed && has_line_ending_change(document, side, ix, other_ix);
    if ending.is_empty() || ending_only {
        let label = if ending.is_empty() {
            t!("Diff.NoNewline").to_string()
        } else {
            format!("\\ {}", if ending == "\r\n" { "CRLF" } else { "LF" })
        };
        extras.push(
            div()
                .h_6()
                .px_3()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label)
                .into_any_element(),
        );
    }
    extras.extend(line_annotations(file, side, ix, code, window, cx));
    extras
}

pub(super) fn line_annotations(
    file: usize,
    side: DiffSide,
    ix: usize,
    code: &CodePresentation,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let position = code.position(file, side, ix);
    let ixs = code
        .annotations
        .lines
        .get(&position)
        .cloned()
        .unwrap_or_default();
    annotation_elements(&ixs, code, window, cx)
}

pub(super) fn has_line_ending_change(
    file: &DiffFile,
    side: DiffSide,
    ix: usize,
    counterpart: Option<usize>,
) -> bool {
    counterpart.is_some_and(|counterpart| {
        let other_side = side.other();
        let line = &file.lines(side)[ix];
        let other = &file.lines(other_side)[counterpart];
        line.text() == other.text()
            && file.source(side)[line.content_end()..line.source().end]
                != file.source(other_side)[other.content_end()..other.source().end]
    })
}
