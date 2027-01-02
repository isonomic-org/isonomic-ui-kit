// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Code block: code to read and copy.
//!
//! A header names the file or the language and holds the copy button. The body
//! keeps exact spacing, can number and mark lines, and either scrolls long
//! lines sideways or wraps them. Past a maximum height it scrolls inside.
//!
//! Colors come from the base syntax highlighter, so a language is colored when
//! the application has enabled a grammar for it and shown as plain text otherwise.
//!
//! Opt in to a wrap toggle in the header, a language tag beside a file name,
//! and folding a long snippet to its first lines behind a "Show all" row.

use std::{
    hash::{DefaultHasher, Hash as _, Hasher as _},
    ops::Range,
    rc::Rc,
    sync::Arc,
};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::{
    ActiveTheme as _, Rope, Selectable as _, Sizable as _, Size, StyledExt as _,
    button::{Button, ButtonVariants as _},
    copy_button::CopyButton,
    h_flex,
    highlighter::SyntaxHighlighter,
    look,
    tag::Tag,
    v_flex,
};
use isonomic_ui::{
    AnyElement, App, ElementId, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Refineable as _, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, StyledText, TestSupportExt as _,
    Window, div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, px,
};

use crate::common::KeyStopExt as _;

const LINE_HEIGHT: Pixels = px(20.);
const INSET: Pixels = px(16.);
const SNIPPET_SIZE: Pixels = px(12.5);
const NUMBER_GAP: Pixels = px(14.);

/// Both the filename and the code use the same scale with different leading.
fn snippet_text<T: Styled>(element: T) -> T {
    element.text_size(SNIPPET_SIZE)
}

fn gutter_width(total: usize, advance: Pixels) -> Pixels {
    let digits = total.max(1).ilog10() + 1;
    // Keep 18 px before the widest number and 14 px between number and code.
    px(18.) + advance * digits as f32 + NUMBER_GAP
}

/// Height of the fade over a folded snippet's last lines.
const FOLD_FADE: Pixels = px(96.);

/// A folded block keeps at least this many lines out of sight, so the fold
/// never hides just one or two lines behind a row of the same height.
const FOLD_MIN_HIDDEN: usize = 3;

type CopyHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type ToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A panel of code with a header, optional line numbers and marked lines.
#[derive(IntoElement)]
pub struct CodeBlock {
    id: ElementId,
    style: StyleRefinement,
    code: SharedString,
    language: Option<SharedString>,
    filename: Option<SharedString>,
    line_numbers: bool,
    marked: Vec<usize>,
    wrap: bool,
    max_height: Option<Pixels>,
    copyable: bool,
    on_copy: Option<CopyHandler>,
    wrap_toggle: bool,
    on_wrap_change: Option<ToggleHandler>,
    language_tag: bool,
    fold_after: Option<usize>,
    default_expanded: bool,
    on_expand_change: Option<ToggleHandler>,
}

impl CodeBlock {
    /// Create a block. The code is copied exactly as given.
    pub fn new(id: impl Into<ElementId>, code: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            code: code.into(),
            language: None,
            filename: None,
            line_numbers: false,
            marked: Vec::new(),
            wrap: false,
            max_height: None,
            copyable: true,
            on_copy: None,
            wrap_toggle: false,
            on_wrap_change: None,
            language_tag: false,
            fold_after: None,
            default_expanded: false,
            on_expand_change: None,
        }
    }

    /// Put a wrap toggle in the header so the reader can switch between
    /// wrapping long lines and scrolling them sideways. It starts from
    /// [`Self::wrap`].
    pub fn wrap_toggle(mut self, wrap_toggle: bool) -> Self {
        self.wrap_toggle = wrap_toggle;
        self
    }

    /// Run when the reader flips the wrap toggle, with the new setting.
    pub fn on_wrap_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_wrap_change = Some(Rc::new(handler));
        self
    }

    /// Show the language as a small tag beside the file name. Without a file
    /// name the language already names the header.
    pub fn language_tag(mut self, language_tag: bool) -> Self {
        self.language_tag = language_tag;
        self
    }

    /// Fold a long snippet to its first `lines` lines, with a row below that
    /// shows the rest. Short snippets are never folded.
    pub fn fold_after(mut self, lines: usize) -> Self {
        self.fold_after = Some(lines.max(1));
        self
    }

    /// Start a foldable snippet unfolded.
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.default_expanded = expanded;
        self
    }

    /// Run when the reader folds or unfolds the snippet, with whether it is
    /// now unfolded.
    pub fn on_expand_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_expand_change = Some(Rc::new(handler));
        self
    }

    /// Name the language, such as `"rust"` or `"json"`. It colors the code when
    /// a grammar is available and names the header when there is no file name.
    pub fn language(mut self, language: impl Into<SharedString>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Show a file name in the header instead of the language.
    pub fn filename(mut self, filename: impl Into<SharedString>) -> Self {
        self.filename = Some(filename.into());
        self
    }

    /// Number every line. Numbers stay in place while long lines scroll sideways.
    pub fn line_numbers(mut self, line_numbers: bool) -> Self {
        self.line_numbers = line_numbers;
        self
    }

    /// Mark lines, counted from 1, with a light tint and a thin edge.
    pub fn highlight_lines(mut self, lines: impl IntoIterator<Item = usize>) -> Self {
        self.marked = lines.into_iter().collect();
        self
    }

    /// Wrap long lines instead of scrolling them sideways.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Scroll the code inside the block once it is taller than this.
    pub fn max_height(mut self, max_height: impl Into<Pixels>) -> Self {
        self.max_height = Some(max_height.into());
        self
    }

    /// Show the copy button. On by default. Without it and without a file name
    /// or language the block has no header.
    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    /// Run after the code was copied, for example to show a toast.
    pub fn on_copy(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }
}

impl Styled for CodeBlock {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One line of code and the colored ranges inside it.
#[derive(Clone)]
struct Line {
    text: SharedString,
    runs: Vec<(Range<usize>, HighlightStyle)>,
}

/// Lines kept between frames so highlighting runs only when its inputs change.
#[derive(Default)]
struct Highlighted {
    key: u64,
    lines: Rc<[Line]>,
}

/// What the reader changed, kept between frames.
#[derive(Default)]
struct View {
    /// The reader's wrap choice; until they choose, the block follows `wrap`.
    wrap: Option<bool>,
    /// The reader's fold choice; until they choose, the default holds.
    expanded: Option<bool>,
    horizontal: ScrollHandle,
    vertical: ScrollHandle,
}

impl View {
    fn overflows(&self, wrap: bool) -> bool {
        self.vertical.max_offset().y > px(0.) || (!wrap && self.horizontal.max_offset().x > px(0.))
    }

    fn scroll(&self, key: &str, wrap: bool) -> bool {
        if !wrap && matches!(key, "left" | "right") {
            let mut offset = self.horizontal.offset();
            let delta = if key == "left" {
                LINE_HEIGHT
            } else {
                -LINE_HEIGHT
            };
            offset.x = (offset.x + delta).clamp(-self.horizontal.max_offset().x, px(0.));
            if offset == self.horizontal.offset() {
                return false;
            }
            self.horizontal.set_offset(offset);
            return true;
        }
        let mut offset = self.vertical.offset();
        let most = self.vertical.max_offset().y;
        let page = (self.vertical.bounds().size.height - LINE_HEIGHT).max(LINE_HEIGHT);
        offset.y = match key {
            "up" => offset.y + LINE_HEIGHT,
            "down" => offset.y - LINE_HEIGHT,
            "pageup" => offset.y + page,
            "pagedown" | "space" => offset.y - page,
            "home" => px(0.),
            "end" => -most,
            _ => return false,
        }
        .clamp(-most, px(0.));
        if offset == self.vertical.offset() {
            return false;
        }
        self.vertical.set_offset(offset);
        true
    }
}

/// How many lines a folded block shows, or `None` when it is short enough
/// to show whole.
fn folded_lines(total: usize, fold_after: Option<usize>) -> Option<usize> {
    let shown = fold_after?;
    (total >= shown + FOLD_MIN_HIDDEN).then_some(shown)
}

/// The fold row's words: what pressing it does.
fn fold_words(total: usize, shown: usize, expanded: bool) -> String {
    if expanded {
        "Collapse".to_string()
    } else {
        let _ = shown;
        format!("Show all {total} lines")
    }
}

/// The fold button's spoken name, with how much is hidden.
fn fold_label(total: usize, shown: usize, expanded: bool) -> String {
    if expanded {
        format!("Collapse to the first {shown} lines")
    } else {
        let hidden = total.saturating_sub(shown);
        format!("Show all {total} lines, {hidden} more")
    }
}

/// The wrap toggle's spoken name, with its state in words.
fn wrap_words(wrap: bool) -> &'static str {
    if wrap {
        "Wrap long lines, on"
    } else {
        "Wrap long lines, off"
    }
}

/// The text shown: line endings normalized, and one trailing newline dropped
/// because that is how files end, not an empty last line.
fn displayed(code: &str) -> String {
    let text = code.replace("\r\n", "\n").replace('\r', "\n");
    match text.strip_suffix('\n') {
        Some(stripped) => stripped.to_string(),
        None => text,
    }
}

/// Split text into lines, cutting each colored range at the line boundaries so
/// a comment or string that spans lines keeps its color on every one.
fn split_lines(text: &str, styles: &[(Range<usize>, HighlightStyle)]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0;
    for part in text.split('\n') {
        let end = start + part.len();
        let runs = styles
            .iter()
            .filter(|(range, _)| range.start < end && range.end > start)
            .map(|(range, style)| {
                (
                    range.start.max(start) - start..range.end.min(end) - start,
                    *style,
                )
            })
            .collect();
        lines.push(Line {
            text: part.to_string().into(),
            runs,
        });
        start = end + 1;
    }
    lines
}

/// A readable name for the header when there is no file name.
fn language_label(language: &str) -> SharedString {
    let name = match language.to_ascii_lowercase().as_str() {
        "rs" | "rust" => "Rust",
        "ts" | "typescript" => "TypeScript",
        "tsx" => "TSX",
        "js" | "javascript" | "mjs" | "cjs" => "JavaScript",
        "jsx" => "JSX",
        "json" | "jsonc" => "JSON",
        "toml" => "TOML",
        "yaml" | "yml" => "YAML",
        "sh" | "shell" => "Shell",
        "bash" => "Bash",
        "zsh" => "Zsh",
        "py" | "python" => "Python",
        "go" => "Go",
        "sql" => "SQL",
        "html" => "HTML",
        "css" => "CSS",
        "md" | "markdown" => "Markdown",
        _ => return language.to_string().into(),
    };
    name.into()
}

impl RenderOnce for CodeBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        // Keep the controls on the tray and the text on an inset reading surface.
        let surface = theme.background;
        let radius = look::corner::xl(cx);
        let mark = theme.info.opacity(0.1);
        let mark_ink = theme.info;
        let mono = theme.mono_font_family.clone();
        let highlight_theme = theme.highlight_theme.clone();

        let key = {
            let mut hasher = DefaultHasher::new();
            self.code.hash(&mut hasher);
            self.language.hash(&mut hasher);
            (Arc::as_ptr(&highlight_theme) as usize).hash(&mut hasher);
            hasher.finish()
        };
        let state = window.use_keyed_state((self.id.clone(), "lines"), cx, |_, _| {
            Highlighted::default()
        });
        if state.read(cx).key != key || state.read(cx).lines.is_empty() {
            let text = displayed(&self.code);
            let styles = match &self.language {
                Some(language) if !text.is_empty() => {
                    let mut highlighter = SyntaxHighlighter::new(language);
                    highlighter.update(None, &Rope::from_str(&text), None);
                    highlighter.styles(&(0..text.len()), highlight_theme.as_ref())
                }
                _ => Vec::new(),
            };
            let lines: Rc<[Line]> = split_lines(&text, &styles).into();
            state.update(cx, |state, _| {
                state.key = key;
                state.lines = lines;
            });
        }
        let lines = state.read(cx).lines.clone();

        let view = window.use_keyed_state((self.id.clone(), "view"), cx, |_, _| View::default());
        let (wrap, expanded) = {
            let view = view.read(cx);
            (
                view.wrap.unwrap_or(self.wrap),
                view.expanded.unwrap_or(self.default_expanded),
            )
        };
        let total = lines.len();
        let folded = folded_lines(total, self.fold_after);
        let shown = match folded {
            Some(shown) if !expanded => shown,
            _ => total,
        };

        // Without a file name the language names the block; beside one it
        // rides in a tag when asked.
        let title = self.filename.clone().or_else(|| {
            self.language
                .as_deref()
                .map(|language| language_label(language).into())
        });
        let tag = self
            .language
            .as_deref()
            .filter(|_| self.language_tag && self.filename.is_some())
            .map(language_label);
        let has_header = title.is_some() || tag.is_some() || self.copyable || self.wrap_toggle;
        let line_numbers = self.line_numbers;
        // Count all lines so folding does not shift the code column.
        let gutter = if line_numbers {
            let mut style = window.text_style();
            style.refine(&self.style.text);
            let mut font = style.font();
            font.family = mono.clone();
            let fonts = window.text_system();
            let advance = fonts
                .ch_advance(fonts.resolve_font(&font), SNIPPET_SIZE)
                .unwrap_or(SNIPPET_SIZE * 0.6);
            gutter_width(total, advance)
        } else {
            Pixels::ZERO
        };
        let lines = &lines[..shown];
        let is_marked = |ix: usize| self.marked.contains(&(ix + 1));

        // A marked line carries a thin bar at its start.
        let bar = || {
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(2.))
                .bg(mark_ink.opacity(0.6))
        };
        let number = |ix: usize| {
            div()
                .flex_none()
                .w(gutter)
                .h(LINE_HEIGHT)
                .pr(NUMBER_GAP)
                // A marked line's wash takes the muted ink under 4.5:1.
                .text_color(if is_marked(ix) { ink } else { quiet })
                .text_right()
                .child((ix + 1).to_string())
        };
        let code = |line: &Line, this: isonomic_ui::Div| -> isonomic_ui::Div {
            this.pr(INSET)
                .when(!line_numbers, |this| this.pl(INSET))
                .child(StyledText::new(line.text.clone()).with_highlights(line.runs.clone()))
        };

        let body = if wrap {
            // Wrapped lines differ in height, so each number travels with its
            // line and the whole row carries the mark.
            v_flex()
                .w_full()
                .children(lines.iter().enumerate().map(|(ix, line)| {
                    let marked = is_marked(ix);
                    h_flex()
                        .items_start()
                        .relative()
                        .when(marked, |this| this.bg(mark).child(bar()))
                        .when(line_numbers, |this| this.child(number(ix)))
                        .child(code(line, div().flex_1().min_w_0().min_h(LINE_HEIGHT)))
                }))
                .into_any_element()
        } else {
            // The number column sits outside the sideways scroll, so numbers
            // stay put. The mark is painted in both columns of a marked line.
            let numbers = line_numbers.then(|| {
                v_flex()
                    .flex_none()
                    .children(lines.iter().enumerate().map(|(ix, _)| {
                        let marked = is_marked(ix);
                        div()
                            .relative()
                            .when(marked, |this| this.bg(mark).child(bar()))
                            .child(number(ix))
                    }))
            });
            let rows = lines.iter().enumerate().map(|(ix, line)| {
                code(line, div().h(LINE_HEIGHT).whitespace_nowrap())
                    .when(is_marked(ix), |this| this.bg(mark))
            });
            h_flex()
                .items_start()
                .w_full()
                .children(numbers)
                .child(
                    // Measure the line column at its natural width. A block
                    // child fills the viewport even when its text paints past
                    // it, leaving no scroll range for the hidden characters.
                    h_flex()
                        .items_start()
                        .id("code")
                        .flex_1()
                        .min_w_0()
                        .overflow_x_scroll()
                        .track_scroll(&view.read(cx).horizontal)
                        .child(
                            v_flex()
                                .id((self.id.clone(), "lines"))
                                .test_support()
                                .flex_none()
                                .min_w_full()
                                .children(rows),
                        ),
                )
                .into_any_element()
        };

        let wrap_button = self.wrap_toggle.then(|| {
            let view = view.clone();
            let on_wrap_change = self.on_wrap_change.clone();
            Button::new((self.id.clone(), "wrap"))
                .ghost()
                .with_size(px(26.))
                .icon_size(Size::Size(px(15.)))
                .rounded(look::corner::lg(cx))
                .icon(CatalogIcon::TextWrap)
                .selected(wrap)
                .toggled(wrap)
                .accessibility_label(wrap_words(wrap))
                .tooltip(if wrap {
                    "Disable line wrap"
                } else {
                    "Wrap lines"
                })
                .on_click(move |_, window, cx| {
                    view.update(cx, |view, cx| {
                        view.wrap = Some(!wrap);
                        cx.notify();
                    });
                    if let Some(handler) = &on_wrap_change {
                        handler(!wrap, window, cx);
                    }
                })
                .into_any_element()
        });
        let toggle_fold = {
            let view = view.clone();
            let on_expand_change = self.on_expand_change.clone();
            move |_: &isonomic_ui::ClickEvent, window: &mut Window, cx: &mut App| {
                view.update(cx, |view, cx| {
                    view.expanded = Some(!expanded);
                    cx.notify();
                });
                if let Some(handler) = &on_expand_change {
                    handler(!expanded, window, cx);
                }
            }
        };
        // Folded: the last shown lines fade into the panel under a raised
        // "Show all" button. Unfolded: a quiet "Collapse" below the panel.
        let fold_over = folded.filter(|_| !expanded).map(|folded_at| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(FOLD_FADE)
                .flex()
                .items_end()
                .justify_center()
                .pb_3()
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(surface.opacity(0.), 0.),
                    linear_color_stop(surface, 0.8),
                ))
                .child(
                    Button::new((self.id.clone(), "fold"))
                        .large()
                        .rounded_full_style(cx)
                        .label(fold_words(total, folded_at, false))
                        .accessibility_label(fold_label(total, folded_at, false))
                        .on_click(toggle_fold.clone()),
                )
        });
        let fold_under = folded.filter(|_| expanded).map(|folded_at| {
            h_flex().justify_center().pt(px(6.)).child(
                Button::new((self.id.clone(), "fold"))
                    .ghost()
                    .rounded_full_style(cx)
                    .text_color(quiet)
                    .label(fold_words(total, folded_at, true))
                    .accessibility_label(fold_label(total, folded_at, true))
                    .on_click(toggle_fold.clone()),
            )
        });

        let scrollable = view.read(cx).overflows(wrap);
        let measure = view.clone();
        let vertical = view.read(cx).vertical.clone();
        let scroll_label = title.as_ref().map(|name| format!("{name}, code"));
        let copy_label = title.as_ref().map_or_else(
            || SharedString::from("Copy code"),
            |name| SharedString::from(format!("Copy code from {name}")),
        );
        let focus = window.use_keyed_state((self.id.clone(), "code-focus"), cx, |_, cx| {
            cx.focus_handle().tab_stop(true)
        });
        div()
            .id(self.id.clone())
            .w_full()
            .rounded(radius)
            .p(px(3.))
            .bg(look::ink::tray(cx))
            .min_w_0()
            .role(Role::Group)
            .aria_label(title.clone().unwrap_or_else(|| SharedString::from("Code")))
            .text_color(ink)
            .when(has_header, |this| {
                this.child(header(
                    title,
                    tag,
                    wrap_button,
                    self.copyable.then(|| {
                        CopyButton::new((self.id.clone(), "copy"))
                            .with_size(px(26.))
                            .icon_size(Size::Size(px(15.)))
                            .accessibility_label(copy_label)
                            .tooltip("Copy code")
                            .value(self.code.clone())
                            .when_some(self.on_copy.clone(), |this, on_copy| {
                                this.on_copied(move |value, window, cx| on_copy(value, window, cx))
                            })
                    }),
                    quiet,
                ))
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .rounded(radius * 0.75)
                    .bg(surface)
                    .shadow(look::surface::resting(cx))
                    .overflow_hidden()
                    // The nearest overflowing viewport owns a wheel gesture,
                    // even when a chat or gallery also scrolls around the block.
                    .child(isonomic_ui::base::ScrollBounce::new(
                        (self.id.clone(), "code-bounce"),
                        &vertical,
                        div()
                            // A fitting snippet needs no extra Tab stop. Recheck after layout
                            // when the viewport, the code or a wrapping choice changes.
                            .on_children_prepainted(move |_, window, cx| {
                                if measure.read(cx).overflows(wrap) != scrollable {
                                    window.request_animation_frame();
                                }
                            })
                            .id("scroll")
                            .test_support()
                            .when(scrollable, |this| {
                                this.role(Role::Region)
                                    .aria_label(scroll_label.unwrap_or_else(|| "Code".to_owned()))
                                    .track_focus(focus.read(cx))
                                    .key_stop_inside(cx)
                                    .on_key_down(move |event, window, cx| {
                                        let stroke = &event.keystroke;
                                        if !stroke.modifiers.modified()
                                            && view.read(cx).scroll(&stroke.key, wrap)
                                        {
                                            window.refresh();
                                            cx.stop_propagation();
                                        }
                                    })
                            })
                            .track_scroll(&vertical)
                            .w_full()
                            .py_3()
                            .overflow_y_scroll()
                            .when_some(self.max_height, |this, max_height| this.max_h(max_height))
                            .font_family(mono)
                            .map(snippet_text)
                            .line_height(LINE_HEIGHT)
                            .child(body),
                    ))
                    .children(fold_over),
            )
            .children(fold_under)
            .refine_style(&self.style)
    }
}

/// The header row: the file name, the language tag after it, and the wrap
/// toggle and copy button at the end.
fn header(
    title: Option<SharedString>,
    tag: Option<SharedString>,
    wrap: Option<AnyElement>,
    copy: Option<CopyButton>,
    quiet: Hsla,
) -> impl IntoElement {
    h_flex()
        .flex_none()
        .gap_2()
        .pl(px(13.))
        .pr(px(3.))
        .h_8()
        .children(title.map(|title| {
            div()
                .min_w_0()
                .truncate()
                .text_label_small()
                .map(snippet_text)
                .text_color(quiet)
                .child(title)
        }))
        .children(tag.map(|tag| Tag::secondary().child(tag)))
        .child(div().flex_1())
        .children(wrap)
        .children(copy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast_color_picker::contrast_ratio;

    #[isonomic_ui::test]
    fn tab_reaches_clipped_code_and_keys_scroll_both_axes(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{
            AppContext as _, Context, Render,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct Snippets;
        impl Render for Snippets {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                v_flex()
                    .w(px(240.))
                    .child(CodeBlock::new("short", "x").copyable(false))
                    .child(
                        CodeBlock::new("clip", "W".repeat(120))
                            .filename("clip.rs")
                            .copyable(false),
                    )
                    .child(
                        CodeBlock::new("log", "row\n".repeat(18))
                            .filename("log.txt")
                            .max_height(px(100.))
                            .copyable(false),
                    )
                    .child(Button::new("done").label("Done").on_click(|_, _, _| {}))
            }
        }
        let line = |window: &Window| window.find((ElementId::from("clip"), "lines")).bounds();
        let log = |window: &Window| window.find((ElementId::from("log"), "lines")).bounds();
        cx.update(isonomic_ui::init);
        let (window, _) = cx.update(|cx| {
            isonomic_ui::open_window(Default::default(), cx, |_, cx| cx.new(|_| Snippets))
                .expect("open snippets")
        });
        cx.update_window(window, |_, window, cx| {
            // Let layout report overflow before entering the first Tab stop.
            window.render_frame(cx);
            window.render_frame(cx);
            let viewport = window.within("clip").find("scroll").bounds();
            assert!(
                line(window).size.width > viewport.size.width,
                "line {:?}, viewport {viewport:?}",
                line(window)
            );
            window.focus_next(cx);
            window.render_frame(cx);
            assert_eq!(window.find_by_label("clip.rs, code").focused(), Some(true));
            let start = line(window);
            window.press("right", cx);
            assert!(line(window).left() < start.left());
            window.press("left", cx);
            assert_eq!(line(window).left(), start.left());
            window.press("tab", cx);
            assert_eq!(window.find_by_label("log.txt, code").focused(), Some(true));
            let start = log(window);
            window.press("down", cx);
            let down = log(window).top();
            assert!(down < start.top());
            window.press("pagedown", cx);
            assert!(log(window).top() < down);
            window.press("end", cx);
            let end = log(window).top();
            assert!(end < down);
            window.press("pagedown", cx);
            assert_eq!(log(window).top(), end);
            window.press("home", cx);
            assert_eq!(log(window).top(), start.top());
            window.press("tab", cx);
            assert_eq!(window.find("done").focused(), Some(true));
        })
        .unwrap();
    }

    #[isonomic_ui::test]
    fn a_clipped_snippet_scrolls_inside_a_scrolling_page(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{
            Context, Render, ScrollDelta, ScrollEvent, point, test::TestWindowExt as _,
        };

        struct Page(ScrollHandle);
        impl Render for Page {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                isonomic_ui::base::ScrollBounce::new(
                    "outer",
                    &self.0,
                    div()
                        .id("page")
                        .w(px(280.))
                        .h(px(240.))
                        .overflow_y_scroll()
                        .track_scroll(&self.0)
                        .child(
                            CodeBlock::new("log", "row\n".repeat(18))
                                .max_height(px(100.))
                                .copyable(false),
                        )
                        .child(div().h(px(400.))),
                )
            }
        }
        cx.update(isonomic_ui::init);
        let outer = ScrollHandle::new();
        let (_, view) = cx.add_window_view(|_, _| Page(outer.clone()));
        let top = |window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            window
                .find((ElementId::from("log"), "lines"))
                .bounds()
                .top()
        };
        let start = view.update(top);
        assert!(outer.max_offset().y > px(0.));
        let wheel = |y| ScrollEvent {
            position: point(px(60.), px(y)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
            ..Default::default()
        };
        view.simulate_event(wheel(50.));
        assert!(view.update(top) < start);
        assert_eq!(outer.offset().y, px(0.));
        view.simulate_event(wheel(180.));
        view.update(top);
        assert!(outer.offset().y < px(0.));
    }

    /// Line numbers are text to read: 4.5:1 on the block, and on a marked
    /// line, where they take the full ink.
    #[isonomic_ui::test]
    fn line_numbers_read_at_4_5_to_1(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::component::{Theme, ThemeMode};
        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let theme = cx.theme();
                let surface = theme.background.to_rgb();
                let marked = surface.blend(theme.info.opacity(0.1).to_rgb());
                for (ink, ground) in [
                    (theme.muted_foreground, surface),
                    (theme.foreground, marked),
                ] {
                    let ratio = contrast_ratio(ink, ground.into());
                    assert!(ratio >= 4.5, "{mode:?}: {ratio:.2}:1");
                }
            });
        }
    }

    fn colored(range: Range<usize>) -> (Range<usize>, HighlightStyle) {
        (range, HighlightStyle::default())
    }

    #[test]
    fn gutter_reserves_the_full_line_count_at_each_digit_boundary() {
        for (lines, width) in [
            (0, 39.5),
            (9, 39.5),
            (10, 47.),
            (99, 47.),
            (100, 54.5),
            (999, 54.5),
            (1000, 62.),
        ] {
            assert_eq!(gutter_width(lines, px(7.5)), px(width));
        }
        assert_eq!(gutter_width(10, px(8.)), px(48.));
    }

    #[test]
    fn one_trailing_newline_is_not_an_empty_line() {
        assert_eq!(displayed("a\nb\n"), "a\nb");
        // Only one is dropped: a deliberate blank last line stays.
        assert_eq!(displayed("a\n\n"), "a\n");
        assert_eq!(displayed("a\r\nb\r\n"), "a\nb");
    }

    #[test]
    fn lines_keep_their_text() {
        let lines = split_lines("let a = 1;\n\nlet b = 2;", &[]);
        let text: Vec<&str> = lines.iter().map(|line| line.text.as_ref()).collect();
        assert_eq!(text, ["let a = 1;", "", "let b = 2;"]);
    }

    #[test]
    fn a_range_spanning_lines_is_cut_at_each_line() {
        // "/* a" + newline + "b */": the comment covers all nine bytes.
        let lines = split_lines("/* a\nb */", &[colored(0..9)]);
        assert_eq!(lines[0].runs[0].0, 0..4);
        assert_eq!(lines[1].runs[0].0, 0..4);
    }

    #[test]
    fn ranges_are_relative_to_their_line() {
        let lines = split_lines("ab\ncdef", &[colored(4..6)]);
        assert!(lines[0].runs.is_empty());
        assert_eq!(lines[1].runs[0].0, 1..3);
    }

    #[test]
    fn short_snippets_are_never_folded() {
        assert_eq!(folded_lines(10, None), None);
        // Two hidden lines are not worth a row of their own.
        assert_eq!(folded_lines(12, Some(10)), None);
        assert_eq!(folded_lines(13, Some(10)), Some(10));
        assert_eq!(folded_lines(40, Some(8)), Some(8));
    }

    #[test]
    fn the_fold_row_says_what_it_does() {
        assert_eq!(fold_words(40, 8, false), "Show all 40 lines");
        assert_eq!(fold_words(40, 8, true), "Collapse");
        assert_eq!(fold_label(40, 8, false), "Show all 40 lines, 32 more");
        assert_eq!(fold_label(40, 8, true), "Collapse to the first 8 lines");
    }

    #[test]
    fn the_wrap_toggle_says_its_state() {
        assert_eq!(wrap_words(true), "Wrap long lines, on");
        assert_eq!(wrap_words(false), "Wrap long lines, off");
    }

    #[test]
    fn unknown_languages_keep_their_own_name() {
        assert_eq!(language_label("rs").as_ref(), "Rust");
        assert_eq!(language_label("JSON").as_ref(), "JSON");
        assert_eq!(language_label("nix").as_ref(), "nix");
    }
}
