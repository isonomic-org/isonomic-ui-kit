# Onboarding frame

The fixed window a first run is drawn in: a sidebar on the left with the
step's art and, at its foot, where the person is; and a page with a heading,
a lead, a body and a footer with Back and Next.

Every colour is the theme's, so the frame follows dark mode. Text takes the
kit's roles: the heading is `text_display`, the lead `text_lead`, the step's
name `text_step_title`, its label `text_label_small` in the monospace family
and the line under it `text_caption`. The window's corner is the theme's
`window_radius`. Only the layout lengths are the frame's own, in
`onboarding_frame::size`.

## Parts

- `window_options(cx)`: the window, 1280 by 800, centred, not resizable,
  with no title bar and a clear background behind the rounded corners. It
  is movable: a press on the sidebar or on a page's header strip (off its
  controls) drags it, as the kit's title bar does. There is no close
  button; the app closes the window with `window.remove_window()` when the
  person finishes or declines, and binds its own quit key if it wants one.
- `OnboardingFrame`: the window's surface. Put the sidebar and the page in
  it, or layers of your own over them.
- `OnboardingSidebar`: 400 wide, on the theme's `sidebar` colour with a
  hairline on its inner edge. Its children are the step's art, which is the
  app's; `steps` puts the step block at its foot.
- `OnboardingSteps`: "STEP 2", the step's name, a line about it, and the
  kit `Stepper` drawn as bars (`Stepper::bars`).
- `OnboardingPage`: the heading and lead, what sits under them (a list's
  tabs and search, with `header_extra`), the body, which scrolls, and the
  footer. `ruled(false)` drops the rule under the header and keeps the lead
  to a narrower column. The footer's `status` line is muted, for progress
  such as "Downloading 2 of 3"; `status_error` draws it in the danger
  colour, for what went wrong.
- `back_button` and `next_button`: the footer's two buttons, kit buttons at
  the footer's height with their arrows.

## When to use

- A first run or a setup flow in its own fixed window.

## When not to use

- Steps inside a dialog or a page of the app: use `Stepper` or the step form
  wizard.
- A checklist of first things to do inside the app: use the onboarding
  checklist.

## What goes in a page

Nothing in the body is drawn by hand; it is the kit's own parts:

- A note: `Alert::info`, `Alert::warning` or `Alert::success`, with a
  `title`.
- A field: `Input`, with a copy button as its suffix where the value is to
  be copied; `size::FIELD_WIDTH` wide, `size::ROW_FIELD_WIDTH` in a row.
- A card: `GroupBox` or `Card`.
- A list of models: the kit's model rows. A list of connectors:
  `CatalogCard` with `CatalogLayout::Row`.
- A pill: `Tag` or `StatusBadge`. A setting: `Switch`.

The art in the sidebar, where it moves and when, is the app's. Each part is
`Styled`, so an app that slides a page in or raises the step block places it
itself.

## Usage

```rust
use isonomic_ui::component::alert::Alert;
use isonomic_ui::*;
use isonomic_ui_extra::onboarding_frame::{
    OnboardingFrame, OnboardingPage, OnboardingSidebar, OnboardingSteps, back_button, next_button,
};

fn models_step() -> impl IntoElement {
    OnboardingFrame::new("onboarding")
        .child(
            OnboardingSidebar::new().steps(
                OnboardingSteps::new("onboarding-steps", "Choose your AI models", 1, 4)
                    .about("They run on this computer."),
            ),
        )
        .child(
            OnboardingPage::new("onboarding-models", "Choose your AI models")
                .lead("Pick the models to download now. You can change them later.")
                .back(back_button("onboarding-back", "Previous step"))
                .next(next_button("onboarding-next", "Continue"))
                .child(
                    Alert::warning("memory", "It has 8 GB of memory.")
                        .title("This computer can run the smaller models"),
                ),
        )
}
```

## Examples

### Opening the window

```rust
use isonomic_ui::*;
use isonomic_ui_extra::onboarding_frame::window_options;

fn options(cx: &App) -> WindowOptions {
    window_options(cx)
}
```

### A page with no rule and an error line

```rust
use isonomic_ui::*;
use isonomic_ui_extra::onboarding_frame::{OnboardingPage, back_button, next_button};

fn finish(trouble: Option<SharedString>) -> impl IntoElement {
    let page = OnboardingPage::new("onboarding-finish", "You are all set")
        .lead("Choose how the app starts, then open it.")
        .ruled(false)
        .back(back_button("onboarding-back", "Previous step"))
        .next(next_button("onboarding-open", "Open the app"));
    match trouble {
        Some(said) => page.status_error(said),
        None => page,
    }
}
```
