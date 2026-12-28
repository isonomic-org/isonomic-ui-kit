use super::*;

impl std::fmt::Display for SliderValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SliderValue::Single(value) => write!(f, "{}", value),
            SliderValue::Range(start, end) => write!(f, "{}..{}", start, end),
        }
    }
}

impl From<f32> for SliderValue {
    fn from(value: f32) -> Self {
        SliderValue::Single(value)
    }
}

impl From<(f32, f32)> for SliderValue {
    fn from(value: (f32, f32)) -> Self {
        SliderValue::Range(value.0, value.1)
    }
}

impl From<Range<f32>> for SliderValue {
    fn from(value: Range<f32>) -> Self {
        SliderValue::Range(value.start, value.end)
    }
}

impl Default for SliderValue {
    fn default() -> Self {
        SliderValue::Single(0.)
    }
}

impl SliderState {
    /// Where `value` sits along the track, from 0.0 at the minimum to 1.0 at
    /// the maximum, on the slider's scale. Values outside the range are held
    /// to its ends.
    pub fn fraction_of(&self, value: f32) -> f32 {
        self.value_to_percentage(value.min(self.max).max(self.min))
            .clamp(0.0, 1.0)
    }

    pub(super) fn handle_accessibility_set_value(
        &mut self,
        data: Option<&ActionData>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ActionData::NumericValue(target)) = data else {
            return;
        };
        if !target.is_finite() || !steppable(self.value, self.min, self.max) {
            return;
        }
        let value = thumb_value_at(
            self.value,
            false,
            *target as f32,
            self.min,
            self.max,
            self.step,
        );
        self.commit_thumb_value(value, window, cx);
    }

    /// Emit [`SliderEvent::Release`] if the user was actively interacting
    /// with the slider. Called on mouse-up both inside and outside the slider.
    #[doc(hidden)]
    pub fn handle_release(&mut self, cx: &mut Context<Self>) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        cx.emit(SliderEvent::Release(self.value));
    }
}

impl Slider {
    /// Makes the slider's accessibility node itself focusable with `focus`,
    /// so keyboard focus and assistive technology land on the slider. While
    /// it has focus, the arrow keys move the end thumb a step, Page Up and
    /// Page Down ten steps, and Home and End to the slider's ends.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }
}

impl EventEmitter<SliderEvent> for SliderState {}
