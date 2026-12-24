// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Spell checking: words a [`SpellChecker`] does not know get a wavy
//! underline, and the right-click menu offers its suggestions and a way to
//! learn the word.
//!
//! The input brings no dictionary of its own. The application supplies one
//! through [`InputBaseState::spell_checker`], so it can use the platform's
//! checker, a bundled word list, or none.

use std::{cell::RefCell, collections::HashMap, ops::Range, rc::Rc};

use gpui::{Action, Context, SharedString, Window, actions};
use serde::Deserialize;

use super::{InputBaseState, InputModeKind, RopeExt as _};

/// Decides which words are spelled right.
pub trait SpellChecker {
    /// Whether `word` is spelled right.
    fn is_known(&self, word: &str) -> bool;

    /// Replacements to offer for a word that is not known, best first.
    fn suggestions(&self, _word: &str) -> Vec<SharedString> {
        Vec::new()
    }

    /// Remember `word` as spelled right from now on.
    fn learn(&self, _word: &str) {}
}

/// Replace the misspelled word under the right-click menu, or else under the
/// caret, with `replacement`.
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = input, no_json)]
pub struct CorrectSpelling {
    /// The word to put in its place.
    pub replacement: String,
}

actions!(
    input,
    [
        /// Teach the spell checker the misspelled word under the right-click
        /// menu, or else under the caret.
        LearnSpelling
    ]
);

/// The checker an input asks, with its answers kept until it learns a word.
pub(crate) struct Spelling {
    checker: Rc<dyn SpellChecker>,
    known: RefCell<HashMap<String, bool>>,
}

impl Spelling {
    fn new(checker: Rc<dyn SpellChecker>) -> Self {
        Self {
            checker,
            known: RefCell::new(HashMap::new()),
        }
    }

    fn is_known(&self, word: &str) -> bool {
        if let Some(known) = self.known.borrow().get(word) {
            return *known;
        }
        let known = self.checker.is_known(word);
        self.known.borrow_mut().insert(word.to_string(), known);
        known
    }
}

/// The byte ranges of the words in `text` worth checking: runs of letters,
/// with apostrophes inside them, of two letters or more. Words with digits,
/// underscores, or capitals after the first letter (names in code, acronyms)
/// are left alone.
pub(crate) fn words(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start: Option<usize> = None;
    let mut chars = text.char_indices().peekable();
    let mut finish = |from: usize, to: usize| {
        let word = text[from..to].trim_end_matches(['\'', '’']);
        let end = from + word.len();
        if is_checkable(word) {
            found.push(from..end);
        }
    };
    while let Some((ix, ch)) = chars.next() {
        let inside = ch.is_alphabetic()
            || (start.is_some()
                && matches!(ch, '\'' | '’')
                && chars.peek().is_some_and(|(_, next)| next.is_alphabetic()));
        let blocked = ch.is_ascii_digit() || ch == '_';
        match (start, inside) {
            (None, true) => start = Some(ix),
            (Some(from), false) => {
                start = None;
                if blocked {
                    // Part of an identifier like `item2`: skip the rest of it.
                    while chars
                        .peek()
                        .is_some_and(|(_, c)| c.is_alphanumeric() || *c == '_')
                    {
                        chars.next();
                    }
                } else {
                    finish(from, ix);
                }
            }
            (None, false) if blocked => {
                while chars
                    .peek()
                    .is_some_and(|(_, c)| c.is_alphanumeric() || *c == '_')
                {
                    chars.next();
                }
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        finish(from, text.len());
    }
    found
}

fn is_checkable(word: &str) -> bool {
    word.chars().filter(|c| c.is_alphabetic()).count() >= 2
        && !word.chars().skip(1).any(char::is_uppercase)
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Check spelling with `checker`. Words it does not know get a wavy
    /// underline.
    pub fn spell_checker(mut self, checker: impl SpellChecker + 'static) -> Self {
        self.spelling = Some(Spelling::new(Rc::new(checker)));
        self
    }

    /// Check spelling with `checker`, or stop with `None`.
    pub fn set_spell_checker(
        &mut self,
        checker: Option<Rc<dyn SpellChecker>>,
        cx: &mut Context<Self>,
    ) {
        self.spelling = checker.map(Spelling::new);
        cx.notify();
    }

    /// Whether spelling is checked.
    pub fn has_spell_checker(&self) -> bool {
        self.spelling.is_some()
    }

    /// The misspelled words within `range`, as byte ranges. The word the
    /// caret is at the end of is left out while it is being typed.
    pub(crate) fn misspellings(&self, range: Range<usize>) -> Vec<Range<usize>> {
        let Some(spelling) = self.spelling.as_ref() else {
            return Vec::new();
        };
        if self.masked {
            return Vec::new();
        }
        let start = range.start.min(self.text.len());
        let end = range.end.min(self.text.len());
        let start = self.text.clip_offset(start, sum_tree::Bias::Left);
        let end = self.text.clip_offset(end, sum_tree::Bias::Right);
        let text = self.text.slice(start..end).to_string();
        let caret = self.cursor();
        words(&text)
            .into_iter()
            .map(|word| word.start + start..word.end + start)
            .filter(|word| word.end != caret)
            .filter(|word| !spelling.is_known(&self.text.slice(word.clone()).to_string()))
            .collect()
    }

    /// The misspelled word at `offset` and its range, if there is one.
    pub fn misspelled_word_at(&self, offset: usize) -> Option<(Range<usize>, SharedString)> {
        // Corrections would tell what a masked value says.
        if self.masked {
            return None;
        }
        let spelling = self.spelling.as_ref()?;
        let line = self.text.offset_to_point(offset.min(self.text.len())).row;
        let line_start = self.text.line_start_offset(line);
        let line_end = self.text.line_end_offset(line);
        let text = self.text.slice(line_start..line_end).to_string();
        words(&text)
            .into_iter()
            .map(|word| word.start + line_start..word.end + line_start)
            .find(|word| word.start <= offset && offset <= word.end)
            .map(|word| {
                let text: SharedString = self.text.slice(word.clone()).to_string().into();
                (word, text)
            })
            .filter(|(_, text)| !spelling.is_known(text))
    }

    /// The checker's suggestions for `word`, best first.
    pub fn spelling_suggestions(&self, word: &str) -> Vec<SharedString> {
        self.spelling
            .as_ref()
            .map(|spelling| spelling.checker.suggestions(word))
            .unwrap_or_default()
    }

    fn spelling_target(&self) -> Option<(Range<usize>, SharedString)> {
        self.context_menu_offset
            .and_then(|offset| self.misspelled_word_at(offset))
            .or_else(|| self.misspelled_word_at(self.cursor()))
    }

    pub(crate) fn correct_spelling(
        &mut self,
        action: &CorrectSpelling,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((range, _)) = self.spelling_target() else {
            return;
        };
        self.replace_text_in_ranges(&[(range, action.replacement.clone())], window, cx);
        self.context_menu_offset = None;
    }

    pub(crate) fn learn_spelling(
        &mut self,
        _: &LearnSpelling,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, word)) = self.spelling_target() else {
            return;
        };
        if let Some(spelling) = self.spelling.as_ref() {
            spelling.checker.learn(&word);
            spelling.known.borrow_mut().insert(word.to_string(), true);
        }
        self.context_menu_offset = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<&str> {
        words(text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn words_are_runs_of_letters() {
        assert_eq!(
            found("Teh quick brwn fox, don't stop."),
            vec!["Teh", "quick", "brwn", "fox", "don't", "stop"]
        );
        assert_eq!(found("rock ’n’ roll"), vec!["rock", "roll"]);
        assert_eq!(found("Café naïve"), vec!["Café", "naïve"]);
    }

    struct Few;

    impl SpellChecker for Few {
        fn is_known(&self, word: &str) -> bool {
            ["the", "notes", "ship"].contains(&word.to_lowercase().as_str())
        }

        fn suggestions(&self, word: &str) -> Vec<SharedString> {
            if word == "Teh" {
                vec!["The".into()]
            } else {
                Vec::new()
            }
        }
    }

    #[gpui::test]
    fn misspelled_words_are_found_fixed_and_learned(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let (state, cx) = cx.add_window_view(|window, cx| {
            crate::input::TextareaState::new(window, cx)
                .spell_checker(Few)
                .default_value("Teh notes shpi")
        });
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.move_to(0, None, cx);
                assert_eq!(state.misspellings(0..14), vec![0..3, 10..14]);
                let (range, word) = state.misspelled_word_at(1).unwrap();
                assert_eq!((range, word.as_ref()), (0..3, "Teh"));
                assert!(state.misspelled_word_at(5).is_none());
                assert_eq!(
                    state.spelling_suggestions("Teh"),
                    vec![SharedString::from("The")]
                );
                state.context_menu_offset = Some(2);
                state.correct_spelling(
                    &CorrectSpelling {
                        replacement: "The".into(),
                    },
                    window,
                    cx,
                );
                assert_eq!(state.value().as_ref(), "The notes shpi");
                state.context_menu_offset = Some(11);
                state.learn_spelling(&LearnSpelling, window, cx);
                state.move_to(0, None, cx);
                assert!(state.misspellings(0..14).is_empty());
            });
        });
    }

    #[test]
    fn names_and_codes_are_left_alone() {
        assert_eq!(
            found("item2 snake_case HTTP getValue a"),
            Vec::<&str>::new()
        );
        assert_eq!(found("Hello world"), vec!["Hello", "world"]);
        assert_eq!(found("users' list"), vec!["users", "list"]);
    }
}
