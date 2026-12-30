use super::*;

impl VoiceStatus {
    /// The status in words.
    pub fn word(self) -> &'static str {
        match self {
            VoiceStatus::Connecting => "Connecting",
            VoiceStatus::Listening => "Listening",
            VoiceStatus::Thinking => "Thinking",
            VoiceStatus::Speaking => "Speaking",
            VoiceStatus::Ended => "Ended",
        }
    }
}

impl VoiceLatency {
    /// The parts in order, with their names.
    pub fn parts(&self) -> [(&'static str, u32); 5] {
        [
            ("Endpoint", self.endpoint),
            ("Transcribe", self.transcribe),
            ("Model", self.model),
            ("Voice", self.voice),
            ("Network", self.network),
        ]
    }

    /// All of it.
    pub fn total(&self) -> u32 {
        self.parts().iter().map(|(_, ms)| ms).sum()
    }
}

impl VoiceTurn {
    /// A turn the person said.
    pub fn person(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, Speaker::Person, text)
    }

    /// A turn the agent said.
    pub fn agent(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self::new(id, Speaker::Agent, text)
    }

    pub(super) fn new(
        id: impl Into<SharedString>,
        speaker: Speaker,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            speaker,
            text: text.into(),
            spoken: None,
            interrupted: false,
            response_ms: None,
            latency: None,
        }
    }

    /// How many of its words have been spoken so far; the rest show faint.
    pub fn spoken(mut self, words: usize) -> Self {
        self.spoken = Some(words);
        self
    }

    /// The person cut in before it ended.
    pub fn interrupted(mut self, interrupted: bool) -> Self {
        self.interrupted = interrupted;
        self
    }

    /// How long the agent took to answer, voice to voice, and where the
    /// time went.
    pub fn response(mut self, latency: VoiceLatency) -> Self {
        self.response_ms = Some(latency.total());
        self.latency = Some(latency);
        self
    }

    /// The turn's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

impl VoiceSetting {
    /// A setting with its id and label.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            checked: None,
        }
    }

    /// A setting that is on or off.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }
}

impl VoiceCallMonitor {
    /// A call with this agent; its pixel mark comes from `agent_id`.
    pub fn new(
        agent_id: impl Into<SharedString>,
        agent_name: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        });
        Self {
            agent_id: agent_id.into(),
            agent_name: agent_name.into(),
            color: None,
            title: None,
            subtitle: None,
            person: "You".into(),
            status: VoiceStatus::Connecting,
            turns: Vec::new(),
            levels: (0., 0.),
            bars: VecDeque::new(),
            ticks: 0,
            last_tick: Instant::now(),
            last_voice: 0,
            pauses: Vec::new(),
            thinking_since: None,
            budget: 800,
            paused: false,
            elapsed_ms: 0,
            settings: Vec::new(),
            hot: None,
            open_pause: None,
            focus: cx.focus_handle(),
            pause_button: cx.focus_handle().tab_stop(true),
            rendered_details: Vec::new(),
            part_focus: (0..5).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            width: Rc::new(std::cell::Cell::new(0.)),
            _tick: tick,
        }
    }

    /// The agent's voice color; blue when unset.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// The card's heading; the agent's name when unset.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// What the call is about.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The person's name.
    pub fn person(mut self, name: impl Into<SharedString>) -> Self {
        self.person = name.into();
        self
    }

    /// Where the call is.
    pub fn status(mut self, status: VoiceStatus) -> Self {
        self.status = status;
        self
    }

    /// The turns so far, oldest first.
    pub fn turns(mut self, turns: Vec<VoiceTurn>) -> Self {
        self.turns = turns;
        self
    }

    /// Voice to voice above this many milliseconds is over budget.
    pub fn budget(mut self, ms: u32) -> Self {
        self.budget = ms.max(1);
        self
    }

    /// Seconds the call has run.
    pub fn elapsed(mut self, seconds: u64) -> Self {
        self.elapsed_ms = seconds * 1000;
        self
    }

    /// A section of the settings menu.
    pub fn settings(mut self, title: Option<&str>, items: Vec<VoiceSetting>) -> Self {
        self.settings
            .push((title.map(|t| SharedString::from(t.to_string())), items));
        self
    }

    /// The last seconds before the card opened, one pair of levels per bar.
    pub fn history(mut self, levels: Vec<(f32, f32)>) -> Self {
        for pair in levels {
            self.push(pair);
        }
        self
    }

    /// Change where the call is.
    pub fn set_status(&mut self, status: VoiceStatus, cx: &mut Context<Self>) {
        if status == self.status {
            return;
        }
        if status == VoiceStatus::Thinking {
            self.thinking_since = Some((Instant::now(), self.ticks));
        }
        if status == VoiceStatus::Speaking
            && let Some(turn) = self
                .turns
                .iter()
                .rev()
                .find(|t| t.speaker == Speaker::Agent)
        {
            self.pauses.push(Pause {
                focus: cx.focus_handle().tab_stop(true),
                from: self.last_voice,
                to: self.ticks,
                turn: turn.id.clone(),
            });
        }
        if status != VoiceStatus::Thinking {
            self.thinking_since = None;
        }
        self.status = status;
        cx.notify();
    }

    /// Replace the turns.
    pub fn set_turns(&mut self, turns: Vec<VoiceTurn>, cx: &mut Context<Self>) {
        self.turns = turns;
        cx.notify();
    }

    /// How loud each side is right now, 0 to 1.
    pub fn set_levels(&mut self, person: f32, agent: f32) {
        self.levels = (person.clamp(0., 1.), agent.clamp(0., 1.));
    }

    /// Whether the call is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// The part of the latency bar that is lit, by hover or focus, if any.
    pub fn hot_part(&self, window: &Window) -> Option<usize> {
        self.hot
            .or_else(|| self.part_focus.iter().position(|h| h.is_focused(window)))
    }

    pub(super) fn push(&mut self, pair: (f32, f32)) {
        self.bars.push_back(pair);
        while self.bars.len() > 400 {
            self.bars.pop_front();
        }
        self.ticks += 1;
        if pair.0 > 0.05 {
            self.last_voice = self.ticks;
        }
        self.pauses
            .retain(|p| p.to + 400 > self.ticks && p.from + 400 > self.ticks);
    }

    pub(super) fn tick(&mut self, cx: &mut Context<Self>) {
        if self.paused || self.status == VoiceStatus::Ended {
            return;
        }
        self.push(self.levels);
        self.last_tick = Instant::now();
        self.elapsed_ms += TICK.as_millis() as u64;
        cx.notify();
    }

    pub(super) fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.paused = !self.paused;
        cx.emit(VoiceEvent::Pause(self.paused));
        cx.notify();
    }

    pub(super) fn agent_color(&self, cx: &App) -> Hsla {
        self.color.unwrap_or(cx.theme().info)
    }

    /// The colors of the five latency parts.
    pub(super) fn part_colors(&self, cx: &App) -> [Hsla; 5] {
        let theme = cx.theme();
        // Transcribing in indigo and speaking in pink, between the theme's
        // blue, purple and red; the network is a paler pink.
        let indigo = theme.blue.blend(theme.magenta.opacity(0.6));
        let pink = theme.magenta.blend(theme.red.opacity(0.6));
        [
            look::ink::faint_mark(cx),
            indigo,
            self.agent_color(cx),
            pink,
            pink.opacity(0.45),
        ]
    }

    /// The milliseconds the agent has been thinking.
    pub(super) fn live_ms(&self) -> Option<u32> {
        self.thinking_since
            .map(|(since, _)| since.elapsed().as_millis().min(u128::from(u32::MAX)) as u32)
    }

    /// The agent turn the panel shows: the last one with its times.
    pub(super) fn shown_turn(&self) -> Option<&VoiceTurn> {
        self.turns
            .iter()
            .rev()
            .find(|t| t.speaker == Speaker::Agent && t.latency.is_some())
    }
}

impl VoiceCallMonitor {
    pub(super) fn speaker_lead(&self, speaker: Speaker, still: bool, cx: &App) -> AnyElement {
        match speaker {
            Speaker::Agent => pixel_mark(
                self.key("lead-mark"),
                &self.agent_id,
                self.agent_color(cx),
                false,
                still,
                3.,
            ),
            Speaker::Person => Avatar::new()
                .name(self.person.clone())
                .with_size(px(16.))
                .into_any_element(),
        }
    }
}
