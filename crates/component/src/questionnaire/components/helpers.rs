use super::*;

pub(super) fn publish_size(state: &Entity<QuestionnaireState>, size: Size, cx: &mut App) {
    let id = state.entity_id();
    let sizes = cx.default_global::<QuestionnaireSizes>();
    if sizes.0.len() >= MAX_TRACKED_QUESTIONNAIRES && !sizes.0.contains_key(&id) {
        sizes.0.clear();
    }
    sizes.0.insert(id, size);
}

pub(super) fn resolve_size(
    own: Option<Size>,
    state: &Entity<QuestionnaireState>,
    cx: &App,
) -> Size {
    own.unwrap_or_else(|| {
        cx.try_global::<QuestionnaireSizes>()
            .and_then(|sizes| sizes.0.get(&state.entity_id()).copied())
            .unwrap_or(Size::Medium)
    })
}

/// Answer text matches the Checkbox and Radio family's label at each size.
pub(super) fn text_style<T: Styled>(element: T, size: Size, cx: &App) -> T {
    let typography = cx.theme().semantic_tokens().typography;
    match size {
        Size::XSmall => apply_text_token(element, typography.xs),
        Size::Small => apply_text_token(element, typography.sm),
        Size::Large => apply_text_token(element, typography.lg),
        Size::Size(value) => element.text_size(value),
        Size::Medium => apply_text_token(element, typography.md),
    }
}

/// Secondary text sits one step below the answer text.
pub(super) fn secondary_text_style<T: Styled>(element: T, size: Size, cx: &App) -> T {
    let typography = cx.theme().semantic_tokens().typography;
    match size {
        Size::XSmall | Size::Small => apply_text_token(element, typography.xs),
        Size::Large => apply_text_token(element, typography.md),
        Size::Size(value) => element.text_size(value * 0.875),
        Size::Medium => apply_text_token(element, typography.sm),
    }
}

pub(super) fn progress_text_style<T: Styled>(element: T, size: Size, cx: &App) -> T {
    let typography = cx.theme().semantic_tokens().typography;
    match size {
        Size::Large => apply_text_token(element, typography.sm),
        Size::Size(value) => element.text_size(value * 0.75),
        _ => apply_text_token(element, typography.xs),
    }
    .font_weight(gpui::FontWeight::MEDIUM)
}

pub(super) fn description_text_style<T: Styled>(element: T, size: Size, cx: &App) -> T {
    secondary_text_style(element, size, cx)
}

pub(super) fn title_text_style<T: Styled>(element: T, size: Size, cx: &App) -> T {
    let typography = cx.theme().semantic_tokens().typography;
    match size {
        Size::XSmall => apply_text_token(element, typography.sm),
        Size::Small => apply_text_token(element, typography.md),
        Size::Large => apply_text_token(element, typography.xl),
        Size::Size(value) => element.text_size(value * 1.125),
        Size::Medium => apply_text_token(element, typography.lg),
    }
    .font_weight(gpui::FontWeight::MEDIUM)
}

/// The line box the answer label occupies. An indicator or a shortcut badge
/// centers on that first line, so a two-line answer keeps them beside the
/// label rather than drifting toward the description.
pub(super) fn answer_line_height(size: Size, cx: &App) -> gpui::Pixels {
    let typography = cx.theme().semantic_tokens().typography;
    match size {
        Size::XSmall => typography.xs.line_height,
        Size::Small => typography.sm.line_height,
        Size::Large => typography.lg.line_height,
        Size::Size(value) => value * 1.5,
        Size::Medium => typography.md.line_height,
    }
}

/// How far to push an adornment of `height` down so it centers on that line.
pub(super) fn center_on_answer_line(height: gpui::Pixels, size: Size, cx: &App) -> gpui::Pixels {
    ((answer_line_height(size, cx) - height) * 0.5).max(gpui::Pixels::ZERO)
}

pub(super) fn apply_text_token<T: Styled>(
    element: T,
    token: isonomic_ui_base::TextStyleToken,
) -> T {
    element
        .text_size(token.size)
        .line_height(token.line_height)
        .font_weight(token.weight)
}

pub(super) fn item_label(
    definition: &isonomic_ui_base::questionnaire::QuestionnaireItemDefinition,
) -> Option<SharedString> {
    Some(definition.accessibility_label().clone())
}

pub(super) fn item_description(
    definition: &isonomic_ui_base::questionnaire::QuestionnaireItemDefinition,
) -> Option<SharedString> {
    definition.description().cloned()
}

/// A part addresses its question by name. A name the schema does not define
/// renders nothing, which is silent enough to hide a typo, so a debug build
/// names what went missing. It is a warning rather than an assertion because
/// one view may legitimately render the parts of several questionnaires and
/// hand each a state that defines only some of them.
#[cfg(debug_assertions)]
#[track_caller]
pub(super) fn report_unknown_item(item: &SharedString) {
    tracing::warn!("questionnaire has no item named `{item}`; the part renders nothing");
}

/// The same for a choice value inside a question that does exist.
#[cfg(debug_assertions)]
#[track_caller]
pub(super) fn report_unknown_choice(item: &SharedString, value: &SharedString) {
    tracing::warn!(
        "questionnaire item `{item}` has no choice named `{value}`; the part renders nothing"
    );
}

#[cfg(not(debug_assertions))]
pub(super) fn report_unknown_item(_: &SharedString) {}

#[cfg(not(debug_assertions))]
pub(super) fn report_unknown_choice(_: &SharedString, _: &SharedString) {}

pub(super) fn element_id(
    state: &Entity<QuestionnaireState>,
    suffix: impl std::fmt::Display,
) -> ElementId {
    ElementId::Name(format!("questionnaire-{}-{suffix}", state.entity_id()).into())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn style_choice_card<T>(
    base: T,
    indicator: AnyElement,
    content: AnyElement,
    shortcut: AnyElement,
    metrics: QuestionnaireMetrics,
    selected: bool,
    disabled: bool,
    invalid: bool,
    focused: bool,
    instance_style: &StyleRefinement,
    window: &Window,
    cx: &App,
) -> T
where
    T: Styled + ParentElement + StatefulInteractiveElement + gpui::prelude::FluentBuilder,
{
    let tokens = cx.theme().semantic_tokens();
    base.flex()
        .items_start()
        .gap(metrics.choice_gap)
        .w_full()
        .min_h(metrics.choice_min_height)
        .px(metrics.choice_padding_x)
        .py(metrics.choice_padding_y)
        .border_1()
        .border_color(if invalid {
            tokens.colors.destructive
        } else if selected {
            tokens.colors.primary.opacity(0.4)
        } else {
            tokens.colors.input
        })
        .bg(if selected {
            tokens.colors.muted
        } else if cx.theme().is_dark() {
            tokens.colors.input.opacity(0.2)
        } else {
            tokens.colors.background.opacity(0.)
        })
        .rounded(metrics.choice_radius)
        .when(!disabled, |this| {
            this.hover(|style| style.bg(tokens.colors.muted.opacity(0.5)))
        })
        .when(focused, |this| this.focus_ring_style(window, cx))
        .when(disabled, |this| this.opacity(0.5))
        .refine_style(instance_style)
        .child(indicator)
        .child(content)
        .child(shortcut)
}

pub(super) fn questionnaire_error_root(id: ElementId) -> gpui::Stateful<gpui::Div> {
    div().id(id).role(Role::Alert)
}

/// Base reports why an item failed; the skin owns the sentence a person reads.
pub(super) fn error_text(error: &QuestionnaireValidationError) -> SharedString {
    match error {
        QuestionnaireValidationError::Required => t!("Questionnaire.error.required").into(),
        QuestionnaireValidationError::Unanswered => t!("Questionnaire.error.optional").into(),
        QuestionnaireValidationError::Message(message) => message.clone(),
        _ => SharedString::default(),
    }
}
