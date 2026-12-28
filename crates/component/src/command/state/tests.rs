use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    AppContext as _, AvailableSpace, Entity, InteractiveElement as _, IntoElement, KeyBinding,
    Modifiers, ParentElement as _, Pixels, Render, Styled as _, TestAppContext, Window, actions,
    div, point, prelude::FluentBuilder as _, px,
};

use super::{CONTEXT, CommandModel, CommandRow, CommandState, SEPARATOR_ROW_HEIGHT};
use crate::{
    Disableable as _, Icon, IconName, IndexPath,
    actions::{Cancel, Confirm, SelectDown},
    command::{Command, CommandEntry, CommandGroup, CommandItem},
};

actions!(
    command_test,
    [GlobalTestItem, OpenTestItem, RemovePaletteTestItem]
);

struct CommandActionsHarness {
    state: Entity<CommandState>,
    events: Rc<RefCell<Vec<String>>>,
}

struct ReentrantCallbackHarness {
    state: Entity<CommandState>,
    events: Vec<String>,
}

struct CommandItemWidthHarness {
    state: Entity<CommandState>,
    matched_ix: usize,
    width: Rc<Cell<Option<Pixels>>>,
}

struct CommandOwnedEntriesHarness {
    state: Entity<CommandState>,
}

fn command_with_entries(
    state: &Entity<CommandState>,
    entries: impl IntoIterator<Item = CommandEntry>,
) -> Command {
    entries
        .into_iter()
        .fold(Command::new(state), |command, entry| match entry {
            CommandEntry::Item(item) => command.item(item),
            CommandEntry::Group(group) => command.group(group),
            CommandEntry::Separator => command.separator(),
        })
}

fn command_state(
    window: &mut Window,
    cx: &mut gpui::Context<CommandState>,
    entries: impl IntoIterator<Item = CommandEntry>,
) -> CommandState {
    let mut state = CommandState::new(window, cx);
    state.install_model(
        CommandModel {
            entries: entries.into_iter().collect(),
            ..CommandModel::default()
        },
        cx,
    );
    state
}

fn command_state_with_options(
    window: &mut Window,
    cx: &mut gpui::Context<CommandState>,
    entries: impl IntoIterator<Item = CommandEntry>,
    searchable: bool,
) -> CommandState {
    let mut state = CommandState::new(window, cx);
    state.install_model(
        CommandModel {
            entries: entries.into_iter().collect(),
            searchable,
            ..CommandModel::default()
        },
        cx,
    );
    state
}

fn suggestion_entries() -> Vec<CommandEntry> {
    vec![
        CommandGroup::new()
            .label("Suggestions")
            .item(CommandItem::new().label("Calendar"))
            .item(CommandItem::new().label("Search Emoji"))
            .item(CommandItem::new().label("Calculator").disabled(true))
            .into(),
        CommandEntry::Separator,
        CommandGroup::new()
            .label("Settings")
            .item(CommandItem::new().label("Profile"))
            .item(CommandItem::new().label("Billing"))
            .into(),
    ]
}

fn custom_entries() -> Vec<CommandEntry> {
    vec![CommandEntry::Item(
        CommandItem::new().label("Custom").child(|_, _| div()),
    )]
}

struct CheckIconWidthHarness {
    state: Entity<CommandState>,
    width: Rc<Cell<Option<gpui::Pixels>>>,
}

struct Harness {
    state: Entity<CommandState>,
    command: Rc<dyn Fn(&Entity<CommandState>) -> Command>,
}

fn entries_with_late_first_enabled_item() -> Vec<CommandEntry> {
    vec![
        CommandGroup::new()
            .label("Disabled")
            .items((0..30).map(|ix| {
                CommandItem::new()
                    .label(format!("disabled-{ix}"))
                    .keywords(["match"])
                    .disabled(true)
            }))
            .into(),
        CommandEntry::Separator,
        CommandGroup::new()
            .label("Enabled")
            .item(CommandItem::new().label("enabled").keywords(["match"]))
            .into(),
    ]
}

fn assert_first_enabled_row_is_scrolled_into_view(
    state: &Entity<CommandState>,
    cx: &mut TestAppContext,
) {
    let (selected_row, offset) = state.read_with(cx, |state, _| {
        (
            state.matched[state.selected_index.unwrap()].row_ix,
            state.scroll_handle.base_handle().offset().y,
        )
    });

    assert!(selected_row > 30);
    assert!(
        offset < px(-900.),
        "the list should scroll to the selected row, not row zero ({offset:?})",
    );
}

struct HeaderFooterHarness {
    state: Entity<CommandState>,
    header_calls: Rc<Cell<usize>>,
    footer_calls: Rc<Cell<usize>>,
    header_matched_count: Rc<Cell<Option<usize>>>,
    footer_matched_count: Rc<Cell<Option<usize>>>,
}

struct PaddedHarness {
    state: Entity<CommandState>,
}

struct WrappingHarness {
    state: Entity<CommandState>,
    width: Pixels,
    no_wrap: bool,
}

mod events;
mod layout;
mod render;
mod render_2;
