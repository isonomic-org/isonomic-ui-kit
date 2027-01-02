// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Isonomic UI Playground's window: the strip along the top, the sidebar,
//! and the panel that shows the page chosen in it — the library of every
//! component, a page of the documentation, or one component with its demo,
//! its code and its documentation.

mod card;
mod chrome;
mod code;
mod doc_blocks;
mod doc_pages;
mod docs;
mod foundations;
mod library;
mod library_tabs;
mod page;
mod page_controls;
mod related;
mod search;
mod sidebar;
mod window_bar;

use crate::categories::Category;
use crate::*;
use chrome::Chrome;
use isonomic_ui::component::{
    Theme, ThemeMode,
    command::{CommandEntry, CommandItem},
    input::{InputEvent, InputState},
    menu::AppMenuBar,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub use docs::{DocGroup, DocPage};

actions!(playground, [FocusSearch]);

fn component_command(name: impl Into<SharedString>) -> CommandEntry {
    CommandItem::new().label(name).into()
}

/// Whether a story stays in the sidebar: its name holds the search text,
/// which is already lower case.
fn story_matches(name: &str, query: &str) -> bool {
    name.to_lowercase().contains(query)
}

/// Where a story is listed in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Shelf {
    /// Not in the sidebar: the welcome page, shown by name only.
    Hidden,
    /// Under Design System: the theme's colours, its type and its icons.
    DesignSystem,
    /// Under Components, in name order.
    Components,
    /// A page of a duplicate set: shown from the library's Duplicate sets
    /// section.
    DuplicateSet,
}

impl Shelf {
    /// The shelf of the panel `key` (see [`crate::categories::panel_key`])
    /// whose category is `category`.
    fn of(key: &str, category: Option<Category>) -> Shelf {
        match key {
            "welcome" => Shelf::Hidden,
            "theme_colors" | "typography" | "icon" => Shelf::DesignSystem,
            _ if category == Some(Category::DuplicateSets) => Shelf::DuplicateSet,
            _ => Shelf::Components,
        }
    }
}

/// Which crate or kind of page a story shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// A component of `isonomic-ui`, or a page of the design system.
    Kit,
    /// A component of `isonomic-ui-extra`.
    Extra,
    /// A whole screen built from the components.
    Screen,
    /// The members of one duplicate set side by side.
    DuplicateSet,
}

/// A part of the sidebar that folds open and closed under its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fold {
    Library,
    Docs,
    DesignSystem,
    /// A category of components; `None` holds the stories no category
    /// places.
    Category(Option<Category>),
}

/// What the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// Every component as a card.
    Library,
    /// A page of the documentation.
    Doc(DocPage),
    /// One story, by its place in [`Gallery::stories`].
    Story(usize),
}

/// The tab of a component's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Preview,
    Code,
}

/// The look the stories are drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The theme as it is: rounded corners and soft shadows.
    Clean,
    /// Square corners and no shadows.
    Classic,
}

impl Style {
    const ALL: [Style; 2] = [Style::Clean, Style::Classic];

    fn label(self) -> &'static str {
        match self {
            Style::Clean => "Clean",
            Style::Classic => "Classic",
        }
    }

    /// What the style looks like, in a line.
    fn description(self) -> &'static str {
        match self {
            Style::Clean => "Rounded corners and soft shadows",
            Style::Classic => "Square corners, no shadows",
        }
    }
}

/// A menu of the window, open under the control it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Menu {
    /// The Style menu in the content header.
    HeaderStyle,
    /// The Style menu over a component's demo.
    PreviewStyle,
    /// The Style menu of the library.
    LibraryStyle,
    /// The Section menu of the library.
    LibrarySection,
}

pub struct Gallery {
    /// Every page, in gallery order.
    stories: Vec<Entity<StoryContainer>>,
    page: Page,
    tab: Tab,
    style: Style,
    /// The theme's radii and shadow, put back when the style returns to
    /// Clean.
    clean_look: Option<(Pixels, Pixels, bool)>,
    menu: Option<Menu>,
    /// The menu a press outside it just closed, and when: the press on the
    /// menu's own control must not open it again.
    menu_closed: Option<(Menu, std::time::Instant)>,
    collapsed: bool,
    embedded: bool,
    search_input: Entity<InputState>,
    /// The catalog category of each story, by its panel.
    categories: HashMap<EntityId, Category>,
    /// Where each story is listed, by its panel.
    shelves: HashMap<EntityId, Shelf>,
    /// The kind of each story, by its panel.
    kinds: HashMap<EntityId, Kind>,
    /// The kind of story the library shows, or every kind.
    kind_filter: Option<Kind>,
    /// The parts of the sidebar folded open.
    open: HashSet<Fold>,
    /// The result of the search the arrow keys and Enter act on.
    search_highlight: usize,
    /// Scrolls the search's list of results.
    search_scroll: ScrollHandle,
    /// Whether a press outside the search, or a page opened elsewhere, has
    /// put its results away; typing in the field brings them back.
    search_dismissed: bool,
    /// Where the search's results and their demo were last drawn.
    search_overlay_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    /// The components saved with the bookmark, by name.
    saved: HashSet<SharedString>,
    /// The library's section, or all of them.
    section: Option<Category>,
    /// Whether the library shows the saved components only.
    saved_only: bool,
    /// The tab of the install box on the Installation page.
    install_tab: usize,
    /// Scrolls the library and the documentation's pages.
    page_scroll: ScrollHandle,
    /// The app's menus and the settings menu, which the window's title bar
    /// holds in other views.
    title_menus: Option<(Entity<AppMenuBar>, AnyView)>,
    _subscriptions: Vec<Subscription>,
}

impl Gallery {
    pub fn new(init_story: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_with_mode(init_story, false, window, cx)
    }

    fn new_with_mode(
        init_story: Option<&str>,
        embedded: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search..."));
        let _subscriptions = vec![
            cx.subscribe_in(&search_input, window, |this, _, e, window, cx| match e {
                InputEvent::Change => {
                    // The results list opens on its first match.
                    this.reset_search_list();
                    cx.notify()
                }
                InputEvent::PressEnter { .. } if this.search_open(cx) => {
                    this.open_search_result(None, window, cx)
                }
                _ => {}
            }),
            // A change of theme, such as light to dark, reloads its
            // corners and shadows; the Classic style puts its own back.
            cx.observe_global::<Theme>(|this, cx| this.keep_style(cx)),
        ];
        let mut stories: Vec<Entity<StoryContainer>> = vec![
            StoryContainer::panel::<WelcomeStory>(window, cx),
            StoryContainer::panel::<AccordionStory>(window, cx),
            StoryContainer::panel::<AlertStory>(window, cx),
            StoryContainer::panel::<AlertDialogStory>(window, cx),
            StoryContainer::panel::<AppBarStory>(window, cx),
            StoryContainer::panel::<PageHeadingStory>(window, cx),
            StoryContainer::panel::<TourStory>(window, cx),
            StoryContainer::panel::<TimelineStory>(window, cx),
            StoryContainer::panel::<MeterStory>(window, cx),
            StoryContainer::panel::<LoadingOverlayStory>(window, cx),
            StoryContainer::panel::<InlineEditStory>(window, cx),
            StoryContainer::panel::<CardGridStory>(window, cx),
            StoryContainer::panel::<ImageGridStory>(window, cx),
            StoryContainer::panel::<ImageViewerStory>(window, cx),
            StoryContainer::panel::<ImageCompareStory>(window, cx),
            StoryContainer::panel::<ScaleBarStory>(window, cx),
            StoryContainer::panel::<QrCodeStory>(window, cx),
            StoryContainer::panel::<WalletStory>(window, cx),
            StoryContainer::panel::<OverlayCaptionStory>(window, cx),
            StoryContainer::panel::<AudioPlayerStory>(window, cx),
            StoryContainer::panel::<VideoPlayerStory>(window, cx),
            StoryContainer::panel::<ImageWallStory>(window, cx),
            StoryContainer::panel::<FormattedValueStory>(window, cx),
            StoryContainer::panel::<AspectRatioStory>(window, cx),
            StoryContainer::panel::<AttachmentStory>(window, cx),
            StoryContainer::panel::<AvatarStory>(window, cx),
            StoryContainer::panel::<BadgeStory>(window, cx),
            StoryContainer::panel::<BreadcrumbStory>(window, cx),
            StoryContainer::panel::<BubbleStory>(window, cx),
            StoryContainer::panel::<ButtonStory>(window, cx),
            StoryContainer::panel::<CallToActionStory>(window, cx),
            StoryContainer::panel::<CalendarStory>(window, cx),
            StoryContainer::panel::<CarouselStory>(window, cx),
            StoryContainer::panel::<ChartStory>(window, cx),
            StoryContainer::panel::<CheckboxStory>(window, cx),
            StoryContainer::panel::<CopyButtonStory>(window, cx),
            StoryContainer::panel::<CollapsibleStory>(window, cx),
            StoryContainer::panel::<ColorPickerStory>(window, cx),
            StoryContainer::panel::<ColorSwatchesStory>(window, cx),
            StoryContainer::panel::<ComboboxStory>(window, cx),
            StoryContainer::panel::<CommandStory>(window, cx),
            StoryContainer::panel::<DataTableStory>(window, cx),
            StoryContainer::panel::<DateFieldStory>(window, cx),
            StoryContainer::panel::<DatePickerStory>(window, cx),
            StoryContainer::panel::<DescriptionListStory>(window, cx),
            StoryContainer::panel::<DialogStory>(window, cx),
            StoryContainer::panel::<DiffStory>(window, cx),
            StoryContainer::panel::<DockStory>(window, cx),
            StoryContainer::panel::<DropdownButtonStory>(window, cx),
            StoryContainer::panel::<EditorStory>(window, cx),
            StoryContainer::panel::<EmptyStory>(window, cx),
            StoryContainer::panel::<FormStory>(window, cx),
            StoryContainer::panel::<GridLayoutStory>(window, cx),
            StoryContainer::panel::<GroupBoxStory>(window, cx),
            StoryContainer::panel::<HoverCardStory>(window, cx),
            StoryContainer::panel::<OverlayStory>(window, cx),
            StoryContainer::panel::<IconStory>(window, cx),
            StoryContainer::panel::<ImageStory>(window, cx),
            StoryContainer::panel::<InputStory>(window, cx),
            StoryContainer::panel::<InputGroupStory>(window, cx),
            StoryContainer::panel::<KeyHintStory>(window, cx),
            StoryContainer::panel::<LabelStory>(window, cx),
            StoryContainer::panel::<LayoutDirectionStory>(window, cx),
            StoryContainer::panel::<ListStory>(window, cx),
            StoryContainer::panel::<MenuStory>(window, cx),
            StoryContainer::panel::<MarkdownStory>(window, cx),
            StoryContainer::panel::<MarkerStory>(window, cx),
            StoryContainer::panel::<MessageStory>(window, cx),
            StoryContainer::panel::<MessageScrollerStory>(window, cx),
            StoryContainer::panel::<NativeMenuStory>(window, cx),
            StoryContainer::panel::<NotificationStory>(window, cx),
            StoryContainer::panel::<NumberInputStory>(window, cx),
            StoryContainer::panel::<OtpInputStory>(window, cx),
            StoryContainer::panel::<PaginationStory>(window, cx),
            StoryContainer::panel::<PointerInputStory>(window, cx),
            StoryContainer::panel::<PopoverStory>(window, cx),
            StoryContainer::panel::<PointingPopoverStory>(window, cx),
            StoryContainer::panel::<ProgressStory>(window, cx),
            StoryContainer::panel::<QuestionnaireStory>(window, cx),
            StoryContainer::panel::<RadioStory>(window, cx),
            StoryContainer::panel::<RatingStory>(window, cx),
            StoryContainer::panel::<ResizableStory>(window, cx),
            StoryContainer::panel::<RollingNumberStory>(window, cx),
            StoryContainer::panel::<ScrollbarStory>(window, cx),
            StoryContainer::panel::<SelectStory>(window, cx),
            StoryContainer::panel::<SeparatorStory>(window, cx),
            StoryContainer::panel::<SettingsStory>(window, cx),
            StoryContainer::panel::<DrawerStory>(window, cx),
            StoryContainer::panel::<ShimmerStory>(window, cx),
            StoryContainer::panel::<SidebarStory>(window, cx),
            StoryContainer::panel::<SkeletonStory>(window, cx),
            StoryContainer::panel::<SliderStory>(window, cx),
            StoryContainer::panel::<SpeechStory>(window, cx),
            StoryContainer::panel::<SpinnerStory>(window, cx),
            StoryContainer::panel::<StatusBarStory>(window, cx),
            StoryContainer::panel::<StepperStory>(window, cx),
            StoryContainer::panel::<SwitchStory>(window, cx),
            StoryContainer::panel::<TableStory>(window, cx),
            StoryContainer::panel::<TabsStory>(window, cx),
            StoryContainer::panel::<TagStory>(window, cx),
            StoryContainer::panel::<TextareaStory>(window, cx),
            StoryContainer::panel::<ThemeColorsStory>(window, cx),
            StoryContainer::panel::<TimeFieldStory>(window, cx),
            StoryContainer::panel::<TimePickerStory>(window, cx),
            StoryContainer::panel::<TitleBarStory>(window, cx),
            StoryContainer::panel::<ContentPanelStory>(window, cx),
            StoryContainer::panel::<ToggleStory>(window, cx),
            StoryContainer::panel::<ToolbarStory>(window, cx),
            StoryContainer::panel::<TooltipStory>(window, cx),
            StoryContainer::panel::<TreeStory>(window, cx),
            StoryContainer::panel::<TypographyStory>(window, cx),
            StoryContainer::panel::<VirtualListStory>(window, cx),
        ];
        let mut kinds: HashMap<EntityId, Kind> = stories
            .iter()
            .map(|story| (story.entity_id(), Kind::Kit))
            .collect();
        // Then every story of `isonomic-ui-extra`, which `build.rs` lists.
        let extra = crate::stories::extra::panels(window, cx);
        // And last the screens, each a whole window built from those parts.
        let screens = crate::stories::screens::panels(window, cx);
        // After them one page per duplicate set, its members side by side.
        let duplicates = crate::stories::duplicates::panels(window, cx);
        for (kind, panels) in [
            (Kind::Extra, extra),
            (Kind::Screen, screens),
            (Kind::DuplicateSet, duplicates),
        ] {
            kinds.extend(panels.iter().map(|story| (story.entity_id(), kind)));
            stories.extend(panels);
        }

        let categories: HashMap<EntityId, Category> = stories
            .iter()
            .filter_map(|story| {
                let klass = story.read(cx).story_klass.clone()?;
                Some((story.entity_id(), Category::of_story(&klass)?))
            })
            .collect();
        let shelves = stories
            .iter()
            .map(|story| {
                let key = story
                    .read(cx)
                    .story_klass
                    .as_deref()
                    .map(crate::categories::panel_key)
                    .unwrap_or_default();
                let category = categories.get(&story.entity_id()).copied();
                (story.entity_id(), Shelf::of(&key, category))
            })
            .collect();

        // A story shown on its own, as the component checks open it, leaves
        // out its documentation: the checks are about the component, and the
        // documents' controls would join its Tab order.
        if embedded {
            for story in &stories {
                story.update(cx, |story, _| story.docs = None);
            }
        }

        let mut this = Self {
            search_input,
            categories,
            shelves,
            kinds,
            kind_filter: None,
            open: Category::ALL
                .into_iter()
                .map(|category| Fold::Category(Some(category)))
                .chain([Fold::Category(None)])
                .collect(),
            search_highlight: 0,
            search_scroll: ScrollHandle::new(),
            search_dismissed: false,
            search_overlay_bounds: Default::default(),
            title_menus: None,
            saved: HashSet::new(),
            section: None,
            saved_only: false,
            install_tab: 0,
            stories,
            page: Page::Library,
            tab: Tab::Preview,
            style: Style::Clean,
            clean_look: None,
            menu: None,
            menu_closed: None,
            collapsed: false,
            embedded,
            page_scroll: ScrollHandle::new(),
            _subscriptions,
        };

        match init_story {
            Some(name) => {
                this.select_story(name, window, cx);
            }
            // An embedded gallery shows a story: the first one.
            None if embedded => this.page = Page::Story(0),
            None => {}
        }

        this
    }

    /// The place in [`Self::stories`] of the page called `name`.
    fn position(&self, name: &str, cx: &App) -> Option<usize> {
        self.stories
            .iter()
            .position(|story| story.read(cx).name.eq_ignore_ascii_case(name.trim()))
    }

    fn shelf(&self, story: &Entity<StoryContainer>) -> Shelf {
        self.shelves
            .get(&story.entity_id())
            .copied()
            .unwrap_or(Shelf::Components)
    }

    /// The stories of `shelf` the search keeps, by their place in
    /// [`Self::stories`]; the components in name order.
    fn shelf_stories(&self, shelf: Shelf, cx: &App) -> Vec<usize> {
        let mut found: Vec<usize> = (0..self.stories.len())
            .filter(|ix| self.shelf(&self.stories[*ix]) == shelf)
            .collect();
        if shelf == Shelf::Components {
            found.sort_by_cached_key(|ix| self.stories[*ix].read(cx).name.to_lowercase());
        }
        found
    }

    /// The stories whose names hold the search text: the design system's
    /// pages and the components, those whose names start with it first,
    /// then by name.
    fn search_results(&self, cx: &App) -> Vec<usize> {
        let query = self.search_input.read(cx).value().trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let mut found: Vec<(bool, String, usize)> = (0..self.stories.len())
            .filter(|ix| {
                matches!(
                    self.shelf(&self.stories[*ix]),
                    Shelf::DesignSystem | Shelf::Components
                )
            })
            .filter_map(|ix| {
                let name = self.stories[ix].read(cx).name.to_lowercase();
                story_matches(&name, &query).then(|| (!name.starts_with(&query), name, ix))
            })
            .collect();
        found.sort();
        found.into_iter().map(|(_, _, ix)| ix).collect()
    }

    pub(crate) fn command_entries(&self, cx: &App) -> Vec<CommandEntry> {
        self.stories
            .iter()
            .map(|story| component_command(story.read(cx).name.clone()))
            .collect()
    }

    /// The name of every story, in gallery order: the list the QA runs and
    /// the screenshot tests walk. The duplicate-set pages are left out,
    /// because each only shows stories this list already has.
    pub fn story_names(&self, cx: &App) -> Vec<SharedString> {
        self.stories
            .iter()
            .filter(|story| !self.is_duplicate_set(story))
            .map(|story| story.read(cx).name.clone())
            .collect()
    }

    /// Each story of [`Self::story_names`] with the file under `src/stories/`
    /// that declares it, such as `extra/approval_card.rs`, when the gallery
    /// has its source. Lets a tool tell stories apart by file rather than
    /// by their place in the list.
    pub fn story_files(&self, cx: &App) -> Vec<(SharedString, Option<&'static str>)> {
        self.stories
            .iter()
            .filter(|story| !self.is_duplicate_set(story))
            .map(|story| {
                let story = story.read(cx);
                let file = story
                    .story_klass
                    .as_deref()
                    .and_then(page::story_source)
                    .map(|(file, _, _)| file);
                (story.name.clone(), file)
            })
            .collect()
    }

    /// The name of every page, in gallery order: the stories, then the
    /// duplicate-set pages. Any of them can be shown by name.
    pub fn page_names(&self, cx: &App) -> Vec<SharedString> {
        self.stories
            .iter()
            .map(|story| story.read(cx).name.clone())
            .collect()
    }

    /// The catalog category of `story`, if the catalog places it.
    fn category_of(&self, story: &Entity<StoryContainer>) -> Option<Category> {
        self.categories.get(&story.entity_id()).copied()
    }

    fn is_duplicate_set(&self, story: &Entity<StoryContainer>) -> bool {
        self.categories.get(&story.entity_id()) == Some(&Category::DuplicateSets)
    }

    /// Shows the story called `name`; returns whether the gallery has one.
    pub fn select_story(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(ix) = self.position(name, cx) else {
            return false;
        };
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.show_story(ix, cx);
        true
    }

    /// Shows the search result at `ix` of the list, or the one highlighted,
    /// and empties the search.
    fn open_search_result(
        &mut self,
        ix: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let results = self.search_results(cx);
        let Some(story) = results.get(ix.unwrap_or(self.search_highlight)).copied() else {
            return;
        };
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.show_story(story, cx);
    }

    /// The search result whose demo shows beside the list: the highlighted
    /// one, unless it is the page on show, which draws it already.
    fn search_preview(&self, cx: &App) -> Option<usize> {
        if !self.search_open(cx) {
            return None;
        }
        self.search_results(cx)
            .get(self.search_highlight)
            .copied()
            .filter(|ix| self.page != Page::Story(*ix))
    }

    /// Moves the search's highlight `by` results, within the list.
    fn move_search_highlight(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.search_results(cx).len();
        if count == 0 {
            return;
        }
        self.search_highlight =
            (self.search_highlight as isize + by).clamp(0, count as isize - 1) as usize;
        search::scroll_to_result(&self.search_scroll, self.search_highlight);
        cx.notify();
    }

    /// Whether the search's results show: something is typed, the sidebar
    /// that holds the field shows, and they have not been put away.
    fn search_open(&self, cx: &App) -> bool {
        !self.collapsed
            && !self.search_dismissed
            && !self.search_input.read(cx).value().trim().is_empty()
    }

    /// The results list as a new search opens it: at its top, the first
    /// result highlighted.
    fn reset_search_list(&mut self) {
        self.search_highlight = 0;
        self.search_dismissed = false;
        self.search_scroll.set_offset(point(px(0.), px(0.)));
    }

    fn show_story(&mut self, ix: usize, cx: &mut Context<Self>) {
        // The story shows in the sidebar, its part open.
        match self.shelf(&self.stories[ix]) {
            Shelf::DesignSystem => {
                self.open.insert(Fold::DesignSystem);
            }
            Shelf::Components => {
                self.open
                    .insert(Fold::Category(self.category_of(&self.stories[ix])));
            }
            Shelf::Hidden | Shelf::DuplicateSet => {}
        }
        // A page opens at its top.
        self.stories[ix]
            .read(cx)
            .scroll_handle
            .set_offset(point(px(0.), px(0.)));
        self.page = Page::Story(ix);
        self.tab = Tab::Preview;
        self.menu = None;
        self.search_dismissed = true;
        cx.notify();
    }

    pub(crate) fn select_story_index(
        &mut self,
        index: isonomic_ui::component::IndexPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if index.section != 0 {
            return false;
        }
        let Some(name) = self
            .stories
            .get(index.row)
            .map(|story| story.read(cx).name.clone())
        else {
            return false;
        };
        self.select_story(&name, window, cx)
    }

    /// Puts `query` in the sidebar's search, as if typed there.
    pub fn set_search(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| {
            input.set_value(query.to_string(), window, cx)
        });
        self.reset_search_list();
        cx.notify();
    }

    /// Puts the keyboard in the sidebar's search, showing the sidebar if it
    /// is hidden.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.collapsed = false;
        self.search_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    /// The story of the panel `key` (see [`crate::categories::panel_key`]).
    fn story_of_key(&self, key: &str, cx: &App) -> Option<usize> {
        self.stories.iter().position(|story| {
            story
                .read(cx)
                .story_klass
                .as_deref()
                .is_some_and(|klass| crate::categories::panel_key(klass) == key)
        })
    }

    /// The kind of `story`.
    fn kind_of(&self, story: &Entity<StoryContainer>) -> Kind {
        self.kinds
            .get(&story.entity_id())
            .copied()
            .unwrap_or(Kind::Kit)
    }

    /// Shows the library of every component.
    pub fn show_library(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Library;
        self.menu = None;
        self.search_dismissed = true;
        self.page_scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Shows a page of the documentation.
    pub fn show_doc(&mut self, doc: DocPage, cx: &mut Context<Self>) {
        self.open.insert(match doc.group() {
            DocGroup::Docs => Fold::Docs,
            DocGroup::DesignSystem => Fold::DesignSystem,
        });
        self.page = Page::Doc(doc);
        self.menu = None;
        self.search_dismissed = true;
        self.page_scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Shows the code of the story on show instead of its demo, or the demo
    /// again.
    pub fn show_code(&mut self, code: bool, cx: &mut Context<Self>) {
        self.tab = if code { Tab::Code } else { Tab::Preview };
        self.menu = None;
        cx.notify();
    }

    /// Opens the Style menu over the demo.
    pub fn open_style_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = Some(Menu::PreviewStyle);
        cx.notify();
    }

    /// Scrolls the page on show to its end.
    pub fn scroll_to_end(&mut self, cx: &mut Context<Self>) {
        let far = point(px(0.), px(-100_000.));
        match self.page {
            Page::Story(ix) => self.stories[ix].read(cx).scroll_handle.set_offset(far),
            _ => self.page_scroll.set_offset(far),
        }
        cx.notify();
    }

    /// Shows the library on one of its tabs, by the tab's name.
    pub fn show_library_tab(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(tab) = library::LibraryTab::ALL
            .into_iter()
            .find(|tab| tab.label().eq_ignore_ascii_case(name))
        {
            self.set_library_tab(tab, cx);
        }
    }

    /// Gives the window the app's menus and the settings menu to show.
    pub(crate) fn set_title_menus(&mut self, menus: Entity<AppMenuBar>, settings: AnyView) {
        self.title_menus = Some((menus, settings));
    }

    /// Hides the sidebar, or shows it again.
    pub fn set_sidebar_hidden(&mut self, hidden: bool, cx: &mut Context<Self>) {
        self.collapsed = hidden;
        self.menu = None;
        cx.notify();
    }

    fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        if let Some((closed, at)) = self.menu_closed.take()
            && closed == menu
            && at.elapsed() < std::time::Duration::from_millis(600)
        {
            return;
        }
        self.menu = if self.menu == Some(menu) {
            None
        } else {
            Some(menu)
        };
        cx.notify();
    }

    /// Closes `menu` after a press outside it.
    fn close_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        if self.menu == Some(menu) {
            self.menu = None;
            self.menu_closed = Some((menu, std::time::Instant::now()));
            cx.notify();
        }
    }

    fn toggle_fold(&mut self, fold: Fold, cx: &mut Context<Self>) {
        if !self.open.remove(&fold) {
            self.open.insert(fold);
        }
        cx.notify();
    }

    /// Draws the stories in `style`.
    fn set_style(&mut self, style: Style, cx: &mut Context<Self>) {
        self.menu = None;
        if self.style == style {
            cx.notify();
            return;
        }
        match style {
            Style::Classic => Self::apply_classic(&mut self.clean_look, cx),
            Style::Clean => {
                if let Some((radius, radius_lg, shadow)) = self.clean_look.take() {
                    Theme::update(cx, |theme| {
                        theme.radius = radius;
                        theme.radius_lg = radius_lg;
                        theme.shadow = shadow;
                    });
                }
            }
        }
        self.style = style;
        cx.refresh_windows();
    }

    /// The Classic style's corners and shadow.
    const CLASSIC_LOOK: (Pixels, Pixels, bool) = (px(2.), px(3.), false);

    /// Draws the Classic look, keeping the theme's own in `clean_look`.
    fn apply_classic(clean_look: &mut Option<(Pixels, Pixels, bool)>, cx: &mut App) {
        let theme = cx.theme();
        let (radius, radius_lg, shadow) = Self::CLASSIC_LOOK;
        // A theme change reloads only what its file sets; a value still at
        // the Classic one was not reloaded, so the kept one stands.
        let kept = clean_look.unwrap_or((theme.radius, theme.radius_lg, theme.shadow));
        *clean_look = Some((
            if theme.radius != radius {
                theme.radius
            } else {
                kept.0
            },
            if theme.radius_lg != radius_lg {
                theme.radius_lg
            } else {
                kept.1
            },
            if theme.shadow != shadow {
                theme.shadow
            } else {
                kept.2
            },
        ));
        Theme::update(cx, |theme| {
            theme.radius = radius;
            theme.radius_lg = radius_lg;
            theme.shadow = shadow;
        });
    }

    /// After the theme changed, draws the Classic look again if that style
    /// is chosen and the change put the theme's own look back.
    fn keep_style(&mut self, cx: &mut Context<Self>) {
        if self.style != Style::Classic {
            return;
        }
        let theme = cx.theme();
        if (theme.radius, theme.radius_lg, theme.shadow) != Self::CLASSIC_LOOK {
            Self::apply_classic(&mut self.clean_look, cx);
            cx.notify();
        }
    }

    /// Switches the whole window to the light or the dark theme.
    fn set_mode(mode: ThemeMode, window: &mut Window, cx: &mut App) {
        Theme::change(mode, Some(window), cx);
        cx.refresh_windows();
    }

    pub fn view(init_story: Option<&str>, window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(init_story, window, cx))
    }

    /// How many of the gallery's stories carry their documentation.
    #[cfg(test)]
    pub(crate) fn documented_stories(&self, cx: &App) -> usize {
        self.stories
            .iter()
            .filter(|story| story.read(cx).docs.is_some())
            .count()
    }

    pub fn embedded_view(story: &str, window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new_with_mode(Some(story), true, window, cx))
    }
}

/// The room around the window's panel, and its corners.
const PANEL_INSET: Pixels = px(8.);
const PANEL_RADIUS: Pixels = px(18.);

/// The sidebar's width.
const SIDEBAR_WIDTH: Pixels = px(256.);

impl Gallery {
    /// The width inside the panel that holds the page: the window less the
    /// sidebar, the panel's insets and its edge.
    fn panel_width(&self, window: &Window) -> Pixels {
        window.viewport_size().width
            - if self.collapsed {
                PANEL_INSET * 2.
            } else {
                SIDEBAR_WIDTH + PANEL_INSET
            }
            - px(2.)
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.embedded {
            let story = match self.page {
                Page::Story(ix) => self.stories.get(ix).cloned(),
                _ => None,
            };
            return div()
                .id("embedded-story")
                .size_full()
                .when_some(story, |this, story| this.child(story))
                .into_any_element();
        }

        let chrome = Chrome::of(cx);
        let body = match self.page {
            Page::Library => self.render_library(&chrome, window, cx).into_any_element(),
            Page::Doc(doc) => self.render_doc(doc, &chrome, cx).into_any_element(),
            Page::Story(ix) => self
                .render_story(ix, &chrome, window, cx)
                .into_any_element(),
        };

        // The page sits on a panel of its own: inset from the window's
        // edges, its corners rounded, on the colour of the sidebar.
        let panel = v_flex()
            .id("content-panel")
            .when(cfg!(test), |this| {
                this.debug_selector(|| "content-panel".into())
            })
            .size_full()
            .overflow_hidden()
            .bg(chrome.panel)
            .rounded(PANEL_RADIUS)
            .border_1()
            .border_color(chrome.panel_border)
            .child(self.render_header(&chrome, window, cx))
            .child(div().flex_1().min_h_0().child(body));

        v_flex()
            .id("playground")
            .key_context("Playground")
            .on_action(
                cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)),
            )
            .size_full()
            .bg(chrome.window)
            .font_family(chrome::SANS)
            .child(self.render_window_bar(&chrome, window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(!self.collapsed, |this| {
                        this.child(self.render_sidebar(&chrome, window, cx))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .pt(px(8.))
                            .pr(PANEL_INSET)
                            .pb(PANEL_INSET)
                            .when(self.collapsed, |this| this.pl(PANEL_INSET))
                            .child(panel),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
