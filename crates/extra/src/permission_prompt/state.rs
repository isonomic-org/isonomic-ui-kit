use super::*;

impl PermissionDecision {
    /// Whether the right holds at `now`. Check this where the assistant acts;
    /// a right given once is for the owner to use up.
    pub fn permits(&self, now: Instant) -> bool {
        self.allow && self.until.is_none_or(|until| now < until)
    }
}

impl PermissionItem {
    /// Create an item.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            meta: None,
            icon: IconName::File,
        }
    }

    /// A short value on the right, such as an amount.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// Set the icon in front of the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }
}

impl PermissionPreview {
    /// Create a preview of `text`. Pass empty text for a diff alone.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            title: "Preview".into(),
            text: text.into(),
            diff: None,
            max_height: px(240.),
        }
    }

    /// Set the heading over the preview, such as "Command". "Preview" by default.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Show a diff under the text, such as an inline diff review.
    pub fn diff(mut self, diff: impl IntoElement) -> Self {
        self.diff = Some(diff.into_any_element());
        self
    }

    /// How tall the box grows before it scrolls. 240 pixels by default.
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.max_height = height.into();
        self
    }
}

impl PermissionPrompt {
    /// Create a prompt: `who` wants to `action`, as in "push to main".
    pub fn new(
        id: impl Into<ElementId>,
        who: impl Into<SharedString>,
        action: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            who: who.into(),
            action: action.into(),
            target: None,
            target_icon: None,
            risk: PermissionRisk::Risky,
            reason: None,
            items: Vec::new(),
            preview_title: "What it will do".into(),
            preview_limit: 3,
            preview: None,
            scopes: vec![
                PermissionScope::Once,
                PermissionScope::Chat,
                PermissionScope::Timed,
                PermissionScope::Always,
            ],
            default_scope: PermissionScope::Once,
            duration: Duration::from_secs(60 * 60),
            deliberate: None,
            decision: None,
            on_decision_change: None,
            frozen: false,
            read_only: false,
            unanswered: None,
        }
    }

    /// Where the action happens, such as a repository or an account.
    pub fn target(mut self, target: impl Into<SharedString>) -> Self {
        self.target = Some(target.into());
        self
    }

    /// An icon for the tool, next to the target.
    pub fn target_icon(mut self, icon: IconName) -> Self {
        self.target_icon = Some(icon);
        self
    }

    /// Set the risk. Risky by default.
    pub fn risk(mut self, risk: PermissionRisk) -> Self {
        self.risk = risk;
        self
    }

    /// Why the right is needed, in the assistant's own words.
    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// Add one thing that will happen. Keep these concrete.
    pub fn item(mut self, item: PermissionItem) -> Self {
        self.items.push(item);
        self
    }

    /// Set the heading over the things that will happen.
    pub fn preview_title(mut self, title: impl Into<SharedString>) -> Self {
        self.preview_title = title.into();
        self
    }

    /// Show this many things before "N more". Three by default.
    pub fn preview_limit(mut self, limit: usize) -> Self {
        self.preview_limit = limit;
        self
    }

    /// Show long text whole, such as the full command, above the things that
    /// will happen.
    pub fn preview(mut self, preview: PermissionPreview) -> Self {
        self.preview = Some(preview);
        self
    }

    /// Require the modified Enter (Command or Control) to allow. A plain
    /// Enter then does nothing, the Allow button ignores the keyboard, and
    /// Escape still denies. On by default for risky and destructive prompts.
    pub fn deliberate_allow(mut self, deliberate: bool) -> Self {
        self.deliberate = Some(deliberate);
        self
    }

    /// Set the choices of how long. With one choice the switch is hidden.
    pub fn scopes(mut self, scopes: impl IntoIterator<Item = PermissionScope>) -> Self {
        self.scopes = scopes.into_iter().collect();
        self
    }

    /// Set the choice picked at first.
    pub fn default_scope(mut self, scope: PermissionScope) -> Self {
        self.default_scope = scope;
        self
    }

    /// How long a timed right holds. One hour by default.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Control the answer: `None` while the prompt waits. Pair it with
    /// `on_decision_change`.
    pub fn decision(mut self, decision: Option<PermissionDecision>) -> Self {
        self.decision = Some(decision);
        self
    }

    /// Draw the answered prompt frozen: its folded line, read-only, without
    /// Change, Revoke or Ask again. This is how a decision is drawn again
    /// from history; give it with [`Self::decision`].
    pub fn frozen(mut self, frozen: bool) -> Self {
        self.frozen = frozen;
        self
    }

    /// Draw the prompt for a view that cannot act on it, such as an old chat
    /// opened to read: who asked for what, with the preview and the things
    /// that would happen, but no choice of how long, no buttons and no
    /// shortcuts. Off by default.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Show that nobody answered the prompt, and why: it expired or was
    /// withdrawn. It folds to one quiet line with the cause, never drawn as
    /// a refusal, and takes no input.
    pub fn unanswered(mut self, unanswered: Option<Unanswered>) -> Self {
        self.unanswered = unanswered;
        self
    }

    /// Run with the answer on Allow and Deny, and with `None` on Revoke,
    /// Change and Ask again: treat that as not allowed, ask again.
    pub fn on_decision_change(
        mut self,
        handler: impl Fn(Option<&PermissionDecision>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decision_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for PermissionPrompt {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
