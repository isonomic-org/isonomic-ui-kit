use super::*;

impl<T, B, V> BarChart<T, B, V>
where
    B: Eq + Hash + Into<SharedString> + 'static,
    V: PlotValue,
{
    /// Name this chart's [`ElementId`], replacing the default taken from the
    /// construction site.
    ///
    /// Pass one where a single construction site renders several of these
    /// charts as siblings: they share the default id, and with it one hover
    /// state and one path cache. The id must be unique among those siblings.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Name this chart for a screen reader, such as "Visitors by month".
    ///
    /// The chart is an image to assistive technology, and is called "Chart"
    /// until it is named. The series name in the tooltip is a different thing.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Say what the chart shows, such as its trend or its highest value, for
    /// a screen reader to read after the name.
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.accessibility_description = Some(description.into());
        self
    }

    /// Turn this chart's interactive layer on or off. On by default.
    ///
    /// The layer is the hitbox under the cursor and what it drives: a crosshair
    /// marks the hovered band, and a tooltip shows its category and value. Turn
    /// it off for a chart that only decorates, or one an element above it wants
    /// the cursor for: without a hitbox it neither answers the mouse nor takes
    /// the hover from what sits over it.
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Draw the data in the first time this chart is painted. On by default.
    ///
    /// The theme sets how long it takes, and the system's reduced-motion
    /// setting skips it. Turn it off for a chart that is painted again and
    /// again as it scrolls in and out of view, such as one in each row of a
    /// long list, where it would draw in every time.
    pub fn appear(mut self, appear: bool) -> Self {
        self.appear.set_enabled(appear);
        self
    }

    /// Set the series name shown in the hover tooltip row (e.g. "Desktop").
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the hover tooltip's title for a datum, instead of its band value.
    pub fn tooltip_title(mut self, title: impl Fn(&T) -> SharedString + 'static) -> Self {
        self.tooltip_content.set_title(title);
        self
    }

    /// Set the text of the tooltip row's value; the raw number by default.
    ///
    /// The closure receives the datum and the value the row reads.
    pub fn tooltip_value(mut self, value: impl Fn(&T, f64) -> SharedString + 'static) -> Self {
        self.tooltip_content.set_value(move |d, _, v| value(d, v));
        self
    }

    /// Color the tooltip row's value, such as green or red by its sign; the
    /// tooltip's text color by default.
    ///
    /// The closure receives the same arguments as
    /// [`tooltip_value`](Self::tooltip_value).
    pub fn tooltip_value_color<H>(mut self, color: impl Fn(&T, f64) -> H + 'static) -> Self
    where
        H: Into<Hsla>,
    {
        self.tooltip_content
            .set_value_color(move |d, _, value| color(d, value));
        self
    }

    /// Draw the tooltip box's content for a datum yourself, in place of the
    /// title and rows, for a layout they cannot express such as a table.
    ///
    /// The highlight band and where the box sits stay the chart's, and
    /// [`tooltip_title`](Self::tooltip_title), [`tooltip_value`](Self::tooltip_value)
    /// and [`tooltip_value_color`](Self::tooltip_value_color) no longer apply.
    pub fn tooltip_content<E>(
        mut self,
        content: impl Fn(&T, &mut Window, &mut App) -> E + 'static,
    ) -> Self
    where
        E: IntoElement,
    {
        self.tooltip_content.set_content(content);
        self
    }

    /// Map each datum to its band-axis value (the categorical/ordinal axis).
    pub fn band(mut self, band: impl Fn(&T) -> B + 'static) -> Self {
        self.band = Some(Rc::new(band));
        self
    }

    /// Map each datum to its numeric value along the value axis.
    pub fn value(mut self, value: impl Fn(&T) -> V + 'static) -> Self {
        self.value = Some(Rc::new(value));
        self
    }

    /// Set a per-datum verbatim fill.
    ///
    /// The closure receives:
    ///
    /// 1. the datum,
    /// 2. the **bar's bounds** in pixel space, expressed relative to the
    ///    chart's origin (i.e. the bar's painted rectangle within the chart),
    /// 3. the **chart's bounds** in pixel space with origin `(0, 0)` and size
    ///    equal to the full chart extent, and
    /// 4. the bar's [`BarAlignment`] (so callers can branch on orientation,
    ///    e.g. flip a gradient angle).
    ///
    /// Both rectangles share the same coordinate system, so callers can
    /// implement arbitrary chart-aware backgrounds — bar-local gradients,
    /// chart-wide gradients, patterns, sampled colormaps, etc. — without any
    /// help from the library.
    ///
    /// Accepts any type convertible to [`Background`]. Setting this clears any
    /// previously set [`BarChart::fill_gradient`].
    pub fn fill<Bg>(
        mut self,
        fill: impl Fn(&T, Bounds<f32>, Bounds<f32>, BarAlignment) -> Bg + 'static,
    ) -> Self
    where
        Bg: Into<Background> + 'static,
    {
        self.fill = Some(Rc::new(move |t, bar_bounds, chart_bounds, alignment| {
            fill(t, bar_bounds, chart_bounds, alignment).into()
        }));
        self.fill_gradient = None;
        self
    }

    /// Set a per-datum auto-oriented linear gradient fill.
    ///
    /// The closure receives the datum, the chart's full data range
    /// (`chart_range`, derived from all data values), and a `chart_to_bar`
    /// remap helper that maps a chart-value coordinate to a bar-local
    /// gradient position (where `0.0` is the bar's base and `1.0` is its tip).
    ///
    /// Use bar-local positions directly for per-bar gradients (every bar
    /// looks the same regardless of its value):
    ///
    /// ```ignore
    /// .fill_gradient(|_, _, _| [
    ///     linear_color_stop(c.opacity(0.3), 0.0),
    ///     linear_color_stop(c, 1.0),
    /// ])
    /// ```
    ///
    /// Or use `chart_to_bar` to position stops at chart-relative values, so
    /// each bar shows the slice of a chart-wide gradient corresponding to
    /// its own `[base, value]` span:
    ///
    /// ```ignore
    /// .fill_gradient(|_, chart_range, chart_to_bar| [
    ///     linear_color_stop(c.opacity(0.3), chart_to_bar(*chart_range.start())),
    ///     linear_color_stop(c,              chart_to_bar(*chart_range.end())),
    /// ])
    /// ```
    ///
    /// Stop positions returned outside `[0, 1]` are clipped to the bar; the
    /// library interpolates colors at the clip points so the on-bar gradient
    /// still matches the chart-wide one.
    ///
    /// The gradient angle is derived from [`BarAlignment`] so stop-0 is at the
    /// base and stop-1 at the tip. Setting this clears any previously set
    /// [`BarChart::fill`].
    pub fn fill_gradient(
        mut self,
        fill: impl Fn(&T, RangeInclusive<f32>, &dyn Fn(f32) -> f32) -> [LinearColorStop; 2] + 'static,
    ) -> Self {
        self.fill_gradient = Some(Rc::new(fill));
        self.fill = None;
        self
    }

    /// Show or hide the value-axis tick labels.
    ///
    /// Placed [`Outside`](AxisLabelPlacement::Outside), the default, the labels
    /// take a gutter along the band axis, left of vertical bars and below
    /// horizontal ones.
    ///
    /// Default is false.
    pub fn value_axis(mut self, value_axis: bool) -> Self {
        self.value_axis = value_axis;
        self
    }

    /// Set where the value-axis tick labels sit: in a gutter beside the bars,
    /// or inside the plot beside their grid lines, which keeps the bars' room.
    ///
    /// Default is [`AxisLabelPlacement::Outside`].
    pub fn value_axis_label_placement(mut self, placement: AxisLabelPlacement) -> Self {
        self.value_axis_label_placement = placement;
        self
    }

    /// Lay the band axis out for `count` bands instead of the data's own
    /// length.
    ///
    /// The data takes the leading bands in order and the rest stay empty, so
    /// each bar keeps its width and place as the data grows. A `count` below
    /// the data's length has no effect.
    pub fn band_count(mut self, count: usize) -> Self {
        self.band_count = Some(count);
        self
    }

    pub fn grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self
    }

    /// Draw the grid dashed or solid.
    ///
    /// Default is true.
    pub fn grid_dashed(mut self, dashed: bool) -> Self {
        self.grid_dashed = dashed;
        self
    }

    /// Set the bar alignment.
    ///
    /// Default is [`BarAlignment::Bottom`].
    pub fn alignment(mut self, alignment: BarAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Set the corner radii applied to every bar rectangle.
    ///
    /// Use [`Corners::all`] for uniform rounding, or construct [`Corners`] manually
    /// to round only specific corners (e.g. just the tip end of each bar).
    pub fn corner_radii(mut self, corner_radii: impl Into<Corners<Pixels>>) -> Self {
        self.corner_radii = corner_radii.into();
        self
    }

    /// Set the gap between neighbouring bars, as a share of each band.
    ///
    /// Default is 0.4.
    pub fn padding_inner(mut self, padding: f32) -> Self {
        self.padding_inner = padding;
        self
    }

    /// Set the gap before the first bar and after the last, as a share of a band.
    ///
    /// Default is 0.2.
    pub fn padding_outer(mut self, padding: f32) -> Self {
        self.padding_outer = padding;
        self
    }

    /// Draw every bar at least `length` pixels long, so a zero or tiny value
    /// still shows a stub instead of disappearing into the baseline.
    ///
    /// The stub grows the way the bar's value would: away from the zero line,
    /// to the negative side for a negative value and to the positive side for
    /// zero. A bar already that long is left alone.
    ///
    /// Default is 0.
    pub fn min_length(mut self, length: f32) -> Self {
        self.min_length = length;
        self
    }

    /// The band scale (matching `paint`): spans the height for horizontal bars, the width
    /// otherwise. Shared by `tooltip_state` and `tooltip`.
    pub(super) fn band_scale(&self, bounds: Bounds<Pixels>) -> Option<ScaleBand<B>> {
        let band_fn = self.band.as_ref()?;
        let band_extent = if self.alignment.is_horizontal() {
            bounds.size.height.as_f32()
        } else {
            bounds.size.width.as_f32()
        };
        // Value-axis labels eat into the band extent at one end; `band_offset`
        // shifts the bands away from that end when it is the leading one.
        let extent = (band_extent - self.value_axis_gap()).max(0.);
        Some(
            ScaleBand::new(self.data.iter().map(|v| band_fn(v)), [0., extent])
                .band_count(self.band_count.unwrap_or(0))
                .max_band_width(self.max_band_width.as_f32())
                .padding_inner(self.padding_inner)
                .padding_outer(self.padding_outer),
        )
    }

    /// The value axis for `bounds`: the scale the bars grow along, and the
    /// pixel positions of its baseline and far edge. `paint` lays the bars out
    /// on it and the tooltip reads the hovered bar's frame from it.
    pub(super) fn value_scale(&self, bounds: Bounds<Pixels>) -> Option<(ScaleLinear<V>, f32, f32)> {
        let value_fn = self.value.as_ref()?;
        let value_dim = if self.alignment.is_horizontal() {
            bounds.size.width.as_f32()
        } else {
            bounds.size.height.as_f32()
        };
        let axis_gap = if self.label_axis { AXIS_GAP } else { 0. };
        // For horizontal charts the band labels (category names) are rendered
        // along the value axis and can be arbitrarily wide, so we measure the
        // actual maximum label width instead of using a fixed constant.
        // Similarly, value labels (numbers) at the bar ends are measured so the
        // scale range is always shrunk by exactly the right amount.
        // Vertical bars keep a line of text clear past the tallest bar when they
        // carry value labels, so the label above it stays inside the chart.
        let far_gap = if self.label.is_some() {
            TEXT_HEIGHT
        } else {
            10.
        };
        let (band_gap, value_end_gap) = if self.alignment.is_horizontal() {
            self.horizontal_gaps
        } else {
            (axis_gap, far_gap)
        };
        // The baseline, and the far edge opposite it.
        let (baseline, far) = match self.alignment {
            BarAlignment::Bottom => (value_dim - axis_gap, far_gap),
            BarAlignment::Top => (axis_gap, value_dim - far_gap),
            BarAlignment::Left => (band_gap, value_dim - value_end_gap),
            BarAlignment::Right => (value_dim - band_gap, value_end_gap),
        };
        let scale = ScaleLinear::new(
            self.data.iter().map(|v| value_fn(v)).chain(Some(V::zero())),
            [baseline, far],
        );
        Some((scale, baseline, far))
    }

    /// The color a tooltip row shows for datum `d`: its bar's, the first stop
    /// of a gradient, or the default fill when `fill` returns a gradient,
    /// whose stops can't be read back. `frame` is the bar's, as `paint` lays it
    /// out.
    pub(super) fn bar_color(
        &self,
        d: &T,
        frame: Bounds<f32>,
        bounds: Bounds<Pixels>,
        cx: &App,
    ) -> Hsla {
        let default = cx.theme().chart_2;
        if let Some(fill) = self.fill_gradient.as_ref() {
            let value = self
                .value
                .as_ref()
                .and_then(|value_fn| value_fn(d).to_f32())
                .unwrap_or(0.);
            let [first, _] = bar_gradient(fill.as_ref(), d, value, self.gradient_range());
            return first.color;
        }
        let Some(fill) = self.fill.as_ref() else {
            return default;
        };
        let chart_bounds = Bounds {
            origin: Point::new(0., 0.),
            size: Size::new(bounds.size.width.as_f32(), bounds.size.height.as_f32()),
        };
        fill(d, frame, chart_bounds, self.alignment)
            .as_solid()
            .unwrap_or(default)
    }

    /// The gutter the value-axis labels take along the band axis: none unless
    /// they are shown outside the plot.
    pub(super) fn value_axis_gap(&self) -> f32 {
        if !self.value_axis || self.value_axis_label_placement != AxisLabelPlacement::Outside {
            0.
        } else if self.alignment.is_horizontal() {
            // Below the plot, where the gap is a line of text tall.
            VALUE_AXIS_GAP
        } else {
            self.value_label_gap
        }
    }

    /// The bands the band axis is laid out for: the data's, or the
    /// [`Self::band_count`] when larger.
    pub(super) fn band_slots(&self) -> usize {
        self.band_count.unwrap_or(0).max(self.data.len())
    }

    /// The extent `(start, length)` of the bars along the value axis, which the
    /// hover is confined to so the axis labels never show a tooltip.
    pub(super) fn value_extent(&self, bounds: Bounds<Pixels>) -> (f32, f32) {
        if self.alignment.is_horizontal() {
            let (band_gap, value_end_gap) = self.horizontal_gaps;
            let length = (bounds.size.width.as_f32() - band_gap - value_end_gap).max(0.);
            let start = if matches!(self.alignment, BarAlignment::Left) {
                band_gap
            } else {
                value_end_gap
            };
            (start, length)
        } else {
            let axis_gap = if self.label_axis { AXIS_GAP } else { 0. };
            let length = bounds.size.height.as_f32() - axis_gap;
            let start = if matches!(self.alignment, BarAlignment::Top) {
                axis_gap
            } else {
                0.
            };
            (start, length)
        }
    }
}
