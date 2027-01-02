// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::chrome::Chrome;
use super::library::LibraryTab;
use super::*;
#[allow(unused_imports)]
use core::prelude::v1::test;

#[test]
fn component_command_uses_story_name() {
    assert!(matches!(component_command("Button"), CommandEntry::Item(_)));
}

#[test]
fn the_search_text_narrows_by_name_in_any_case() {
    assert!(story_matches("Date Picker", "picker"));
    assert!(story_matches("Date Picker", "date p"));
    assert!(!story_matches("Date Picker", "button"));
}

#[test]
fn the_design_pages_sit_under_design_system() {
    for key in ["theme_colors", "typography", "icon"] {
        assert_eq!(Shelf::of(key, None), Shelf::DesignSystem);
    }
    assert_eq!(Shelf::of("welcome", None), Shelf::Hidden);
    assert_eq!(
        Shelf::of("button", Some(Category::ButtonsActions)),
        Shelf::Components
    );
    assert_eq!(
        Shelf::of("buttons_set", Some(Category::DuplicateSets)),
        Shelf::DuplicateSet
    );
}

#[test]
fn every_story_has_its_source() {
    for (name, file, _, source) in crate::STORY_SOURCES {
        assert!(name.ends_with("Story"), "{name}");
        assert!(file.ends_with(".rs"), "{file}");
        assert!(
            source.contains(&format!("pub struct {name}")),
            "{file} declares {name}"
        );
    }
    assert!(page::story_source("ButtonStory").is_some());
}

/// The window tests build the whole gallery, which draws deeper than a test
/// thread's stack allows in a debug build, so each runs on a thread with the
/// room an application's main thread has.
fn on_big_stack(test: fn(&mut TestAppContext)) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let mut cx = TestAppContext::single();
            // `crate::init` without the translations, which a process can
            // extend only once and another test already does.
            cx.update(|cx| {
                isonomic_ui::init(cx);
                crate::AppState::init(cx);
                crate::themes::init(cx);
                crate::stories::init(cx);
                cx.bind_keys([KeyBinding::new("ctrl-k", FocusSearch, None)]);
            });
            test(&mut cx);
            cx.quit();
        })
        .expect("the test thread starts")
        .join()
        .expect("the test passes");
}

/// Opens the gallery in a window of its own, as the app does.
fn open_gallery(cx: &mut TestAppContext) -> (Entity<Gallery>, VisualTestContext) {
    let (handle, gallery) = cx
        .update(|cx| {
            isonomic_ui::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Default::default(),
                        size: size(px(1280.), px(832.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| Gallery::view(None, window, cx),
            )
        })
        .expect("the window opens");
    (gallery, VisualTestContext::from_window(handle, cx))
}

#[test]
fn registering_stories_leaves_focus_to_the_host() {
    #[derive(Clone, Copy)]
    enum Choice {
        Empty,
        Before,
        After,
    }

    struct Host {
        owner: FocusHandle,
        body: FocusHandle,
        gallery: Entity<Gallery>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().track_focus(&self.owner).child(
                div()
                    .size_full()
                    .track_focus(&self.body)
                    .child(self.gallery.clone()),
            )
        }
    }

    on_big_stack(|cx| {
        for choice in [Choice::Empty, Choice::Before, Choice::After] {
            let (window, host) = cx
                .update(|cx| {
                    isonomic_ui::open_window(Default::default(), cx, |window, cx| {
                        let owner = cx.focus_handle().tab_stop(false);
                        let body = cx.focus_handle().tab_stop(false);
                        if matches!(choice, Choice::Before) {
                            window.focus(&owner, cx);
                        }
                        let gallery = Gallery::embedded_view("Score rating", window, cx);
                        if matches!(choice, Choice::After) {
                            window.focus(&owner, cx);
                        }
                        cx.new(|_| Host {
                            owner,
                            body,
                            gallery,
                        })
                    })
                })
                .expect("the host opens");
            let mut visual = VisualTestContext::from_window(window, cx);
            visual.run_until_parked();
            visual.update(|window, cx| {
                window.draw(cx).clear(cx);
                if matches!(choice, Choice::Empty) {
                    assert!(window.focused(cx).is_none());
                    window.focus_next(cx);
                    assert!(host.read(cx).body.contains_focused(window, cx));
                } else {
                    assert!(host.read(cx).owner.is_focused(window));
                }
            });
        }
    });
}

fn names(gallery: &Entity<Gallery>, ixs: &[usize], cx: &mut VisualTestContext) -> Vec<String> {
    gallery.read_with(cx, |gallery, cx| {
        ixs.iter()
            .map(|ix| gallery.stories[*ix].read(cx).name.to_string())
            .collect()
    })
}

#[test]
fn the_search_lists_its_results_in_order() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        gallery.update_in(cx, |gallery, window, cx| {
            gallery.set_search("but", window, cx)
        });
        let results = gallery.read_with(cx, |gallery, cx| gallery.search_results(cx));
        assert!(results.len() > 3, "{results:?}");
        let found = names(&gallery, &results, cx);
        let lower: Vec<String> = found.iter().map(|name| name.to_lowercase()).collect();

        // Every result holds the text; those that start with it come first,
        // each part in name order.
        assert!(lower.iter().all(|name| name.contains("but")), "{found:?}");
        let starts = lower
            .iter()
            .take_while(|name| name.starts_with("but"))
            .count();
        assert!(starts > 0, "{found:?}");
        assert!(lower[starts..].iter().all(|name| !name.starts_with("but")));
        assert!(lower[..starts].is_sorted(), "{found:?}");
        assert!(lower[starts..].is_sorted(), "{found:?}");

        // The welcome page and the duplicate sets are never results, though
        // a duplicate set's name may hold the text.
        gallery.read_with(cx, |gallery, _| {
            for ix in &results {
                let shelf = gallery.shelf(&gallery.stories[*ix]);
                assert!(
                    matches!(shelf, Shelf::Components | Shelf::DesignSystem),
                    "{shelf:?}"
                );
            }
        });
        gallery.update_in(cx, |gallery, window, cx| {
            gallery.set_search("welcome", window, cx)
        });
        let welcome = gallery.read_with(cx, |gallery, cx| gallery.search_results(cx));
        assert!(
            names(&gallery, &welcome, cx)
                .iter()
                .all(|name| name != "Welcome")
        );

        // No text, no results.
        gallery.update_in(cx, |gallery, window, cx| {
            gallery.set_search("  ", window, cx)
        });
        assert!(gallery.read_with(cx, |gallery, cx| gallery.search_results(cx).is_empty()));
    });
}

#[test]
fn the_keyboard_walks_the_search_results() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        cx.run_until_parked();

        // Typing in the search fills it and opens the list on its first
        // result.
        gallery.update_in(cx, |gallery, window, cx| gallery.focus_search(window, cx));
        cx.simulate_input("but");
        cx.run_until_parked();
        let count = gallery.read_with(cx, |gallery, cx| {
            assert_eq!(gallery.search_input.read(cx).value(), "but");
            assert_eq!(gallery.search_highlight, 0);
            gallery.search_results(cx).len()
        });
        assert!(count > 2);

        // The arrows move the highlight and stop at either end.
        cx.simulate_keystrokes("down down");
        assert_eq!(
            gallery.read_with(cx, |gallery, _| gallery.search_highlight),
            2
        );
        cx.simulate_keystrokes("up up up up");
        assert_eq!(
            gallery.read_with(cx, |gallery, _| gallery.search_highlight),
            0
        );
        gallery.update(cx, |gallery, cx| gallery.move_search_highlight(1000, cx));
        assert_eq!(
            gallery.read_with(cx, |gallery, _| gallery.search_highlight),
            count - 1
        );

        // A change of the text opens the list on its first result again.
        cx.simulate_input("t");
        cx.run_until_parked();
        assert_eq!(
            gallery.read_with(cx, |gallery, _| gallery.search_highlight),
            0
        );

        // Enter opens the highlighted result and empties the search.
        cx.simulate_keystrokes("down");
        let wanted = gallery.read_with(cx, |gallery, cx| gallery.search_results(cx)[1]);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        gallery.read_with(cx, |gallery, cx| {
            assert_eq!(gallery.page, Page::Story(wanted));
            assert!(gallery.search_input.read(cx).value().is_empty());
        });

        // Escape clears the search and leaves the page as it is.
        cx.simulate_keystrokes("ctrl-k");
        cx.simulate_input("dialog");
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        gallery.read_with(cx, |gallery, cx| {
            assert!(gallery.search_input.read(cx).value().is_empty());
            assert_eq!(gallery.page, Page::Story(wanted));
        });
    });
}

#[test]
fn the_panel_is_inset_from_the_window() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let panel = cx
            .debug_bounds("content-panel")
            .expect("the panel is drawn");
        let search = cx
            .debug_bounds("sidebar-search")
            .expect("the search is drawn");
        let (size, chrome, quads) = cx.update(|window, cx| {
            (
                window.viewport_size(),
                Chrome::of(cx),
                window.painted_quads(),
            )
        });

        // Beside the sidebar, the panel stands off the window's right and
        // bottom edges by the inset, on its own fill.
        assert_eq!(panel.left(), SIDEBAR_WIDTH);
        assert_eq!(panel.right(), size.width - PANEL_INSET);
        assert_eq!(panel.bottom(), size.height - PANEL_INSET);
        assert!(search.right() <= panel.left(), "{search:?} {panel:?}");
        let scale = cx.update(|window, _| window.scale_factor());
        let fill = quads.iter().find(|quad| {
            let b = quad.bounds;
            (b.origin.x.as_f32() / scale - f32::from(panel.left())).abs() < 0.5
                && (b.size.width.as_f32() / scale - f32::from(panel.size.width)).abs() < 0.5
                && quad.background == Background::from(chrome.panel)
        });
        assert!(fill.is_some(), "the panel is on its fill");
        assert!(
            quads
                .iter()
                .any(|quad| quad.background == Background::from(chrome.window)),
            "the window is on its own fill"
        );

        // With the sidebar hidden, the panel takes the inset on its left too.
        gallery.update(cx, |gallery, cx| gallery.set_sidebar_hidden(true, cx));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let panel = cx
            .debug_bounds("content-panel")
            .expect("the panel is drawn");
        assert_eq!(panel.left(), PANEL_INSET);
    });
}

#[test]
fn a_component_page_ends_with_related_components() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        let button = gallery.update_in(cx, |gallery, window, cx| {
            assert!(gallery.select_story("Button", window, cx));
            gallery
                .position("Button", cx)
                .expect("the gallery has a button")
        });
        gallery.read_with(cx, |gallery, cx| {
            // The Button card shows a small demo of its own.
            assert!(gallery.stories[button].read(cx).card_preview.is_some());
            let related = gallery.related_stories(button, cx);
            assert_eq!(related.len(), related::RELATED_COUNT);
            let category = gallery.category_of(&gallery.stories[button]);
            for ix in &related {
                assert_ne!(*ix, button);
                assert_eq!(gallery.category_of(&gallery.stories[*ix]), category);
                assert_eq!(gallery.shelf(&gallery.stories[*ix]), Shelf::Components);
            }
            // A page with no category, such as a design page, has none.
            let colors = gallery
                .story_of_key("theme_colors", cx)
                .expect("the colors page");
            assert!(gallery.related_stories(colors, cx).is_empty());
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    });
}

#[test]
fn the_library_tabs_split_the_components_by_kind() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        gallery.update(cx, |gallery, cx| {
            let count = |gallery: &Gallery, tab, cx: &App| gallery.library_tab_count(tab, cx);
            let all = count(gallery, LibraryTab::All, cx);
            let kit = count(gallery, LibraryTab::Components, cx);
            let extra = count(gallery, LibraryTab::AgentComponents, cx);
            let screens = count(gallery, LibraryTab::Screens, cx);
            assert!(kit > 0 && extra > 0 && screens > 0);
            assert_eq!(all, kit + extra + screens);
            assert!(count(gallery, LibraryTab::DuplicateSets, cx) > 0);
            assert_eq!(count(gallery, LibraryTab::Saved, cx), 0);

            gallery.saved.insert("Button".into());
            assert_eq!(count(gallery, LibraryTab::Saved, cx), 1);

            for tab in LibraryTab::ALL {
                gallery.set_library_tab(tab, cx);
                assert_eq!(gallery.library_tab(), tab);
                assert_eq!(gallery.page, Page::Library);
            }
        });
    });
}

#[test]
fn the_classic_style_keeps_its_corners_across_light_and_dark() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        let look = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let theme = cx.theme();
                (theme.radius, theme.radius_lg, theme.shadow)
            })
        };
        let clean = look(cx);
        gallery.update(cx, |gallery, cx| gallery.set_style(Style::Classic, cx));
        assert_eq!(look(cx), Gallery::CLASSIC_LOOK);

        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            cx.update(|window, cx| Gallery::set_mode(mode, window, cx));
            cx.run_until_parked();
            assert_eq!(look(cx), Gallery::CLASSIC_LOOK, "after {mode:?}");
        }

        gallery.update(cx, |gallery, cx| gallery.set_style(Style::Clean, cx));
        assert_eq!(look(cx), clean);
    });
}

#[test]
fn every_page_of_the_documentation_draws() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        for doc in DocPage::DOCS.into_iter().chain(DocPage::DESIGN) {
            let next = docs::next_pages(doc);
            assert_eq!(next.len(), 3, "{doc:?}");
            assert!(!next.contains(&doc), "{doc:?}");
            gallery.update(cx, |gallery, cx| gallery.show_doc(doc, cx));
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            gallery.read_with(cx, |gallery, _| {
                assert_eq!(gallery.page, Page::Doc(doc));
                let fold = match doc.group() {
                    DocGroup::Docs => Fold::Docs,
                    DocGroup::DesignSystem => Fold::DesignSystem,
                };
                assert!(gallery.open.contains(&fold), "{doc:?}");
            });
        }
        // The design system's stories are found by their keys.
        gallery.read_with(cx, |gallery, cx| {
            for key in ["theme_colors", "typography", "icon"] {
                assert!(gallery.story_of_key(key, cx).is_some(), "{key}");
            }
        });
    });
}

#[test]
fn the_search_results_follow_the_highlight_and_go_away_on_a_press_elsewhere() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        cx.run_until_parked();
        let draw = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };

        gallery.update_in(cx, |gallery, window, cx| gallery.focus_search(window, cx));
        cx.simulate_input("e");
        draw(cx);
        let count = gallery.read_with(cx, |gallery, cx| {
            assert!(gallery.search_open(cx));
            gallery.search_results(cx).len()
        });
        assert!(count > 20, "{count}");

        // Walking down the list scrolls it, so the highlight stays in view.
        for _ in 0..15 {
            cx.simulate_keystrokes("down");
            draw(cx);
        }
        gallery.read_with(cx, |gallery, _| {
            assert_eq!(gallery.search_highlight, 15);
            let view = f32::from(gallery.search_scroll.bounds().size.height);
            let at = -f32::from(gallery.search_scroll.offset().y);
            assert!(at > 0., "the list scrolled");
            let top = search::FIRST_RESULT_TOP + 15. * (search::RESULT_HEIGHT + search::RESULT_GAP);
            let bottom = top + search::RESULT_HEIGHT;
            assert!(top >= at && bottom <= at + view, "{top} in {at}+{view}");
        });
        // And back up.
        for _ in 0..15 {
            cx.simulate_keystrokes("up");
            draw(cx);
        }
        gallery.read_with(cx, |gallery, _| {
            assert_eq!(gallery.search_highlight, 0);
            assert_eq!(gallery.search_scroll.offset().y, px(0.));
        });

        // A click on a result after the arrows, with the pointer still,
        // opens it.
        let list = cx.debug_bounds("search-results").expect("the list");
        let pitch = search::RESULT_HEIGHT + search::RESULT_GAP;
        let row = |n: usize| {
            point(
                list.center().x,
                list.top() + px(search::FIRST_RESULT_TOP + n as f32 * pitch + 20.),
            )
        };
        cx.simulate_mouse_move(row(1), None, Modifiers::default());
        draw(cx);
        cx.simulate_keystrokes("down down");
        draw(cx);
        let wanted = gallery.read_with(cx, |gallery, cx| gallery.search_results(cx)[1]);
        cx.simulate_click(row(1), Modifiers::default());
        draw(cx);
        gallery.read_with(cx, |gallery, cx| {
            assert_eq!(gallery.page, Page::Story(wanted));
            assert!(gallery.search_input.read(cx).value().is_empty());
        });
        gallery.update_in(cx, |gallery, window, cx| {
            gallery.set_search("e", window, cx)
        });
        draw(cx);

        // A press on the page puts the results away and keeps the text.
        let panel = cx.debug_bounds("content-panel").expect("the panel");
        let elsewhere = point(panel.right() - px(40.), panel.bottom() - px(40.));
        cx.simulate_mouse_move(elsewhere, None, Modifiers::default());
        cx.simulate_click(elsewhere, Modifiers::default());
        draw(cx);
        gallery.read_with(cx, |gallery, cx| {
            assert!(!gallery.search_open(cx));
            assert_eq!(gallery.search_input.read(cx).value(), "e");
        });
        // Hidden results take no arrows and no Enter.
        let page = gallery.read_with(cx, |gallery, _| gallery.page);
        cx.simulate_keystrokes("down enter");
        draw(cx);
        gallery.read_with(cx, |gallery, cx| {
            assert_eq!(gallery.search_highlight, 0);
            assert_eq!(gallery.page, page);
            assert_eq!(gallery.search_input.read(cx).value(), "e");
        });

        // A press in the field brings them back.
        let field = cx.debug_bounds("sidebar-search").expect("the field");
        cx.simulate_mouse_move(field.center(), None, Modifiers::default());
        cx.simulate_click(field.center(), Modifiers::default());
        draw(cx);
        assert!(gallery.read_with(cx, |gallery, cx| gallery.search_open(cx)));

        // Opening a page elsewhere puts them away too, and so does hiding
        // the sidebar, which also closes an open menu.
        gallery.update(cx, |gallery, cx| gallery.show_doc(DocPage::Theming, cx));
        assert!(!gallery.read_with(cx, |gallery, cx| gallery.search_open(cx)));
        cx.simulate_input("x");
        draw(cx);
        assert!(gallery.read_with(cx, |gallery, cx| gallery.search_open(cx)));
        gallery.update(cx, |gallery, cx| {
            gallery.open_style_menu(cx);
            gallery.set_sidebar_hidden(true, cx);
        });
        gallery.read_with(cx, |gallery, cx| {
            assert!(!gallery.search_open(cx));
            assert_eq!(gallery.menu, None);
        });
    });
}

#[test]
fn header_style_picker_works_with_or_without_the_sidebar() {
    on_big_stack(|cx| {
        let (gallery, mut visual) = open_gallery(cx);
        let cx = &mut visual;
        let draw = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        for (width, hidden, choice) in [
            (1280., false, Style::Classic),
            (480., false, Style::Clean),
            (768., false, Style::Classic),
            (480., true, Style::Clean),
        ] {
            gallery.update(cx, |gallery, cx| gallery.set_sidebar_hidden(hidden, cx));
            cx.simulate_resize(size(px(width), px(832.)));
            draw(cx);
            let panel = cx.debug_bounds("content-panel").unwrap();
            let picker = cx.debug_bounds("header-style").unwrap();
            let link = cx.debug_bounds("header-repository").unwrap();
            assert!(picker.left() >= panel.left() + px(28.));
            assert!(picker.right() < link.left() && link.right() <= panel.right());
            assert_eq!(picker.center().y, link.center().y);
            cx.simulate_click(picker.center(), Modifiers::default());
            draw(cx);
            gallery.read_with(cx, |gallery, _| {
                assert_eq!(gallery.menu, Some(Menu::HeaderStyle))
            });
            let option = cx.debug_bounds(choice.label()).unwrap();
            assert!(option.top() >= picker.bottom() && option.right() <= px(width));
            cx.simulate_click(option.center(), Modifiers::default());
            draw(cx);
            gallery.read_with(cx, |gallery, _| {
                assert_eq!(gallery.style, choice);
                assert_eq!(gallery.menu, None);
            });
        }
    });
}
