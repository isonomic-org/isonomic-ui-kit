use super::*;

impl<M: InputModeKind> Render for TestRoot<M> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

/// Helper to open a state of one mode in a window for testing.
impl<M: InputModeKind> InputView<M> {
    pub(super) fn build_with(
        cx: &mut TestAppContext,
        make: impl FnOnce(&mut Window, &mut Context<InputBaseState<M>>) -> InputBaseState<M> + 'static,
    ) -> Self {
        let mut input: Option<Entity<InputBaseState<M>>> = None;

        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                // Set up the theme first
                cx.set_global(Theme::default());
                // Initialize input keybindings
                super::super::super::init(cx);

                input = Some(cx.new(|cx| make(window, cx)));

                cx.new(|_| TestRoot(input.clone().unwrap()))
            })
            .unwrap()
        });

        Self {
            input: input.unwrap(),
            window_handle: window,
        }
    }
}

impl InputView<EditorMode> {
    /// An editor state, for the tests that exercise code-editor behavior.
    pub(super) fn new(cx: &mut TestAppContext) -> Self {
        Self::build_editor(cx, |state| state)
    }

    pub(super) fn build_editor(
        cx: &mut TestAppContext,
        f: impl FnOnce(InputBaseState<EditorMode>) -> InputBaseState<EditorMode> + 'static,
    ) -> Self {
        Self::build_with(cx, move |window, cx| {
            f(crate::input::EditorState::new(window, cx).language("sql"))
        })
    }
}

impl InputView<TextareaMode> {
    pub(super) fn build_textarea(
        cx: &mut TestAppContext,
        f: impl FnOnce(InputBaseState<TextareaMode>) -> InputBaseState<TextareaMode> + 'static,
    ) -> Self {
        Self::build_with(cx, move |window, cx| {
            f(crate::input::TextareaState::new(window, cx))
        })
    }
}

impl InputView<InputMode> {
    /// A single-line state, the default these tests were written against.
    pub(super) fn build(
        cx: &mut TestAppContext,
        f: impl FnOnce(InputBaseState<InputMode>) -> InputBaseState<InputMode> + 'static,
    ) -> Self {
        Self::build_with(cx, move |window, cx| {
            f(crate::input::InputState::new(window, cx))
        })
    }
}

impl Render for SearchHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search_requests = self.search_requests.clone();
        div()
            .size_full()
            .on_action(cx.listener(move |_, _: &Search, _, _| {
                search_requests.set(search_requests.get() + 1);
            }))
            .child(self.editor.clone())
    }
}
impl crate::input::SyntaxContextProvider for CommentAllProvider {
    fn context_at(&self, _text: &ropey::Rope, _offset: usize) -> crate::input::SyntaxContext {
        crate::input::SyntaxContext::Comment
    }
}
impl crate::input::SyntaxContextProvider for StringAllProvider {
    fn context_at(&self, _text: &ropey::Rope, _offset: usize) -> crate::input::SyntaxContext {
        crate::input::SyntaxContext::String
    }
}
