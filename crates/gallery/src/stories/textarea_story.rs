// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::{
    App, AppContext as _, ClickEvent, ClipboardEntry, Context, Entity, Focusable,
    InteractiveElement, IntoElement, ParentElement as _, Render, Styled, Subscription, Window, div,
    px,
};

use crate::{ChangeStorySize, section, story_toolbar};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable, Size,
    attachment::{
        Attachment, AttachmentActions, AttachmentContent, AttachmentDescription, AttachmentGroup,
        AttachmentMedia, AttachmentTitle,
    },
    button::{Button, ButtonVariants as _},
    h_flex,
    hover_card::HoverCard,
    input::{InputEvent, SpellChecker, Textarea, TextareaState},
    v_flex,
};

pub fn init(_: &mut App) {}

/// A tiny made-up dictionary for the spell check example.
struct StoryWords {
    known: std::cell::RefCell<std::collections::HashSet<String>>,
}

impl StoryWords {
    fn new() -> Self {
        let words = "the a an and of to in is it for on with as was we our this that release \
            notes ship shipped week fixed faster search results now load sign in team review \
            reviews queue queues every change before ships";
        Self {
            known: std::cell::RefCell::new(words.split_whitespace().map(str::to_string).collect()),
        }
    }
}

/// How many single-letter edits turn `a` into `b`.
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (row[j + 1] + 1)
                .min(row[j] + 1)
                .min(prev + usize::from(ca != *cb));
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

impl SpellChecker for StoryWords {
    fn is_known(&self, word: &str) -> bool {
        self.known.borrow().contains(&word.to_lowercase())
    }

    fn suggestions(&self, word: &str) -> Vec<isonomic_ui::SharedString> {
        let word = word.to_lowercase();
        let mut close: Vec<(usize, String)> = self
            .known
            .borrow()
            .iter()
            .map(|known| (edits(&word, known), known.clone()))
            .filter(|(distance, _)| *distance <= 2)
            .collect();
        close.sort();
        close.into_iter().map(|(_, known)| known.into()).collect()
    }

    fn learn(&self, word: &str) {
        self.known.borrow_mut().insert(word.to_lowercase());
    }
}

struct ComposerAttachment {
    id: u64,
    title: String,
    detail: String,
}

pub struct TextareaStory {
    tokens: Entity<super::input_tokens::TokenExample>,
    textarea: Entity<TextareaState>,
    textarea_auto_grow: Entity<TextareaState>,
    textarea_spelling: Entity<TextareaState>,
    textarea_no_wrap: Entity<TextareaState>,
    textarea_auto_grow_no_wrap: Entity<TextareaState>,
    textarea_invalid: Entity<TextareaState>,
    textarea_masked: Entity<TextareaState>,
    chat_input: Entity<TextareaState>,
    chat_messages: Vec<String>,
    composer: Entity<TextareaState>,
    attachments: Vec<ComposerAttachment>,
    /// Counter for attachment ids; `Image::id` is a content hash, so pasting
    /// the same image twice would collide.
    next_attachment_id: u64,
    size: Size,
    _subscriptions: Vec<Subscription>,
}

impl super::Story for TextareaStory {
    fn title() -> &'static str {
        "Textarea"
    }

    fn description() -> &'static str {
        "A text field for several lines."
    }

    fn closable() -> bool {
        false
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl TextareaStory {
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let textarea = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(10)
                .placeholder("Enter text here...")
                .searchable(true)
                .default_value(
                    unindent::unindent(
                        r#"Hello 世界，this is Isonomic UI.

                    The Isonomic UI is a collection of UI components for GPUI framework, including.

                    Button, Input, Checkbox, Radio, Dropdown, Tab, and more...

                    Here is an application that is built by using Isonomic UI.

                    > This application is still under development, not published yet.

                    ![image](https://github.com/user-attachments/assets/559a648d-19df-4b5a-b563-b78cc79c8894)

                    ![image](https://github.com/user-attachments/assets/5e06ad5d-7ea0-43db-8d13-86a240da4c8d)

                    ## Demo

                    If you want to see the demo, here is a some demo applications.
                    "#,
                    )
                )
        });

        let textarea_no_wrap = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(6)
                .soft_wrap(false)
                .default_value("This is a very long line of text to test if the horizontal scrolling function is working properly, and it should not wrap automatically but display a horizontal scrollbar.\nThe second line is also very long text, used to test the horizontal scrolling effect under multiple lines, and you can input more content to test.\nThe third line: Here you can input other long text content that requires horizontal scrolling.\n")
        });

        let textarea_auto_grow = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 5)
                .placeholder("Enter text here...")
                .default_value(
                    "Hello 世界 this is a very long line of text \
                    to test if the horizontal scrolling function is working \
                    properly, and it should not wrap automatically but display \
                    a horizontal scrollbar.\n\
                    The second line is also very long text, used to test the \
                    horizontal scrolling effect under multiple lines, and you \
                    can input more content to test.\nThe third line: Here you \
                    can input other long text content that requires \
                    horizontal scrolling.\n",
                )
        });

        let textarea_auto_grow_no_wrap = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 5)
                .soft_wrap(false)
                .placeholder("Enter text here...")
                .default_value("Hello 世界，this is Isonomic UI.")
        });

        let textarea_spelling = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .spell_checker(StoryWords::new())
                .default_value("Teh release notes: search reslts now load fastr.")
        });

        let textarea_masked = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 8)
                .masked(true)
                .default_value(
                    "maple river stone cloud amber field\nwinter paper lantern ocean quiet harbor",
                )
        });
        let textarea_invalid = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 4)
                .default_value("Ship it")
        });

        let chat_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 5)
                .submit_on_enter(true)
                .placeholder("Type a message, Enter to send, Shift+Enter for newline")
        });

        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 5)
                .placeholder("Paste a screenshot here, it becomes an attachment above")
        });

        let _subscriptions = vec![cx.subscribe_in(
            &chat_input,
            window,
            |this: &mut Self, input, event, window, cx| match event {
                InputEvent::PressEnter { shift, .. } if !shift => {
                    let text = input.read(cx).value().trim().to_string();
                    if !text.is_empty() {
                        this.chat_messages.push(text);
                        input.update(cx, |state, cx| {
                            state.set_value("", window, cx);
                        });
                        cx.notify();
                    }
                }
                _ => {}
            },
        )];

        Self {
            tokens: super::input_tokens::TokenExample::new(true, window, cx),
            textarea,
            textarea_auto_grow,
            textarea_spelling,
            textarea_no_wrap,
            textarea_auto_grow_no_wrap,
            textarea_invalid,
            textarea_masked,
            chat_input,
            chat_messages: Vec::new(),
            composer,
            attachments: Vec::new(),
            next_attachment_id: 0,
            size: Size::Medium,
            _subscriptions,
        }
    }

    fn on_insert_text_to_textarea(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.textarea.update(cx, |input, cx| {
            input.insert("Hello 你好", window, cx);
        });
    }

    fn on_replace_text_to_textarea(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.textarea.update(cx, |input, cx| {
            input.replace("Hello 你好", window, cx);
        });
    }
}

impl Focusable for TextareaStory {
    fn focus_handle(&self, cx: &isonomic_ui::App) -> isonomic_ui::FocusHandle {
        self.textarea.focus_handle(cx)
    }
}

impl Render for TextareaStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = self.textarea.read(cx).cursor_position();

        v_flex()
            .w_full()
            .gap_3()
            .on_action(cx.listener(|this, action: &ChangeStorySize, _, cx| {
                this.size = action.0;
                cx.notify();
            }))
            .child(story_toolbar(self.size))
            .child(
                section("Textarea").w(px(560.)).child(
                    v_flex()
                        .gap_2()
                        .w_full()
                        .child(Textarea::new(&self.textarea).with_size(self.size).h(px(320.)))
                        .child(
                            h_flex()
                                .justify_between()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .child(
                                            Button::new("btn-insert-text")
                                                .outline()
                                                .xsmall()
                                                .label("Insert Text")
                                                .on_click(
                                                    cx.listener(Self::on_insert_text_to_textarea),
                                                ),
                                        )
                                        .child(
                                            Button::new("btn-replace-text")
                                                .outline()
                                                .xsmall()
                                                .label("Replace Text")
                                                .on_click(
                                                    cx.listener(Self::on_replace_text_to_textarea),
                                                ),
                                        ),
                                )
                                .child(format!("{}:{}", loc.line, loc.character)),
                        ),
                ),
            )
            .child(
                section("No Wrap")
                    .w(px(560.))
                    .child(Textarea::new(&self.textarea_no_wrap).with_size(self.size).h(px(200.))),
            )
            .child(
                section("Auto Grow")
                    .w(px(560.))
                    .child(Textarea::new(&self.textarea_auto_grow).with_size(self.size)),
            )
            .child(
                section("Spell Check")
                    .w(px(560.))
                    .child(Textarea::new(&self.textarea_spelling).with_size(self.size)),
            )
            .child(
                section("Auto Grow with No Wrap")
                    .w(px(560.))
                    .child(Textarea::new(&self.textarea_auto_grow_no_wrap).with_size(self.size)),
            )
            .child(
                section("Masked").w(px(560.)).child(
                    v_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            Textarea::new(&self.textarea_masked)
                                .accessibility_label("Recovery phrase"),
                        )
                        .child(
                            Button::new("textarea-reveal")
                                .label("Show or hide")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.textarea_masked
                                        .update(cx, |state, cx| state.toggle_masked(window, cx));
                                })),
                        ),
                ),
            )
            .child(
                section("Invalid")
                    .w(px(560.))
                    .child(
                        Textarea::new(&self.textarea_invalid)
                            .with_size(self.size)
                            .invalid(true)
                            .description("Error: a release note needs at least 20 characters"),
                    ),
            )
            .child(
                section("Submit on Enter (Chat)").w(px(560.)).child(
                    v_flex()
                        .gap_2()
                        .w_full()
                        .child(v_flex().gap_1().children(
                            self.chat_messages.iter().enumerate().map(|(i, msg)| {
                                div()
                                    .id(("chat-msg", i))
                                    .px_2()
                                    .py_1()
                                    .rounded(cx.theme().radius)
                                    .bg(cx.theme().muted)
                                    .child(msg.clone())
                            }),
                        ))
                        .child(Textarea::new(&self.chat_input).with_size(self.size)),
                ),
            )
            .child(
                section("Paste Images (Composer)")
                    .description("Paste a screenshot, it lands as an attachment pill above.")
                    .w(px(560.))
                    .child(
                        v_flex()
                            .gap_2()
                            .w_full()
                            .when(!self.attachments.is_empty(), |this| {
                                this.child(AttachmentGroup::new("composer-attachments").children(
                                    self.attachments.iter().map(|attachment| {
                                        let id = attachment.id;
                                        HoverCard::new(("pasted-preview", id))
                                            .trigger(
                                                Attachment::new()
                                                    .media(AttachmentMedia::new().child(
                                                        Icon::new(IconName::FileText).small(),
                                                    ))
                                                    .content(
                                                        AttachmentContent::new()
                                                            .title(AttachmentTitle::new(
                                                                attachment.title.clone(),
                                                            ))
                                                            .description(
                                                                AttachmentDescription::new(
                                                                    attachment.detail.clone(),
                                                                ),
                                                            ),
                                                    )
                                                    .actions(
                                                        AttachmentActions::new().child(
                                                            Button::new(("remove-pasted", id))
                                                                .ghost()
                                                                .xsmall()
                                                                .icon(IconName::Close)
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        this.attachments.retain(
                                                                            |item| item.id != id,
                                                                        );
                                                                        cx.notify();
                                                                    },
                                                                )),
                                                        ),
                                                    ),
                                            )
                                            .child(div().text_sm().child(attachment.detail.clone()))
                                            .into_any_element()
                                    }),
                                ))
                            })
                            .child({
                                let view = cx.entity().downgrade();
                                Textarea::new(&self.composer)
                                    .with_size(self.size)
                                    .on_paste(move |item, _, cx| {
                                    let images: Vec<_> = item
                                        .entries()
                                        .iter()
                                        .filter_map(|entry| match entry {
                                            ClipboardEntry::Image(image) => Some(image.clone()),
                                            _ => None,
                                        })
                                        .collect();
                                    if images.is_empty() {
                                        return false;
                                    }
                                    view.update(cx, |this: &mut Self, cx| {
                                        for image in images {
                                            let id = this.next_attachment_id;
                                            this.next_attachment_id += 1;
                                            this.attachments.push(ComposerAttachment {
                                                id,
                                                title: format!("pasted-image-{id}.png"),
                                                detail: format!(
                                                    "{:?} - {} bytes",
                                                    image.format,
                                                    image.bytes.len()
                                                ),
                                            });
                                        }
                                        cx.notify();
                                    })
                                    .ok();
                                    true
                                })
                            }),
                    ),
            )
            .child(section("Atomic inline tokens")
                .description("References keep their identity through selection, deletion and undo. Copy returns the underlying text.")
                .w_full().child(self.tokens.clone()))
    }
}
