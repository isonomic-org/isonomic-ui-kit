use super::*;

impl<T, B, V> BarChart<T, B, V>
where
    B: Eq + Hash + Into<SharedString> + 'static,
    V: PlotValue,
{
    #[track_caller]
    pub fn new<I>(data: I) -> Self
    where
        I: IntoIterator<Item = T>,
    {
        Self {
            data: data.into_iter().collect(),
            band: None,
            value: None,
            fill: None,
            fill_gradient: None,
            tick_margin: 1,
            label: None,
            label_color: None,
            label_axis: true,
            value_axis: false,
            value_axis_label_placement: AxisLabelPlacement::default(),
            value_tick_count: 5,
            value_tick_format: None,
            band_count: None,
            band_tick_count: None,
            grid: true,
            grid_dashed: true,
            alignment: BarAlignment::default(),
            corner_radii: Corners::all(px(0.)),
            padding_inner: 0.4,
            padding_outer: 0.2,
            max_band_width: px(MAX_BAND_WIDTH),
            min_length: 0.,
            id: caller_id(),
            accessibility_label: None,
            accessibility_description: None,
            interactive: true,
            appear: ChartAppear::default(),
            name: None,
            tooltip_content: TooltipContent::default(),
            horizontal_gaps: (0., 0.),
            value_label_gap: VALUE_AXIS_GAP,
            hover: None,
        }
    }

    /// Draw the data in again whenever `key` changes, such as the symbol or
    /// period a chart shows.
    ///
    /// Without one the data draws in once, and later data paints in place.
    pub fn appear_key(mut self, key: impl Hash) -> Self {
        self.appear.set_key(key);
        self
    }

    pub fn tick_margin(mut self, tick_margin: usize) -> Self {
        self.tick_margin = tick_margin;
        self
    }

    pub fn label<S>(mut self, label: impl Fn(&T) -> S + 'static) -> Self
    where
        S: Into<SharedString> + 'static,
    {
        self.label = Some(Rc::new(move |t| label(t).into()));
        self
    }

    /// Color each bar's [`label`](Self::label) text, instead of the theme's
    /// foreground for all of them.
    ///
    /// Takes a closure per bar, as [`fill`](Self::fill) does, so a label can
    /// follow its bar's color.
    pub fn label_color<H>(mut self, color: impl Fn(&T) -> H + 'static) -> Self
    where
        H: Into<Hsla> + 'static,
    {
        self.label_color = Some(Rc::new(move |t| color(t).into()));
        self
    }

    /// Show or hide the band-axis line and labels.
    ///
    /// Default is true.
    pub fn label_axis(mut self, label_axis: bool) -> Self {
        self.label_axis = label_axis;
        self
    }

    /// Set how many ticks the value axis carries, evenly spaced from the
    /// baseline to the far edge with both ends included, which drives both the
    /// grid lines and the value-axis tick labels.
    ///
    /// Unlike [`Self::tick_margin`], a stride over the band axis categories,
    /// this counts the ticks themselves. Values below 2 are raised to 2.
    ///
    /// Default is 5.
    pub fn value_tick_count(mut self, count: usize) -> Self {
        self.value_tick_count = count.max(2);
        self
    }

    /// Set the text of each value-axis tick label from the value at its tick.
    ///
    /// Default is whole numbers bare and the rest to one decimal.
    pub fn value_tick_format<S>(mut self, format: impl Fn(f64) -> S + 'static) -> Self
    where
        S: Into<SharedString> + 'static,
    {
        self.value_tick_format = Some(Rc::new(move |value| format(value).into()));
        self
    }

    /// Label `count` of the bands, spread evenly from the first to the last,
    /// instead of every `tick_margin`-th.
    ///
    /// With [`Self::band_count`] set, the labels spread over all the bands, so
    /// they keep their places as the data grows; one that falls on an empty band
    /// is not drawn yet.
    pub fn band_tick_count(mut self, count: usize) -> Self {
        self.band_tick_count = Some(count);
        self
    }

    /// Keep every bar at most `width` wide, so a few bars across a wide chart
    /// stay narrow instead of filling their bands.
    ///
    /// Default is 30px.
    pub fn max_band_width(mut self, width: impl Into<Pixels>) -> Self {
        self.max_band_width = width.into();
        self
    }

    /// Offset added to every band-scale tick.
    ///
    /// [`ScaleBand`] ignores the start of its range, so vertical bars are shifted
    /// by hand to clear the value-axis labels on their left. Horizontal bars put
    /// those labels below the plot, past the end of the band axis, so they need no
    /// shift.
    pub(super) fn band_offset(&self) -> f32 {
        if self.alignment.is_horizontal() {
            0.
        } else {
            self.value_axis_gap()
        }
    }

    /// The frame `paint` gives datum `d`'s bar, the one `fill` receives.
    pub(super) fn bar_frame(
        &self,
        d: &T,
        band_scale: &ScaleBand<B>,
        bounds: Bounds<Pixels>,
    ) -> Option<Bounds<f32>> {
        let (band_fn, value_fn) = (self.band.as_ref()?, self.value.as_ref()?);
        let (value_scale, baseline, _) = self.value_scale(bounds)?;
        let zero = value_scale.tick(&V::zero()).unwrap_or(baseline);
        let cross = band_scale.tick(&band_fn(d))? + self.band_offset();
        let end = bar_end(
            &value_scale,
            value_fn(d),
            zero,
            self.alignment,
            self.min_length,
        )?;
        let (lo, length) = (end.min(zero), (end - zero).abs());
        let band_width = band_scale.band_width();
        Some(if self.alignment.is_horizontal() {
            Bounds {
                origin: Point::new(lo, cross),
                size: Size::new(length, band_width),
            }
        } else {
            Bounds {
                origin: Point::new(cross, lo),
                size: Size::new(band_width, length),
            }
        })
    }

    /// The data range `fill_gradient` reads, the same for every bar.
    pub(super) fn gradient_range(&self) -> RangeInclusive<f32> {
        let Some(value_fn) = self.value.as_ref() else {
            return 0.0..=0.0;
        };
        let mut lo = 0.0_f32;
        let mut hi = 0.0_f32;
        for v in &self.data {
            if let Some(f) = value_fn(v).to_f32() {
                lo = lo.min(f);
                hi = hi.max(f);
            }
        }
        lo..=hi
    }

    /// The value-axis tick label text, from the domain maximum at the far end
    /// down to the minimum at the baseline, matching the value scale.
    pub(super) fn value_tick_labels(&self) -> Vec<SharedString> {
        let Some(value_fn) = self.value.as_ref() else {
            return vec![];
        };
        // The data plus zero, as `value_scale` spans.
        let (lo, hi) = self.data.iter().fold((0.0_f32, 0.0_f32), |(lo, hi), v| {
            let f = value_fn(v).to_f32().unwrap_or(0.);
            (lo.min(f), hi.max(f))
        });
        let steps = (self.value_tick_count - 1) as f32;
        (0..self.value_tick_count)
            .map(|i| {
                let value = (hi - (hi - lo) * i as f32 / steps) as f64;
                match self.value_tick_format.as_ref() {
                    Some(format) => format(value),
                    None => format_tick(value),
                }
            })
            .collect()
    }

    /// Label gaps `(band_side, value_end_side)` reserved along the value axis for
    /// horizontal bars, measured from the actual label text. Measured once per frame
    /// in `prepaint` and kept in `horizontal_gaps`, so `paint` and the tooltip share
    /// one measurement and the crosshair lines up with the bar region.
    pub(super) fn measure_horizontal_gaps(&self, window: &mut Window) -> (f32, f32) {
        let Some(band_fn) = self.band.as_ref() else {
            return (0., 0.);
        };
        let font_size = px(TEXT_SIZE);
        let band_gap = if self.label_axis {
            self.data
                .iter()
                .map(|v| {
                    let s: SharedString = band_fn(v).into();
                    measure_text_width(&s, font_size, window)
                })
                .fold(0f32, f32::max)
                + TEXT_GAP * 2.
        } else {
            0.
        };
        let value_end_gap = if let Some(label_fn) = self.label.as_ref() {
            self.data
                .iter()
                .map(|v| measure_text_width(&label_fn(v), font_size, window))
                .fold(0f32, f32::max)
                + TEXT_GAP * 2.
        } else {
            TEXT_GAP * 4.
        };
        (band_gap, value_end_gap)
    }

    /// Whether the cursor is over a bar's row or column rather than the axis labels.
    pub(super) fn is_over_bars(&self, position: Point<Pixels>, bounds: Bounds<Pixels>) -> bool {
        let (start, length) = self.value_extent(bounds);
        if self.alignment.is_horizontal() {
            let value_labels_top = bounds.size.height.as_f32() - VALUE_AXIS_GAP;
            (start..=start + length).contains(&position.x.as_f32())
                && !(self.value_axis_gap() > 0. && position.y.as_f32() > value_labels_top)
        } else {
            (start..=start + length).contains(&position.y.as_f32())
                && position.x.as_f32() >= self.band_offset()
        }
    }
}

impl<T, B, V> IntoElement for BarChart<T, B, V>
where
    T: 'static,
    B: Eq + Hash + Into<SharedString> + 'static,
    V: PlotValue,
{
    type Element = AnyElement;

    fn into_element(mut self) -> Self::Element {
        let id = crate::chart::wrapper_id(&mut self.id);
        let label = self.accessibility_label.clone();
        let description = self.accessibility_description.clone();
        accessible_chart(self, id, label, description)
    }
}
