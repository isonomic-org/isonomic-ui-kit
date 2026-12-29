// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages under Docs say.

use super::docs::{Block, Code, DocPage, Owned, Plain, Strong};
use super::*;

/// The shortcut that reaches the search, as this platform writes it.
pub(super) fn search_shortcut() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘K"
    } else {
        "Ctrl K"
    }
}

pub(super) fn blocks(doc: DocPage, cx: &App) -> Vec<Block> {
    match doc {
        DocPage::Introduction => introduction(),
        DocPage::Installation => installation(),
        DocPage::Theming => theming(cx),
        DocPage::Accessibility => accessibility(),
        DocPage::UsingWithAi => using_with_ai(),
        DocPage::AgentComponents => agent_components(),
        DocPage::Changelog => changelog(),
        _ => Vec::new(),
    }
}

fn introduction() -> Vec<Block> {
    vec![
        Block::Heading("What Isonomic UI is"),
        Block::Paragraph(vec![Plain(
            "Isonomic UI is a library of interface components for native Rust apps, with live \
             demos and source you can read. You add it with Cargo – one crate brings every \
             component and the theme – and each component is a Rust type you build in code.",
        )]),
        Block::Paragraph(vec![Plain(
            "Every demo in this Playground runs the same code an app runs, so the keyboard \
             behavior, states and motion you try on a page are exactly what you get.",
        )]),
        Block::Heading("How it is organized"),
        Block::Paragraph(vec![
            Plain("The library has four parts. "),
            Strong("isonomic-ui"),
            Plain(" is the one crate an app depends on. "),
            Strong("Components"),
            Plain(" are the styled parts and the theme. "),
            Strong("Base"),
            Plain(" is the behavior under them: text editing, focus, overlays and accessibility. "),
            Strong("Extra"),
            Plain(
                " holds the components for agent and assistant apps. All of them are grouped \
                 by what they do; pick a category in the sidebar to see them.",
            ),
        ]),
        Block::CategoryTable,
        Block::Heading("Reading a component page"),
        Block::Paragraph(vec![Plain(
            "Every component page follows the same order, so you can jump straight to what you \
             need:",
        )]),
        Block::Bullets(vec![
            vec![Plain(
                "Preview and Code – try it, then read the exact source of the demo. The reset \
                 button starts the demo again.",
            )],
            vec![Plain(
                "Install – the one command that adds the crate the component is in.",
            )],
            vec![Plain(
                "The documentation under the demo – usage, examples and the API, each part \
                 opening on its own.",
            )],
            vec![Plain(
                "Related – cards for the components that do a similar job, at the foot of the \
                 page.",
            )],
        ]),
        Block::Paragraph(vec![
            Plain("Press "),
            Code(search_shortcut()),
            Plain(" anywhere to search."),
        ]),
        Block::Heading("Open source"),
        Block::Paragraph(vec![Plain(
            "Every component can be used in any project under the GPL-3.0-or-later licence: \
             its demo, its documentation and its source are open to everyone in the \
             repository.",
        )]),
    ]
}

fn installation() -> Vec<Block> {
    let repository = crate::doc_sections::REPOSITORY;
    vec![
        Block::Heading("Requirements"),
        Block::Paragraph(vec![
            Plain("A Rust toolchain for edition 2024. On Linux, the system libraries GPUI draws with: "),
            Code("script/bootstrap"),
            Plain(" in the repository installs them. The library brings its own fonts and icons, so it needs no other package."),
        ]),
        Block::Heading("1. Add the crate"),
        Block::Lead("Cargo adds the library from its repository. No further setup is needed."),
        Block::InstallBox,
        Block::Paragraph(vec![Plain(
            "GPUI's macros look for the isonomic-ui crate through a copy of them, so add this \
             patch to the app's Cargo.toml as well:",
        )]),
        Block::Code(
            Some("Cargo.toml"),
            format!("[patch.crates-io]\ngpui-pre-macros = {{ git = \"{repository}\" }}"),
        ),
        Block::Heading("2. Open a window"),
        Block::Lead("Start the application, set the library up, and open a window with a view of your own."),
        Block::Code(
            Some("src/main.rs"),
            "use isonomic_ui::*;\n\nstruct Hello;\n\nimpl Render for Hello {\n    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {\n        div().child(\"Hello, World!\")\n    }\n}\n\nfn main() {\n    isonomic_ui::application().run(|cx| {\n        isonomic_ui::init(cx);\n        isonomic_ui::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Hello))\n            .expect(\"failed to open window\");\n    });\n}".into(),
        ),
        Block::Heading("Optional: a local copy"),
        Block::Lead("Work on the library and an app side by side by pointing Cargo at a checkout instead of the repository."),
        Block::Code(
            Some("Cargo.toml"),
            "[dependencies]\nisonomic-ui = { path = \"../isonomic-ui-kit/crates/ui\" }".into(),
        ),
        Block::Heading("Agent components"),
        Block::Lead("The components for agent and assistant apps are a crate of their own, added the same way."),
        Block::Code(None, format!("cargo add isonomic-ui-extra --git {repository}")),
        Block::Paragraph(vec![
            Plain("Every component page names the crate it is in in its install line, so "),
            Strong("Copy"),
            Plain(" there always gives the right command."),
        ]),
    ]
}

fn theming(cx: &App) -> Vec<Block> {
    let theme = cx.theme();
    let ms = |duration: std::time::Duration| format!("{}ms", duration.as_millis());
    let rows = vec![
        vec![
            "font_family".to_string(),
            "Interface text: labels, controls, headings".to_string(),
            theme.font_family.to_string(),
        ],
        vec![
            "mono_font_family".to_string(),
            "Code, keys and tabular figures".to_string(),
            theme.mono_font_family.to_string(),
        ],
        vec![
            "serif_font_family".to_string(),
            "Long-form reading, set by the app".to_string(),
            theme.serif_font_family.to_string(),
        ],
        vec![
            "font_size".to_string(),
            "The base size every rem is counted in".to_string(),
            format!("{}px", f32::from(theme.font_size)),
        ],
        vec![
            "radius".to_string(),
            "Controls: buttons, inputs, tags, menu items".to_string(),
            format!("{}px", f32::from(theme.radius)),
        ],
        vec![
            "radius_lg".to_string(),
            "Containers: cards, popovers, dialogs".to_string(),
            format!("{}px", f32::from(theme.radius_lg)),
        ],
        vec![
            "shadow".to_string(),
            "Whether raised surfaces cast a shadow".to_string(),
            theme.shadow.to_string(),
        ],
        vec![
            "focus_ring".to_string(),
            "Whether keyboard focus draws a ring outside".to_string(),
            theme.focus_ring.to_string(),
        ],
        vec![
            "motion.duration_fast".to_string(),
            "Hover and press fades".to_string(),
            ms(theme.motion.duration_fast),
        ],
        vec![
            "motion.duration_normal".to_string(),
            "Menus and popovers opening".to_string(),
            ms(theme.motion.duration_normal),
        ],
    ];
    vec![
        Block::Heading("Theme values"),
        Block::Paragraph(vec![
            Plain("Set your look once and every component follows. The theme, "),
            Code("Theme"),
            Plain(
                ", holds the values every component reads – colours, type, corners, shadows and \
                 motion. Anything you leave alone keeps the Isonomic UI default, so nothing \
                 changes until you set it. The values in force right now:",
            ),
        ]),
        Block::Table(vec!["Value", "Used for", "In force"], rows),
        Block::Paragraph(vec![
            Strong("Set colours for dark mode too. "),
            Plain("The theme keeps a light and a dark set of colours side by side; a colour set only on one of them leaves the other as it was. Type, corners and motion need no dark value."),
        ]),
        Block::Code(
            Some("src/theme.rs"),
            "use isonomic_ui::component::{Theme, ThemeMode};\nuse isonomic_ui::{App, px};\n\nfn brand(cx: &mut App) {\n    Theme::update(cx, |theme| {\n        theme.radius = px(8.);\n        theme.radius_lg = px(12.);\n    });\n    Theme::change(ThemeMode::Dark, None, cx);\n}".into(),
        ),
        Block::Heading("Theme file"),
        Block::Paragraph(vec![Plain(
            "Start from a theme file: JSON that names a light and a dark theme, each with its \
             mode, its corners and its colours. Load it once at start-up; the registry then \
             lists it next to the built-in themes.",
        )]),
        Block::Code(
            Some("themes/brand.json"),
            "{\n  \"name\": \"Brand\",\n  \"themes\": [\n    {\n      \"name\": \"Brand Light\",\n      \"mode\": \"light\",\n      \"radius\": 8,\n      \"radius.lg\": 12,\n      \"colors\": { \"primary.background\": \"#4f46e5\" }\n    }\n  ]\n}".into(),
        ),
        Block::Code(
            Some("src/main.rs"),
            "isonomic_ui::component::ThemeRegistry::global_mut(cx)\n    .load_themes_from_str(include_str!(\"../themes/brand.json\"))\n    .expect(\"the theme file is valid\");".into(),
        ),
        Block::Heading("Named colours"),
        Block::Paragraph(vec![Plain(
            "Every component draws from the theme's named colours, so they never clash with an \
             app's own. A few of them, and what they colour:",
        )]),
        Block::Table(
            vec!["Colour", "Used for"],
            [
                ("background", "The window and the panels on it"),
                ("foreground", "Text and icons in full ink"),
                ("border", "Outlines and rules"),
                ("input.border", "The edge of text fields"),
                ("accent.background", "Hover and selected fills"),
                ("danger.background", "Destructive actions and errors"),
                ("chart.1 – chart.5", "The data palette of charts"),
            ]
            .into_iter()
            .map(|(name, used)| vec![name.to_string(), used.to_string()])
            .collect(),
        ),
        Block::Paragraph(vec![Plain(
            "The full list sits in the theme's default file, next to the code of the theme.",
        )]),
        Block::Heading("Bring your own brand"),
        Block::Paragraph(vec![
            Plain("Set colours in code where a file is too much: "),
            Code("Theme::update"),
            Plain(" changes the theme in force, and every window draws again with it."),
        ]),
        Block::Code(
            Some("src/theme.rs"),
            "Theme::update(cx, |theme| {\n    theme.colors.primary = rgb(0x4f46e5).into();\n    theme.colors.ring = rgb(0x4f46e5).into();\n});".into(),
        ),
        Block::Heading("Dark mode"),
        Block::Paragraph(vec![
            Plain("Dark mode is built in: "),
            Code("Theme::change(ThemeMode::Dark, …)"),
            Plain(" switches every component at once, and "),
            Code("cx.theme().is_dark()"),
            Plain(" tells a view which one is in force. This Playground switches with the sun and the moon at the top of the panel."),
        ]),
        Block::Heading("Styles"),
        Block::Paragraph(vec![
            Plain("This Playground draws its demos in two styles. "),
            Strong("Clean"),
            Plain(" is the theme as it ships: rounded corners and soft shadows. "),
            Strong("Classic"),
            Plain(" sets the corners to two pixels and turns the shadows off – values any app can set the same way."),
        ]),
        Block::Paragraph(vec![Owned(format!(
            "The style in force: corners of {}px and {}px, shadows {}.",
            f32::from(theme.radius),
            f32::from(theme.radius_lg),
            if theme.shadow { "on" } else { "off" }
        ))]),
    ]
}

fn accessibility() -> Vec<Block> {
    vec![
        Block::Heading("Principles"),
        Block::Bullets(vec![
            vec![Plain(
                "Real controls first – a button is a Button, a field an Input – so focus and \
                 the keyboard work without extra wiring.",
            )],
            vec![Plain(
                "A visible focus ring for keyboard users only: a click or a tap never shows it.",
            )],
            vec![Plain(
                "Every text colour meets 4.5:1 against the surface it sits on, in light and in \
                 dark.",
            )],
            vec![Plain(
                "Anything that can be pressed shows the pointing hand and answers the hover and \
                 the press; a disabled control shows the arrow.",
            )],
        ]),
        Block::Heading("Keyboard"),
        Block::Paragraph(vec![Plain(
            "Each component page lists its keyboard interactions. As a rule, Tab moves focus, \
             Enter and Space activate, the arrow keys move within a list, a menu or a group, \
             and Escape closes or clears.",
        )]),
        Block::Paragraph(vec![
            Plain("In this Playground, "),
            Code(search_shortcut()),
            Plain(
                " reaches the search, the arrow keys move through what it finds, Enter opens it and Escape clears it.",
            ),
        ]),
        Block::Heading("Reduced motion"),
        Block::Paragraph(vec![
            Plain(
                "All motion follows the system's reduced-motion setting, which components read with ",
            ),
            Code("cx.reduce_motion()"),
            Plain(
                ". Transitions become instant and loops stop, without losing any change of state.",
            ),
        ]),
    ]
}

fn using_with_ai() -> Vec<Block> {
    vec![
        Block::Heading("Component pages"),
        Block::Lead("Use the component pages to choose a component and see how to add it to your app."),
        Block::Paragraph(vec![
            Plain("Every component has a page in Markdown at "),
            Code("docs/components/<component>.md"),
            Plain(" in the repository: what it is, how to use it, its examples and its API. The same pages show under each demo here."),
        ]),
        Block::Heading("Sources"),
        Block::Paragraph(vec![
            Plain("The gallery demo source is in "),
            Code("crates/gallery/src/stories"),
            Plain(", and the Code tab of a component page shows it. The components themselves are in "),
            Code("crates/component"),
            Plain(" and "),
            Code("crates/extra"),
            Plain("."),
        ]),
        Block::Heading("The design language"),
        Block::Paragraph(vec![
            Code("docs/design-language.md"),
            Plain(" describes the colours, corners, type, spacing, motion, focus and cursors to use when building a view."),
        ]),
        Block::Heading("Example task"),
        Block::Code(
            None,
            "Read docs/components/ in the Isonomic UI repository and find a component for an\nonboarding checklist. Add isonomic-ui-extra to the app and use it on the dashboard.\nKeep its styles and motion; adapt only the content."
                .into(),
        ),
    ]
}

fn agent_components() -> Vec<Block> {
    vec![
        Block::Heading("Which part fits where"),
        Block::Lead("The extra crate groups its components by the job they do in an agent or assistant app."),
        Block::Table(
            vec!["Category", "Where it fits"],
            [
                (Category::Conversation, "The chat itself: messages, composers, thinking states and answers with sources"),
                (Category::ApprovalReview, "Moments a person decides: approvals, reviews of a change, questions"),
                (Category::RunStatus, "A run in progress: its status, its steps and the controls that steer it"),
                (Category::AgentMapsFlowDiagrams, "How agents and tools connect: graphs, routes and flows"),
                (Category::TimelinesSchedules, "When things ran or will run: timelines, lanes and schedules"),
                (Category::UsageCostCodeMaps, "What a run used: tokens, cost and the code it touched"),
                (Category::BoardsQueues, "Work waiting for agents or people: boards, inboxes and queues"),
                (Category::OnboardingIntegrationsBilling, "Setting an app up: checklists, integrations and plans"),
            ]
            .into_iter()
            .map(|(category, fits)| vec![category.label().to_string(), fits.to_string()])
            .collect(),
        ),
        Block::Heading("Wiring"),
        Block::Paragraph(vec![
            Plain("Each component takes plain data – a list of steps, a message, a status – and draws it. Keep the run in your own model and hand the component what it shows; when the run changes, call "),
            Code("cx.notify()"),
            Plain(" and the view draws again."),
        ]),
        Block::Heading("Theming"),
        Block::Paragraph(vec![Plain(
            "The agent components read the same theme as every other part, so a brand set once \
             reaches them too, in light and dark.",
        )]),
        Block::Heading("Review checklist"),
        Block::Bullets(vec![
            vec![Plain("Each state of a run has a look: waiting, running, done, failed and stopped.")],
            vec![Plain("A person can always see what an agent is doing, and stop it.")],
            vec![Plain("Long text streams in without the layout jumping.")],
            vec![Plain("Every action works from the keyboard and shows a focus ring.")],
            vec![Plain("Motion stays still under reduced motion.")],
        ]),
    ]
}

fn changelog() -> Vec<Block> {
    vec![
        Block::Heading("Where to find it"),
        Block::Paragraph(vec![Plain("The history of main is the changelog.")]),
        Block::Heading("Reading it"),
        Block::Bullets(vec![
            vec![Plain(
                "Each entry says what changed in the library, in a line.",
            )],
            vec![Plain(
                "A change that breaks an app's code says what to do instead.",
            )],
            vec![Plain(
                "A new component comes with its demo here and its page under docs/components.",
            )],
        ]),
        Block::Link(
            "Open the history",
            format!("{}/commits/main", crate::doc_sections::REPOSITORY),
        ),
    ]
}
