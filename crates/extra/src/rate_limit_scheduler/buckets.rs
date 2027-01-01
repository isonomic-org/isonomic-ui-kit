// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The refilling-bucket card: each limit as a striped level with what is
//! left and when it resets, a healthy or throttled pill in the head, and,
//! while throttled, a tinted block with the retry countdown, Retry now and
//! the calls waiting for room.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{MotionReveal, PressableExt as _, transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    progress::Progress,
    rolling_number::{RollingNumber, group_thousands},
    v_flex,
};
use isonomic_ui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{QueuedCall, RateLimit};
use crate::common::{ease_out, over, panel, shell, shell_header};

type RetryNow = Rc<dyn Fn(&mut Window, &mut App)>;

/// How full a bucket reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BucketLevel {
    /// Plenty left: the accent.
    Fine,
    /// Under a fifth left: amber.
    Low,
    /// Nothing left: red.
    Empty,
}

/// How full a bucket with `left` of `limit` reads.
pub fn bucket_level(left: u32, limit: u32) -> BucketLevel {
    if left == 0 {
        BucketLevel::Empty
    } else if (left as f32) < limit as f32 * 0.2 {
        BucketLevel::Low
    } else {
        BucketLevel::Fine
    }
}

/// A count in a few characters: "4,000", "12k", "1.2M". Grouped below ten
/// thousand, whole thousands up to a million.
pub fn bucket_count(n: u32) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 10_000 {
        format!("{}k", (n as f64 / 1e3).round() as u64)
    } else {
        group_thousands(n as u64)
    }
}

/// The unit after a limit's name: "/ min", "/ 5 min", "/ 30s".
pub fn per_window(window_secs: u32) -> String {
    match window_secs {
        60 => "/ min".into(),
        secs if secs % 60 == 0 => format!("/ {} min", secs / 60),
        secs => format!("/ {secs}s"),
    }
}

/// The waiting line: "1 call waiting", "3 calls waiting".
pub fn waiting_words(count: usize) -> String {
    format!(
        "{count} {} waiting",
        if count == 1 { "call" } else { "calls" }
    )
}

/// What a bucket's level says out loud.
pub fn bucket_words(limit: &RateLimit) -> String {
    let left = limit.limit.saturating_sub(limit.used);
    let head = format!(
        "{} {}: {} of {} left",
        limit.name,
        per_window(limit.window_secs),
        group_thousands(left as u64),
        group_thousands(limit.limit as u64)
    );
    if limit.used == 0 {
        format!("{head}, full")
    } else {
        format!("{head}, resets in {}s", limit.resets_in)
    }
}

/// Rate limits as refilling buckets, with a throttled block while calls
/// wait.
#[derive(IntoElement)]
pub struct RateLimitCard {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    model: Option<SharedString>,
    limits: Vec<RateLimit>,
    queued: Vec<QueuedCall>,
    retry: Option<(u32, u32)>,
    on_retry: Option<RetryNow>,
}

impl RateLimitCard {
    /// Create a card for these limits. Each limit's `used` and `resets_in`
    /// say what is spent and when it is back.
    pub fn new(id: impl Into<ElementId>, limits: Vec<RateLimit>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Rate limits".into(),
            model: None,
            limits,
            queued: Vec::new(),
            retry: None,
            on_retry: None,
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Name the model and plan, in a mono line under the heading.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// List the calls waiting for room, oldest first.
    pub fn queued(mut self, calls: Vec<QueuedCall>) -> Self {
        self.queued = calls;
        self
    }

    /// Say the service turned calls away: retry in `in_secs` of an
    /// `of_secs` wait. Pass it again each second as it counts down.
    pub fn retry_after(mut self, in_secs: u32, of_secs: u32) -> Self {
        self.retry = Some((in_secs, of_secs.max(in_secs).max(1)));
        self
    }

    /// Run when Retry now is pressed. It is enabled once the wait is over.
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }
}

impl Styled for RateLimitCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the throttled block shows, kept so the block can close on what it
/// last said once the card is healthy again.
#[derive(Clone, Default)]
struct BlockData {
    empty: Option<SharedString>,
    retry: Option<(u32, u32)>,
    queued: Vec<QueuedCall>,
}

impl RenderOnce for RateLimitCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let warning = theme.warning;
        let success = theme.success;
        let (info, danger) = (theme.info, theme.danger);
        let level_color = |level: BucketLevel| -> Hsla {
            match level {
                BucketLevel::Fine => info,
                BucketLevel::Low => warning,
                BucketLevel::Empty => danger,
            }
        };
        let mono = theme.mono_font_family.clone();
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let empty = self.limits.iter().find(|l| l.used >= l.limit);
        let throttled = self.retry.is_some() || empty.is_some();

        // The throttled block grows open and fades in when calls are turned
        // away, and closes quicker when capacity is back. A card that starts
        // throttled shows it at once.
        let kept = window.use_keyed_state(
            ElementId::NamedChild(self.id.clone().into(), "throttled-kept".into()),
            cx,
            |_, _| BlockData::default(),
        );
        if throttled {
            let data = BlockData {
                empty: empty.map(|l| l.name.clone()),
                retry: self.retry,
                queued: self.queued.clone(),
            };
            kept.update(cx, |kept, _| *kept = data);
        }
        let target = if throttled { 1_f32 } else { 0. };
        let open = transition(
            ElementId::NamedChild(self.id.clone().into(), "throttled-height".into()),
            target,
            over(if throttled { 300 } else { 140 }, ease_out()),
            window,
            cx,
        );
        let shown = transition(
            ElementId::NamedChild(self.id.clone().into(), "throttled-fade".into()),
            target,
            over(if throttled { 200 } else { 140 }, ease_out()),
            window,
            cx,
        );
        let block_data = kept.read(cx).clone();
        let retry_left = block_data.retry.map_or(0, |(left, _)| left);
        let can_retry = throttled && retry_left == 0;

        let rows: Vec<_> = self
            .limits
            .iter()
            .map(|limit| {
                let left = limit.limit.saturating_sub(limit.used);
                let level = bucket_level(left, limit.limit);
                let color = level_color(level);
                let share = if limit.limit == 0 {
                    0.
                } else {
                    left as f32 / limit.limit as f32
                };
                v_flex()
                    .py_2p5()
                    .child(
                        h_flex()
                            .mb_1p5()
                            .items_baseline()
                            .justify_between()
                            .gap_3()
                            .child(
                                h_flex()
                                    .min_w_0()
                                    .text_body()
                                    .child(div().truncate().child(limit.name.clone()))
                                    .child(
                                        div().flex_none().text_color(quiet).child(format!(
                                            "\u{a0}{}",
                                            per_window(limit.window_secs)
                                        )),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .flex_none()
                                    .font_family(mono.clone())
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(
                                        div()
                                            .text_color(match level {
                                                BucketLevel::Fine => ink,
                                                _ => color,
                                            })
                                            .child(
                                                RollingNumber::new(
                                                    part(format!("left-{}", limit.id)),
                                                    bucket_count(left),
                                                )
                                                .line_height(px(16.)),
                                            ),
                                    )
                                    .child(format!("\u{a0}of {} left", bucket_count(limit.limit))),
                            ),
                    )
                    .child(
                        Progress::new(part(format!("level-{}", limit.id)))
                            .with_size(px(8.))
                            .striped(true)
                            .color(color)
                            .value(share * 100.)
                            .accessibility_label(bucket_words(limit)),
                    )
                    .child(
                        h_flex()
                            .mt_1()
                            .text_caption()
                            .text_color(quiet)
                            .when(limit.used == 0, |this| this.child("Full"))
                            .when(limit.used > 0, |this| {
                                this.child("Resets in\u{a0}")
                                    .child(
                                        RollingNumber::new(
                                            part(format!("reset-{}", limit.id)),
                                            limit.resets_in.to_string(),
                                        )
                                        .line_height(px(16.)),
                                    )
                                    .child("s")
                            }),
                    )
            })
            .collect();

        let surface = cx
            .theme()
            .background
            .blend(isonomic_ui::component::look::ink::tray(cx));
        let status = h_flex()
            .flex_none()
            .gap_1()
            .h(px(20.))
            .px_2()
            .rounded_full_style(cx)
            .text_label_small()
            .map(|this| {
                if throttled {
                    this.bg(warning.opacity(0.15))
                        .text_color(crate::common::readable(
                            warning,
                            surface.blend(warning.opacity(0.15)),
                            cx,
                        ))
                        .child(
                            Icon::new(CatalogIcon::Hourglass)
                                .size(px(12.))
                                .text_color(warning),
                        )
                        .child("Throttled")
                } else {
                    this.bg(success.opacity(0.15))
                        .text_color(crate::common::readable(
                            success,
                            surface.blend(success.opacity(0.15)),
                            cx,
                        ))
                        .child(
                            Icon::new(CatalogIcon::Checkmark)
                                .size(px(12.))
                                .text_color(success),
                        )
                        .child("Healthy")
                }
            });
        let subtitle = self.model.clone().map(|model| {
            div()
                .font_family(mono.clone())
                .text_caption()
                .child(model)
                .into_any_element()
        });

        let block = (throttled || open > 0.).then(|| {
            let on_retry = self.on_retry.clone();
            let data = &block_data;
            let quiet = crate::common::readable(quiet, surface.blend(warning.opacity(0.1)), cx);
            v_flex()
                .mt_1p5()
                .p_4()
                .rounded(corner::xxl(cx))
                .bg(warning.opacity(0.1))
                .id(part("throttled".into()))
                .role(Role::Status)
                .aria_label(if can_retry {
                    "Rate limit cleared".to_string()
                } else {
                    format!("Rate limited, retry after {retry_left}s")
                })
                .child(
                    h_flex()
                        .gap_3()
                        .child(
                            Icon::new(CatalogIcon::TimeFilled)
                                .size(px(16.))
                                .flex_none()
                                .text_color(warning),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_label().child(match &data.empty {
                                    Some(name) => format!("Out of {}", name.to_lowercase()),
                                    None => "Rate limited".to_string(),
                                }))
                                .child(
                                    h_flex()
                                        .text_caption()
                                        .text_color(quiet)
                                        .when(can_retry, |this| {
                                            this.child("Capacity is back, queued calls can run")
                                        })
                                        .when(!can_retry, |this| {
                                            this.child("Retry after\u{a0}")
                                                .child(
                                                    RollingNumber::new(
                                                        part("retry".into()),
                                                        retry_left.to_string(),
                                                    )
                                                    .line_height(px(16.)),
                                                )
                                                .child("s")
                                        }),
                                ),
                        )
                        .child(
                            Button::new(part("retry-now".into()))
                                .primary()
                                .small()
                                .icon(CatalogIcon::Renew)
                                .label("Retry now")
                                .disabled(!can_retry)
                                .pressable(can_retry)
                                .on_click(move |_, window, cx| {
                                    if let Some(handler) = &on_retry {
                                        handler(window, cx);
                                    }
                                }),
                        ),
                )
                .when_some(data.retry, |this, (left, of)| {
                    this.child(
                        Progress::new(part("retry-bar".into()))
                            .mt_3()
                            .with_size(px(6.))
                            .striped(true)
                            .color(warning)
                            .value(left as f32 / of as f32 * 100.)
                            .accessibility_label(format!("Retry after {left}s")),
                    )
                })
                .when(!data.queued.is_empty(), |this| {
                    this.child(
                        div()
                            .mt_3()
                            .mb_1()
                            .text_caption()
                            .text_color(quiet)
                            .child(waiting_words(data.queued.len())),
                    )
                    .children(data.queued.iter().map(|call| {
                        h_flex()
                            .gap_2()
                            .py_1()
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(6.))
                                    .rounded_full_style(cx)
                                    .bg(warning),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(mono.clone())
                                    .text_caption()
                                    .child(call.label.clone()),
                            )
                            .when_some(call.source.clone(), |this, source| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .font_family(mono.clone())
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(source),
                                )
                            })
                    }))
                })
        });

        shell(cx)
            .max_w(px(448.))
            .text_color(ink)
            .text_body()
            .child(shell_header(
                Some(Icon::new(CatalogIcon::Meter)),
                self.title.clone(),
                subtitle,
                Some(status.into_any_element()),
                cx,
            ))
            .child(panel(cx).px_4().py_1p5().children(rows))
            .children(block.map(|block| {
                MotionReveal::new(
                    part("throttled-reveal".into()),
                    open,
                    div().opacity(shown).child(block).into_any_element(),
                )
            }))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_turn_amber_under_a_fifth_and_red_at_nothing() {
        assert_eq!(bucket_level(50, 50), BucketLevel::Fine);
        assert_eq!(bucket_level(10, 50), BucketLevel::Fine);
        assert_eq!(bucket_level(9, 50), BucketLevel::Low);
        assert_eq!(bucket_level(0, 50), BucketLevel::Empty);
    }

    #[test]
    fn counts_shorten_past_ten_thousand() {
        assert_eq!(bucket_count(4000), "4,000");
        assert_eq!(bucket_count(12_400), "12k");
        assert_eq!(bucket_count(2_000_000), "2.0M");
    }

    #[test]
    fn windows_and_waits_read_as_said() {
        assert_eq!(per_window(60), "/ min");
        assert_eq!(per_window(300), "/ 5 min");
        assert_eq!(per_window(30), "/ 30s");
        assert_eq!(waiting_words(1), "1 call waiting");
        assert_eq!(waiting_words(3), "3 calls waiting");
    }

    #[test]
    fn levels_speak_what_is_left_and_when_it_is_back() {
        let limit = RateLimit::new("req", "Requests", 50, 60).spent(38, 8);
        assert_eq!(
            bucket_words(&limit),
            "Requests / min: 12 of 50 left, resets in 8s"
        );
        let full = RateLimit::new("req", "Requests", 4000, 60);
        assert_eq!(
            bucket_words(&full),
            "Requests / min: 4,000 of 4,000 left, full"
        );
    }
}
