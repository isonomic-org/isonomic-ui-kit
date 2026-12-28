// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the onboarding frame.

use crate::Story;
use isonomic_ui::component::alert::Alert;
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{ActiveTheme as _, Sizable as _, TextRole as _, h_flex, v_flex};
use isonomic_ui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div,
};
use isonomic_ui_extra::catalog_card::{CatalogCard, CatalogChip, CatalogLayout};
use isonomic_ui_extra::onboarding_frame::{
    OnboardingFrame, OnboardingPage, OnboardingSidebar, OnboardingSteps, back_button, next_button,
};

/// The steps the story walks through: name, the line about it, the page's
/// heading and lead, and its Next label.
const STEPS: [(&str, &str, &str, &str, &str); 4] = [
    (
        "Your account",
        "Who you are on this computer.",
        "You are signed in",
        "Your account keeps your apps and settings in step on every computer you use.",
        "Continue",
    ),
    (
        "Choose your AI models",
        "They run on this computer.",
        "Choose your AI models",
        "Pick the models to download now. You can add or remove them later in Settings.",
        "Continue",
    ),
    (
        "Integrations",
        "Connect the services you use.",
        "Integrations and connected apps",
        "Connect the apps you already use, so your assistant can read and act where you allow it.",
        "Continue",
    ),
    (
        "Finish",
        "A last setting.",
        "You are all set",
        "Choose how the app starts, then open it.",
        "Open the app",
    ),
];

/// A first run in the onboarding frame: Back and Next walk the four steps,
/// the step bars follow, and each page's body is built from kit parts.
pub struct OnboardingFrameStory {
    step: usize,
    tab: usize,
    at_login: bool,
    picked: [bool; 3],
}

impl OnboardingFrameStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            step: 1,
            tab: 0,
            at_login: true,
            picked: [true, false, false],
        })
    }

    fn body(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        match self.step {
            0 => vec![
                Alert::success("frame-signed-in", "Signed in as sam@example.com.")
                    .title("Account ready")
                    .into_any_element(),
            ],
            1 => {
                let models = [
                    ("tidewater", "Tidewater 8B", "Harbor Audio", "Chat · 4.9 GB"),
                    ("quill", "Quill 3B", "Northwind Labs", "Writing · 2.1 GB"),
                    ("ledger", "Ledger 14B", "Fernhill", "Code · 9.0 GB"),
                ];
                let rows = models
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (id, name, maker, line))| {
                        let on = self.picked[ix];
                        CatalogCard::new(("frame-model", ix), name)
                            .layout(CatalogLayout::Row)
                            .mark(MakerMark::new(id).name(maker))
                            .maker(maker)
                            .about(line)
                            .chip(CatalogChip::on_this_computer())
                            .selected(on)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.picked[ix] = !this.picked[ix];
                                cx.notify();
                            }))
                            .into_any_element()
                    });
                std::iter::once(
                    Alert::warning(
                        "frame-memory",
                        "It has 8 GB of memory; the larger models need 16 GB.",
                    )
                    .title("This computer can run the smaller models")
                    .into_any_element(),
                )
                .chain([v_flex().pt_4().gap_2().children(rows).into_any_element()])
                .collect()
            }
            2 => vec![
                CatalogCard::new("frame-calendar", "Calendar")
                    .layout(CatalogLayout::Row)
                    .mark(MakerMark::new("calendar").name("Calendar"))
                    .about("Read and add events.")
                    .chip(CatalogChip::browser_sign_in())
                    .into_any_element(),
            ],
            _ => vec![
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .child(div().text_label().child("Open at login"))
                            .child(
                                div()
                                    .text_caption()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Starts the app when you sign in to this computer."),
                            ),
                    )
                    .child(
                        Switch::new("frame-at-login")
                            .large()
                            .checked(self.at_login)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.at_login = *on;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
                div()
                    .pt_4()
                    .child(
                        Alert::info("frame-after", "Settings has everything you chose here.")
                            .title("You can change these later"),
                    )
                    .into_any_element(),
            ],
        }
    }
}

impl Story for OnboardingFrameStory {
    fn title() -> &'static str {
        "Onboarding frame"
    }

    fn description() -> &'static str {
        "The fixed first-run window: a sidebar with the step bars, and a page with a heading, a body and Back and Next."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for OnboardingFrameStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (name, about, heading, lead, forward) = STEPS[self.step];
        let last = self.step + 1 == STEPS.len();
        let mut page = OnboardingPage::new(("frame-page", self.step), heading)
            .lead(lead)
            .ruled(self.step != 3)
            .back(
                back_button("frame-back", "Previous step").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.step = this.step.saturating_sub(1);
                        cx.notify();
                    },
                )),
            )
            .next(next_button("frame-next", forward).on_click(cx.listener(
                move |this, _, _, cx| {
                    if !last {
                        this.step += 1;
                    }
                    cx.notify();
                },
            )));
        if self.step == 1 {
            page = page.header_extra(
                TabBar::new("frame-tabs")
                    .segmented()
                    .selected_index(self.tab)
                    .children(["All models", "Chat", "Code"].map(|tab| Tab::new().label(tab)))
                    .on_click(cx.listener(|this, chosen: &usize, _, cx| {
                        this.tab = *chosen;
                        cx.notify();
                    })),
            );
        }
        let picked = self.picked.iter().filter(|on| **on).count();
        let status: SharedString = format!("{picked} chosen").into();
        if self.step == 1 && picked == 0 {
            page = page.status_error("Choose at least one model, or skip this step.");
        }
        let body = self.body(cx);
        v_flex()
            .gap_3()
            .child(div().text_caption().child(status))
            .child(
                OnboardingFrame::new("frame")
                    .child(
                        OnboardingSidebar::new().steps(
                            OnboardingSteps::new("frame-steps", name, self.step, STEPS.len())
                                .about(about),
                        ),
                    )
                    .child(page.children(body)),
            )
    }
}
