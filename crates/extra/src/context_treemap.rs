// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Context treemap: what fills a context budget as nested boxes, before and after compaction.
//!
//! Each kind of content (instructions, files, conversation, tool results)
//! gets a column as wide as its share of the budget, split into boxes for
//! its items; free space fills the rest. A switch shows the same budget
//! after compaction, where items that would shrink are drawn at their
//! smaller size and the space won back shows as free, hatched. Selecting a
//! box names it and its size underneath.
//!
//! The header names the context, can carry an agent picker (each agent with
//! its own budget), and reads the budget used as "41.7k / 200k" with a
//! percentage chip.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look,
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use isonomic_ui::{
    App, Bounds, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::common::{EscapeLetsGoExt as _, KeyStopExt as _, resting_shadow};

/// How far apart the free area's hatch lines are.
const HATCH: f32 = 9.;

/// Diagonal hatching across `bounds`, rising left to right.
fn paint_hatch(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.top() + px(y));
    let mut lines = PathBuilder::stroke(px(1.));
    let mut start = HATCH;
    while start < w + h {
        // From the left or bottom edge up to the top or right edge.
        let (x0, y0) = if start <= h {
            (0., start)
        } else {
            (start - h, h)
        };
        let (x1, y1) = if start <= w {
            (start, 0.)
        } else {
            (w, start - w)
        };
        lines.move_to(at(x0, y0));
        lines.line_to(at(x1, y1));
        start += HATCH;
    }
    if let Ok(path) = lines.build() {
        window.paint_path(path, color);
    }
}

/// An agent the context can be shown for.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextAgent {
    /// Identifies it.
    pub id: SharedString,
    /// Its name.
    pub name: SharedString,
    /// Its context budget in tokens.
    pub budget: u32,
}

impl ContextAgent {
    /// An agent with a budget.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>, budget: u32) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            budget,
        }
    }
}

/// One item in the context.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextBlock {
    /// Identifies it.
    pub id: SharedString,
    /// What it is.
    pub label: SharedString,
    /// The kind it belongs to, such as "Files".
    pub kind: SharedString,
    /// Tokens it takes now.
    pub tokens: u32,
    /// Tokens it would take after compaction, if it would shrink.
    pub compacted: Option<u32>,
}

impl ContextBlock {
    /// Create an item.
    pub fn new(
        id: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        label: impl Into<SharedString>,
        tokens: u32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: kind.into(),
            tokens,
            compacted: None,
        }
    }

    /// Say what it would shrink to.
    pub fn compacts_to(mut self, tokens: u32) -> Self {
        self.compacted = Some(tokens.min(self.tokens));
        self
    }

    /// Its size in the chosen view.
    pub fn size(&self, after: bool) -> u32 {
        if after {
            self.compacted.unwrap_or(self.tokens)
        } else {
            self.tokens
        }
    }
}

/// The kinds in the order they first appear, with their total size.
pub fn kinds(blocks: &[ContextBlock], after: bool) -> Vec<(SharedString, u32)> {
    let mut kinds: Vec<(SharedString, u32)> = Vec::new();
    for block in blocks {
        match kinds.iter_mut().find(|(k, _)| k == &block.kind) {
            Some((_, total)) => *total += block.size(after),
            None => kinds.push((block.kind.clone(), block.size(after))),
        }
    }
    kinds
}

/// Write a token count short: "820", "12.4k", "1.2M".
pub fn tokens_words(tokens: u32) -> String {
    match tokens {
        0..=999 => tokens.to_string(),
        1_000..=999_999 => format!("{:.1}k", tokens as f32 / 1000.),
        _ => format!("{:.1}M", tokens as f32 / 1_000_000.),
    }
}

type SelectHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App)>;
type ViewHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type AgentHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A context budget as nested boxes.
#[derive(IntoElement)]
pub struct ContextTreemap {
    id: ElementId,
    style: StyleRefinement,
    blocks: Vec<ContextBlock>,
    budget: u32,
    after: bool,
    selected: Option<SharedString>,
    on_select: Option<SelectHandler>,
    on_view: Option<ViewHandler>,
    agents: Vec<ContextAgent>,
    agent: Option<SharedString>,
    on_agent: Option<AgentHandler>,
}

impl ContextTreemap {
    /// Create a treemap for a budget in tokens.
    pub fn new(id: impl Into<ElementId>, blocks: Vec<ContextBlock>, budget: u32) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            blocks,
            budget: budget.max(1),
            after: false,
            selected: None,
            on_select: None,
            on_view: None,
            agents: Vec::new(),
            agent: None,
            on_agent: None,
        }
    }

    /// Show the budget after compaction.
    pub fn after(mut self, after: bool) -> Self {
        self.after = after;
        self
    }

    /// The selected item.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Run when a box is clicked, or `None` for free space.
    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Agents to pick between in the header, and the one shown.
    pub fn agents(mut self, agents: Vec<ContextAgent>, shown: impl Into<SharedString>) -> Self {
        self.agents = agents;
        self.agent = Some(shown.into());
        self
    }

    /// Run with the agent picked in the header.
    pub fn on_agent(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_agent = Some(Rc::new(handler));
        self
    }

    /// Run when the before and after switch is clicked, with the view wanted.
    pub fn on_view(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_view = Some(Rc::new(handler));
        self
    }
}

impl Styled for ContextTreemap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ContextTreemap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let hairline = look::ink::hairline(cx);
        let chip = theme.muted;
        let radius_lg = theme.radius_lg;
        let palette: [Hsla; 5] = [quiet, theme.cyan, theme.magenta, theme.blue, theme.green];
        let tray = look::ink::tray(cx);
        let blue = theme.blue;

        let after = self.after;
        let groups = kinds(&self.blocks, after);
        let used: u32 = groups.iter().map(|(_, t)| *t).sum();
        let before_used: u32 = self.blocks.iter().map(|b| b.tokens).sum();
        let free = self.budget.saturating_sub(used);
        let over = used > self.budget;
        let scale = used.max(self.budget) as f32;
        let saved = before_used.saturating_sub(self.blocks.iter().map(|b| b.size(true)).sum());

        // Every box in reading order with its focus, for the arrow keys.
        let order: Vec<(SharedString, FocusHandle)> = groups
            .iter()
            .flat_map(|(kind, _)| {
                self.blocks
                    .iter()
                    .filter(move |b| &b.kind == kind && b.size(after) > 0)
            })
            .map(|block| {
                let handle = window
                    .use_keyed_state(
                        ElementId::NamedChild(
                            self.id.clone().into(),
                            format!("block-focus-{}", block.id).into(),
                        ),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone();
                (block.id.clone(), handle)
            })
            .collect();
        let columns: Vec<_> = groups
            .iter()
            .enumerate()
            .map(|(gx, (kind, total))| {
                let color = palette[gx % palette.len()];
                let held = fill.blend(color.opacity(0.22));
                // Text in the hue, darkened toward the ink so it reads.
                let text = if gx == 0 {
                    ink
                } else {
                    color.blend(ink.opacity(0.35))
                };
                let wide = *total as f32 / scale * 660. >= 56.;
                let roomy = |size: u32| wide && size as f32 / (*total).max(1) as f32 * 270. >= 34.;
                let items: Vec<_> = self
                    .blocks
                    .iter()
                    .filter(|b| &b.kind == kind && b.size(after) > 0)
                    .map(|block| {
                        let size = block.size(after);
                        let is_selected = self.selected.as_ref() == Some(&block.id);
                        let shrank = after && block.compacted.is_some();
                        let select = self.on_select.clone();
                        let id = block.id.clone();
                        let handle = order
                            .iter()
                            .find(|(bid, _)| bid == &block.id)
                            .map(|(_, handle)| handle.clone());
                        let (block_fade, block_hover) = isonomic_ui::component::look::tracked_hover(
                            ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("block-hover-{}", block.id).into(),
                            ),
                            true,
                            window,
                            cx,
                        );
                        let surface = fill.blend(color.opacity(if is_selected {
                            0.18
                        } else {
                            0.07 + 0.06 * block_fade
                        }));
                        div()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("block-{}", block.id).into(),
                            ))
                            .flex_basis(relative(size as f32 / (*total).max(1) as f32))
                            .flex_grow(size as f32)
                            .min_h(px(4.))
                            .overflow_hidden()
                            .px_2()
                            .py_1p5()
                            .border_1()
                            .border_color(color.opacity(if is_selected { 0.7 } else { 0.3 }))
                            .rounded(corner::md(cx))
                            .bg(surface)
                            .on_hover(block_hover)
                            .when(shrank, |this| this.border_dashed())
                            .cursor_pointer()
                            .active(move |style| style.bg(held))
                            .when_some(handle, |this, handle| this.track_focus(&handle))
                            .key_stop_inside(cx)
                            .role(Role::Button)
                            .aria_label(format!(
                                "{}, {} tokens{}",
                                block.label,
                                tokens_words(size),
                                if shrank { ", compacted" } else { "" }
                            ))
                            .aria_selected(is_selected)
                            .on_click(move |_, window, cx| {
                                if let Some(select) = &select {
                                    select(Some(&id), window, cx);
                                }
                            })
                            // A tile too small to read stays blank rather
                            // than showing a clipped "...": the map is about
                            // 660 wide and 270 tall inside its frame.
                            .when(roomy(size), |this| {
                                this.child(
                                    div()
                                        .text_body()
                                        .truncate()
                                        .text_color(crate::common::readable(text, held, cx))
                                        .child(block.label.clone()),
                                )
                                .child(
                                    div()
                                        .text_caption()
                                        .truncate()
                                        .text_color(crate::common::readable(
                                            text.opacity(0.75),
                                            held,
                                            cx,
                                        ))
                                        .child(format!(
                                            "{} \u{00b7} {}",
                                            tokens_words(size),
                                            block.kind
                                        )),
                                )
                            })
                    })
                    .collect();
                v_flex()
                    .flex_basis(relative(*total as f32 / scale))
                    .flex_grow(*total as f32)
                    .min_w(px(18.))
                    .h_full()
                    .gap_1()
                    .children(items)
            })
            .collect();

        // On a box, the arrows and Home and End move to another box and
        // select it; Escape clears the selection.
        let map_keys = {
            let select = self.on_select.clone();
            let selected = self.selected.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(select) = &select else { return };
                let at = order.iter().position(|(_, h)| h.is_focused(window));
                let Some(at) = at else { return };
                let last = order.len().saturating_sub(1);
                let next = match event.keystroke.key.as_str() {
                    "down" | "right" => (at + 1).min(last),
                    "up" | "left" => at.saturating_sub(1),
                    "home" => 0,
                    "end" => last,
                    "escape" => {
                        if selected.is_some() {
                            select(None, window, cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    _ => return,
                };
                let (id, handle) = &order[next];
                if selected.as_ref() != Some(id) || next != at {
                    select(Some(id), window, cx);
                    handle.focus(window, cx);
                }
                cx.stop_propagation();
            }
        };
        let select_free = self.on_select.clone();
        let toggle = |label: &'static str, want: bool| {
            let on_view = self.on_view.clone();
            let active = after == want;
            div()
                .id(ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("view-{label}").into(),
                ))
                .px_2()
                .py_0p5()
                .rounded(corner::sm(cx))
                .cursor_pointer()
                .key_stop_inside(cx)
                .role(Role::Tab)
                .aria_label(label)
                .text_caption()
                .when(active, |this| {
                    this.bg(fill).shadow(resting_shadow(cx)).font_medium()
                })
                .when(!active, |this| this.text_color(quiet).press_tint(cx))
                .aria_selected(active)
                .on_click(move |_, window, cx| {
                    if let Some(on_view) = &on_view {
                        on_view(want, window, cx);
                    }
                })
                .child(label)
        };

        let detail = self
            .selected
            .as_ref()
            .and_then(|id| self.blocks.iter().find(|b| &b.id == id))
            .map(|block| match block.compacted {
                Some(small) => format!(
                    "{} ({}): {} tokens, {} after compaction",
                    block.label,
                    block.kind,
                    tokens_words(block.tokens),
                    tokens_words(small)
                ),
                None => format!(
                    "{} ({}): {} tokens, kept as is",
                    block.label,
                    block.kind,
                    tokens_words(block.tokens)
                ),
            })
            .unwrap_or_else(|| "Select a box to see its size.".into());

        let agent = self
            .agent
            .as_ref()
            .and_then(|id| self.agents.iter().find(|a| &a.id == id))
            .cloned();
        let picker = agent.map(|agent| {
            let agents = self.agents.clone();
            let shown = agent.id.clone();
            let handler = self.on_agent.clone();
            Button::new(ElementId::NamedChild(
                self.id.clone().into(),
                "agent".into(),
            ))
            .ghost()
            .small()
            .accessibility_label(format!("Agent: {}", agent.name))
            .child(
                h_flex()
                    .gap_1p5()
                    .child(
                        Icon::new(IconName::Asterisk)
                            .xsmall()
                            .text_color(theme_danger(cx)),
                    )
                    .child(
                        div()
                            .text_body_large()
                            .text_color(quiet)
                            .child(agent.name.clone()),
                    )
                    .child(
                        div()
                            .px_1()
                            .rounded(corner::sm(cx))
                            .bg(chip)
                            .text_caption()
                            .font_medium()
                            .text_color(crate::common::control_label(quiet, cx))
                            .child(tokens_words(agent.budget).replace(".0", "")),
                    )
                    .child(Icon::new(IconName::ChevronDown).xsmall().text_color(quiet)),
            )
            .dropdown_menu(move |menu, _, _| {
                agents.iter().fold(menu, |menu, agent| {
                    let handler = handler.clone();
                    let id = agent.id.clone();
                    menu.item(
                        PopupMenuItem::new(agent.name.clone())
                            .checked(agent.id == shown)
                            .on_click(move |_, window, cx| {
                                if let Some(handler) = &handler {
                                    handler(&id, window, cx);
                                }
                            }),
                    )
                })
            })
        });
        let percent = (used as f32 / self.budget as f32 * 100.).round() as u32;

        v_flex()
            .id(self.id.clone())
            .escape_lets_go()
            .w_full()
            .max_w(px(700.))
            .gap_2()
            .text_color(ink)
            .text_body()
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        // A small treemap: one tall block and two quieter
                        // ones stacked beside it.
                        h_flex()
                            .flex_none()
                            .size(px(14.))
                            .gap(px(1.5))
                            .child(div().w(px(8.)).h_full().rounded(corner::xs(cx)).bg(blue))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .h_full()
                                    .gap(px(1.5))
                                    .child(
                                        div()
                                            .flex_1()
                                            .rounded(corner::xs(cx))
                                            .bg(blue.opacity(0.6)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .rounded(corner::xs(cx))
                                            .bg(blue.opacity(0.3)),
                                    ),
                            ),
                    )
                    .child(div().text_body_large().font_medium().child("Context"))
                    .children(picker)
                    .child(div().flex_1())
                    .child(
                        h_flex()
                            .gap_1()
                            .text_body()
                            .child(
                                div()
                                    .text_color(if over { theme_danger(cx) } else { ink })
                                    .font_medium()
                                    .child(tokens_words(used)),
                            )
                            .child(div().text_color(quiet).child(format!(
                                "/ {}",
                                tokens_words(self.budget).replace(".0", "")
                            ))),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .rounded(corner::sm(cx))
                            .bg(chip)
                            .text_caption()
                            .font_medium()
                            .text_color(if over { theme_danger(cx) } else { quiet })
                            .child(format!("{percent}%")),
                    ),
            )
            .child(
                h_flex()
                    .p_1()
                    .h(px(280.))
                    .gap_1()
                    .rounded(radius_lg)
                    .border_1()
                    .border_color(hairline)
                    .bg(fill)
                    .shadow(resting_shadow(cx))
                    .on_key_down(map_keys)
                    .children(columns)
                    .when(free > 0, |this| {
                        this.child(
                            div()
                                .id(ElementId::NamedChild(self.id.clone().into(), "free".into()))
                                .relative()
                                .flex_basis(relative(free as f32 / scale))
                                .flex_grow(free as f32)
                                .h_full()
                                .overflow_hidden()
                                .rounded(corner::md(cx))
                                .border_1()
                                .border_dashed()
                                .border_color(line)
                                .bg(tray)
                                .cursor_pointer()
                                .press_tint(cx)
                                .key_stop_inside(cx)
                                .role(Role::Button)
                                .aria_label(format!("Free, {} tokens", tokens_words(free)))
                                .on_click(move |_, window, cx| {
                                    if let Some(select) = &select_free {
                                        select(None, window, cx);
                                    }
                                })
                                .child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            paint_hatch(bounds, line.opacity(0.6), window)
                                        },
                                    )
                                    .absolute()
                                    .inset_0(),
                                )
                                .child(
                                    v_flex()
                                        .relative()
                                        .px_2()
                                        .py_1p5()
                                        .child(div().text_body().text_color(quiet).child("Free"))
                                        .child(
                                            div()
                                                .text_caption()
                                                .text_color(quiet.opacity(0.75))
                                                .child(tokens_words(free)),
                                        ),
                                ),
                        )
                    }),
            )
            .child(
                h_flex()
                    .gap_3()
                    .flex_wrap()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.))
                            .text_body()
                            .text_color(quiet)
                            .child(if self.selected.is_some() {
                                detail
                            } else if over {
                                format!("Over by {}", tokens_words(used - self.budget))
                            } else if after {
                                format!("After compaction: {} won back.", tokens_words(saved))
                            } else {
                                format!(
                                    "Compaction could win back {}; compare before and after here.",
                                    tokens_words(saved)
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .p_0p5()
                            .rounded(corner::md(cx))
                            .bg(chip)
                            .child(toggle("Now", false))
                            .child(toggle("After compaction", true)),
                    ),
            )
            .refine_style(&self.style)
    }
}

fn theme_danger(cx: &App) -> Hsla {
    cx.theme().danger
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_add_up_before_and_after() {
        let blocks = vec![
            ContextBlock::new("a", "Files", "a.rs", 1_000).compacts_to(200),
            ContextBlock::new("b", "Talk", "turns", 3_000),
            ContextBlock::new("c", "Files", "b.rs", 500),
        ];
        assert_eq!(
            kinds(&blocks, false),
            [("Files".into(), 1_500), ("Talk".into(), 3_000)]
        );
        assert_eq!(kinds(&blocks, true)[0].1, 700);
    }

    #[test]
    fn tokens_read_short() {
        assert_eq!(tokens_words(820), "820");
        assert_eq!(tokens_words(12_400), "12.4k");
        assert_eq!(tokens_words(1_200_000), "1.2M");
    }
}
