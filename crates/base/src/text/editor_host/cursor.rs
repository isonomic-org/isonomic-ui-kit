use super::*;

impl LeafGeometry {
    /// The height of a caret: the font's ascent plus descent, not the whole
    /// line box, which includes leading.
    pub fn caret_height(&self) -> Pixels {
        let line_height = self.line_height();
        self.pieces
            .iter()
            .find_map(|piece| match piece {
                Piece::Whole(layout) | Piece::Text { layout, .. } => {
                    let line = layout.lines.first()?;
                    let h = line.unwrapped_layout.ascent + line.unwrapped_layout.descent;
                    (h > Pixels::ZERO).then_some(h)
                }
                Piece::Atom { .. } | Piece::Empty { .. } => None,
            })
            .unwrap_or(line_height * 0.85)
            .min(line_height)
    }

    /// The caret closest to `at`, keeping the visual line that was hit: at a
    /// soft wrap the end of the upper line is [`CaretAffinity::Upstream`].
    /// Pass it to [`Self::position_for_caret`] to round-trip a click.
    pub fn caret_for_position(&self, at: Point<Pixels>) -> Caret {
        if let Some(layout) = self.whole() {
            return whole_caret_at(layout, at);
        }
        // A fragment with right-to-left text answers with the edge it hit.
        if let Some(Piece::Text { start, layout }) = self.hit_piece(at)
            && let Some(caret) = bidi_caret_at(layout, at)
        {
            return Caret {
                index: (start + caret.index).min(self.len()),
                affinity: caret.affinity,
            };
        }
        let index = self.index_for_position(at);
        // The hit ends a piece (the right end of a line in the flow): stay on
        // the line that was hit, not the next piece's.
        let ends_hit_line = self.hit_piece(at).is_some_and(|piece| {
            let range = piece.range();
            range.start < range.end && range.end == index
        });
        if ends_hit_line {
            Caret::upstream(index)
        } else {
            Caret::new(index)
        }
    }

    /// The top of `caret` in window coordinates. Unlike
    /// [`Self::position_for_index`], a caret at a soft wrap lands on the
    /// visual line its affinity names.
    pub fn position_for_caret(&self, caret: Caret) -> Point<Pixels> {
        let index = caret.index;
        if let Some(layout) = self.whole() {
            return whole_position_for_caret(layout, caret).unwrap_or_else(|| self.bounds().origin);
        }
        match caret.affinity {
            CaretAffinity::Downstream => {
                // A caret at the start of a piece belongs to that piece.
                let starts = self
                    .pieces
                    .iter()
                    .find(|p| p.range().start == index && p.range().end > index);
                match starts {
                    Some(piece) => self.position_in_piece(piece, index),
                    None => self.position_for_index(index),
                }
            }
            CaretAffinity::Upstream => {
                let ends = self
                    .pieces
                    .iter()
                    .find(|p| p.range().start < index && p.range().end == index);
                match ends {
                    Some(piece) => self.position_in_piece(piece, index),
                    None => self.position_for_index(index),
                }
            }
        }
    }
}
