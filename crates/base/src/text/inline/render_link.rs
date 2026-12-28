use super::*;

impl Inline {
    /// Preserve the shared inline-flow baseline through GPUI's element-bound snapping.
    pub(in super::super) fn paint_origin(mut self, origin: Point<Pixels>) -> Self {
        self.paint_origin = Some(origin);
        self
    }

    pub(super) fn prepaint_link_tooltip(
        &mut self,
        hitbox: &Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(view) = GlobalState::global(cx).text_view_state() else {
            return;
        };
        let Some(builder) = view.read(cx).link_tooltip.clone() else {
            return;
        };
        self.link_tooltip = !self.links.is_empty();
        // Hit testing is unavailable during prepaint, as with native GPUI tooltips.
        let position = window.mouse_position();
        if !self.link_tooltip
            || window.last_input_was_keyboard()
            || !hitbox.bounds.contains(&position)
            || !hitbox.content_mask.bounds.contains(&position)
        {
            return;
        }
        let Some(link) = Self::link_for_position(&self.aligned_layout(), &self.links, position)
        else {
            return;
        };
        let target = ((state_key(&self.state), hitbox.bounds), link.url.clone());
        if view.read(cx).link_tooltip_target.as_ref() != Some(&target) {
            return;
        }
        let cached = view
            .read(cx)
            .hovered_link_tooltip
            .as_ref()
            .filter(|(url, _)| *url == link.url)
            .map(|(_, tooltip)| tooltip.clone());
        let tooltip = match cached {
            Some(tooltip) => tooltip,
            None => {
                let tooltip = builder(&link.url, window, cx);
                view.update(cx, |state, _| {
                    state.hovered_link_tooltip = Some((link.url.clone(), tooltip.clone()));
                });
                tooltip
            }
        };
        let bounds = hitbox.bounds.intersect(&hitbox.content_mask.bounds);
        let layout = self.aligned_layout();
        let links = self.links.clone();
        window.set_tooltip(AnyTooltip {
            view: tooltip,
            mouse_position: position,
            check_visible_and_update: Rc::new(move |_, window, _| {
                let position = window.mouse_position();
                !window.last_input_was_keyboard()
                    && bounds.contains(&position)
                    && Self::link_for_position(&layout, &links, position).is_some()
            }),
        });
    }

    /// Paint selected bounds for debug.
    #[allow(unused)]
    pub(super) fn paint_selected_bounds(
        &self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.paint_quad(gpui::PaintQuad {
            bounds,
            background: gpui::hsla(0.58, 0.85, 0.62, 0.01).into(),
            corner_radii: Corners::default(),
            border_color: gpui::transparent_black(),
            border_style: BorderStyle::default(),
            border_widths: gpui::Edges::all(px(0.)),
        });
    }

    /// Paint the run backgrounds (`background`) or the glyphs of the text,
    /// on the rows where they are drawn.
    pub(super) fn paint_text(
        &self,
        text_layout: &TextLayout,
        background: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.rows.is_identity() && window.text_style().text_align == TextAlign::Left {
            // Every row starts at its left edge, where GPUI paints it under
            // a left-aligned style.
            _ = if background {
                text_layout.paint_background(window, cx)
            } else {
                text_layout.paint_foreground(window, cx)
            };
            return;
        }
        let Some((runs, _)) = &self.retained_key else {
            return;
        };
        paint_rows(text_layout, &self.rows, runs, background, window, cx);
    }

    /// Paint each range highlight behind the text of its range.
    pub(super) fn paint_range_highlights(&self, text_layout: &TextLayout, window: &mut Window) {
        let glyphs = glyph_boxes(text_layout, &self.rows);
        let origin = text_layout.bounds().origin;
        let line_height = text_layout.line_height();
        for (range, color) in &self.range_backgrounds {
            for (row, left, right) in range_boxes(&glyphs, range.clone()) {
                window.paint_quad(gpui::fill(
                    Bounds::from_corners(
                        point(origin.x + left, origin.y + line_height * row as f32),
                        point(origin.x + right, origin.y + line_height * (row + 1) as f32),
                    ),
                    *color,
                ));
            }
        }
    }

    /// Paint each host line over the glyphs of its range, on every row the
    /// range covers, placed from that row's font metrics the way GPUI places
    /// a run's own underline and strikethrough.
    pub(super) fn paint_range_lines(&self, text_layout: &TextLayout, window: &mut Window) {
        let glyphs = glyph_boxes(text_layout, &self.rows);
        let origin = text_layout.bounds().origin;
        let line_height = text_layout.line_height();
        let rows = row_metrics(text_layout);
        for (range, line) in &self.range_lines {
            for (row, left, right) in range_boxes(&glyphs, range.clone()) {
                let Some(&(ascent, descent)) = rows.get(row) else {
                    continue;
                };
                let top = origin.y + line_height * row as f32;
                let y = top + line_offset(line.kind, line_height, ascent, descent);
                paint_text_line(window, point(origin.x + left, y), right - left, *line);
            }
        }
    }
}

impl IntoElement for Inline {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}
