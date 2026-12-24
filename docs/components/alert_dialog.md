# AlertDialog

A modal that stops the reader with something important and waits for an
answer before they can go on. It is a `Dialog` with settings chosen for
alerts and confirmations, and a shorter set of builder methods to match.

## Differences from Dialog

Unlike a plain `Dialog`, an alert:

- never closes when the backdrop is pressed
- has no corner close button unless `close_button(true)` asks for one
- centres its footer buttons, where a dialog puts them on the right
- offers only the methods an alert needs

## Import

```rust
use isonomic_ui::component::WindowExt;
use isonomic_ui::component::dialog::{AlertDialog, DialogAction, DialogClose};
```

## Usage

### Entrance animation

An alert dialog slides down into place by default. Pass
`DialogEntrance::Fade`, `DialogEntrance::FadeSlide` or `DialogEntrance::None`
to `entrance` for another. Timing, exit and reduced motion follow `Dialog`.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::dialog::DialogEntrance;
use isonomic_ui::*;

fn fade_in(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .entrance(DialogEntrance::Fade)
            .title("Backup finished")
            .description("All 214 files were copied to the archive.")
    });
}
```

### Setup Application Root View

Dialogs are drawn on a layer owned by the window's `Root`, so make `Root` the
first view of every window and put your own view inside it.

```rust
use isonomic_ui::component::Root;
use isonomic_ui::*;

struct Workspace;

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child("Projects")
    }
}

fn open_main_window(cx: &mut App) {
    isonomic_ui::init(cx);
    let opened = cx.open_window(WindowOptions::default(), |window, cx| {
        let workspace = cx.new(|_| Workspace);
        cx.new(|cx| Root::new(workspace, window, cx))
    });
    opened.expect("the main window opens");
}
```

### Basic AlertDialog (Declarative API)

Give the alert a `trigger` and build what it shows with `content`. The
dialog opens when the trigger is pressed; here the footer buttons close it
themselves with `close_dialog`.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{
    AlertDialog, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
};
use isonomic_ui::*;

fn leave_meeting(cx: &mut App) -> impl IntoElement {
    AlertDialog::new(cx)
        .trigger(Button::new("leave").outline().label("Leave meeting"))
        .content(|content, _, _| {
            let header = DialogHeader::new()
                .child(DialogTitle::new().child("Leave the meeting?"))
                .child(DialogDescription::new().child("The call goes on without you."));
            let stay = Button::new("stay")
                .outline()
                .label("Stay")
                .on_click(|_, window, cx| window.close_dialog(cx));
            let leave = Button::new("go")
                .primary()
                .label("Leave")
                .on_click(|_, window, cx| {
                    window.push_notification("You left the meeting", cx);
                    window.close_dialog(cx);
                });
            content
                .child(header)
                .child(DialogFooter::new().child(stay).child(leave))
        })
}
```

### Using DialogAction and DialogClose

Wrap the answering buttons so you no longer close the dialog by hand:

- `DialogClose` sends the cancel action and calls `on_cancel`
- `DialogAction` sends the confirm action and calls `on_ok`

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{
    AlertDialog, DialogAction, DialogClose, DialogFooter, DialogHeader, DialogTitle,
};
use isonomic_ui::*;

fn publish(cx: &mut App) -> impl IntoElement {
    AlertDialog::new(cx)
        .trigger(Button::new("publish").label("Publish"))
        .on_ok(|_, _, _| {
            println!("post published");
            true
        })
        .on_cancel(|_, _, _| true)
        .content(|content, _, _| {
            let keep = Button::new("draft").outline().label("Keep as draft");
            let go = Button::new("go-live").primary().label("Publish now");
            content
                .child(DialogHeader::new().child(DialogTitle::new().child("Publish this post?")))
                .child(
                    DialogFooter::new()
                        .child(DialogClose::new().child(keep))
                        .child(DialogAction::new().child(go)),
                )
        })
}
```

What the wrappers give you:

- no `close_dialog` calls, and buttons tied to `on_ok` and `on_cancel`
- a callback that returns `false` still keeps the dialog open

### Basic AlertDialog (Imperative API)

From any handler that has the window, `WindowExt::open_alert_dialog` opens an
alert straight away. Build it from a title and a description; `show_cancel`
adds a second button.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn remove_member(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .title("Remove Jun from the team?")
            .description("Jun loses access to every shared board.")
            .show_cancel(true)
            .on_ok(|_, window, cx| {
                window.push_notification("Jun was removed", cx);
                true
            })
    });
}
```

### Custom Buttons

`confirm` asks for both buttons; their wording and look come from
`ok_text`, `ok_variant`, `cancel_text` and `cancel_variant`.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::ButtonVariant;
use isonomic_ui::*;

fn empty_trash(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .title("Empty the trash?")
            .description("The 38 items in the trash will be gone for good.")
            .confirm()
            .ok_text("Empty trash")
            .ok_variant(ButtonVariant::Danger)
            .cancel_text("Not now")
    });
}
```

The same settings can travel as one `DialogButtonProps` value. Only the
fields it sets are replaced, so the Cancel button from `confirm` and an
earlier `on_ok` stay, whatever the call order.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::ButtonVariant;
use isonomic_ui::component::dialog::DialogButtonProps;
use isonomic_ui::*;

fn revoke_key(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        let danger = DialogButtonProps::default()
            .ok_text("Revoke")
            .ok_variant(ButtonVariant::Danger);
        alert
            .title("Revoke this key?")
            .confirm()
            .button_props(danger)
    });
}
```

### AlertDialog with Icon

In content you build yourself, put an `Icon` at the top of the
`DialogHeader`:

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{AlertDialog, DialogAction, DialogFooter, DialogHeader};
use isonomic_ui::component::dialog::{DialogClose, DialogTitle};
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, StyledExt as _};
use isonomic_ui::*;

fn microphone_access(cx: &mut App) -> impl IntoElement {
    AlertDialog::new(cx)
        .w(px(340.))
        .trigger(Button::new("mic").outline().label("Start recording"))
        .content(|content, _, cx| {
            let mic = Icon::new(IconName::Mic)
                .size_8()
                .text_color(cx.theme().info);
            let allow = DialogAction::new().child(Button::new("yes").w_full().label("Allow"));
            let deny = DialogClose::new().child(Button::new("no").w_full().label("Not now"));
            content
                .child(
                    DialogHeader::new()
                        .items_center()
                        .child(mic)
                        .child(DialogTitle::new().child("Use the microphone?")),
                )
                .child(DialogFooter::new().v_flex().child(allow).child(deny))
        })
}
```

With the imperative builder, pass the icon to `icon`; it sits beside the
title:

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName};
use isonomic_ui::*;

fn low_battery(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, cx| {
        alert
            .icon(Icon::new(IconName::BatteryLow).text_color(cx.theme().warning))
            .title("Battery at 5 %")
    });
}
```

### Destructive Action Confirmation

For a choice that cannot be undone, mark both the trigger and the
confirming button as dangerous, and stretch the two answers to equal widths.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{
    AlertDialog, DialogAction, DialogClose, DialogDescription, DialogFooter, DialogHeader,
    DialogTitle,
};
use isonomic_ui::*;

fn close_workspace(cx: &mut App) -> impl IntoElement {
    AlertDialog::new(cx)
        .trigger(
            Button::new("close-ws")
                .outline()
                .danger()
                .label("Close workspace"),
        )
        .on_ok(|_, _, _| {
            println!("closing the workspace");
            true
        })
        .content(|content, _, _| {
            let back = Button::new("back").flex_1().outline().label("Keep it");
            let close = Button::new("close-for-good")
                .flex_1()
                .danger()
                .label("Close for good");
            content
                .child(
                    DialogHeader::new()
                        .child(DialogTitle::new().child("Close this workspace?"))
                        .child(
                            DialogDescription::new()
                                .child("Its boards, files and history are erased for everyone."),
                        ),
                )
                .child(
                    DialogFooter::new()
                        .child(DialogClose::new().child(back))
                        .child(DialogAction::new().child(close)),
                )
        })
}
```

### Custom Width

Alerts are 420 pixels wide unless `width` says otherwise.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::dialog::{AlertDialog, DialogTitle};
use isonomic_ui::*;

fn wide_notice(cx: &mut App) -> impl IntoElement {
    AlertDialog::new(cx)
        .width(px(560.))
        .trigger(Button::new("terms").label("Read the new terms"))
        .content(|content, _, _| content.child(DialogTitle::new().child("Terms of use, May")))
}
```

### Controlling Dialog Close Behavior

#### Disable Keyboard ESC to Close

`Escape` answers an alert with Cancel. Turn that off with `keyboard(false)`
when the reader must press one of the buttons.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn must_acknowledge(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .title("Scheduled maintenance tonight")
            .description("The service is offline from 22:00 to 23:00.")
            .ok_text("Understood")
            .keyboard(false)
    });
}
```

#### Show Close Button

`close_button(true)` adds the close button in the top corner.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn with_corner_close(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .title("New sign in")
            .description("Someone signed in from a new device.")
            .close_button(true)
    });
}
```

### Prevent Dialog from Closing

`on_ok` and `on_cancel` return whether the dialog may close. Return `false`
to keep it on screen:

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn while_uploading(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .title("Upload still running")
            .confirm()
            .ok_text("Stop upload")
            .cancel_text("Keep going")
            .on_ok(|_, window, cx| {
                window.push_notification("Wait for the upload to reach 100 %", cx);
                false
            })
            .on_cancel(|_, _, _| false)
    });
}
```

### Dialog Close Callback

`on_close` runs once the dialog has closed, after `on_ok` or `on_cancel`.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn tracked(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .title("Changes saved")
            .on_close(|_, _, _| println!("the alert went away"))
    });
}
```

## API Reference

### AlertDialog

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `&mut App` | none | An alert with one OK button. |
| `trigger` | `impl IntoElement` | none | Opens the dialog when pressed. |
| `content` | `Fn(DialogContent, &mut Window, &mut App) -> DialogContent` | none | Builds the body. |
| `title` / `description` / `icon` | `impl IntoElement` | none | The header, in the imperative form. |
| `accessibility_label` | `impl Into<SharedString>` | the title, if plain text | The name a screen reader gives the dialog. |
| `footer` | `impl IntoElement` | OK and optional Cancel | Replaces the default row of buttons. |
| `confirm` | none | off | Shows both OK and Cancel. |
| `ok_text` / `cancel_text` | `impl Into<SharedString>` | `"OK"` / `"Cancel"` | Button labels. |
| `ok_variant` / `cancel_variant` | `ButtonVariant` | `Primary` / `Default` | Button looks. |
| `button_props` | `DialogButtonProps` | none | Overrides only the button settings the value carries. |
| `show_cancel` | `bool` | `false` | Shows or hides the Cancel button. |
| `width` | `impl Into<Pixels>` | `420px` | The dialog's width. |
| `close_button` | `bool` | `false` | Shows the close button in the corner. |
| `keyboard` | `bool` | `true` | Whether `Escape` cancels the dialog. |
| `margin_top` | `impl Into<Pixels>` | a tenth of the window | The gap above the dialog. |
| `centered` | none | off | Centres the dialog vertically in the window. |
| `entrance` | `DialogEntrance` | `SlideDown` | How the dialog arrives. |
| `on_ok` / `on_cancel` | `Fn(&ClickEvent, &mut Window, &mut App) -> bool` | none | Answer callbacks; return `true` to close. |
| `on_close` | `Fn(&ClickEvent, &mut Window, &mut App)` | none | Runs after the dialog has closed. |

### DialogButtonProps

Each setting starts empty, and an empty setting leaves whatever the dialog
already has.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ok_text` | `impl Into<SharedString>` | unset | Label of the OK button. |
| `cancel_text` | `impl Into<SharedString>` | unset | Label of the Cancel button. |
| `ok_variant` | `ButtonVariant` | unset | Look of the OK button. |
| `cancel_variant` | `ButtonVariant` | unset | Look of the Cancel button. |
| `show_cancel` | `bool` | unset | Shows or hides the Cancel button. |
| `on_ok` / `on_cancel` | `Fn(&ClickEvent, &mut Window, &mut App) -> bool` | unset | The answer callbacks. |

### DialogAction

Wraps the element that confirms.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::DialogAction;
use isonomic_ui::*;

fn confirm_button() -> impl IntoElement {
    DialogAction::new().child(Button::new("save").primary().label("Save"))
}
```

How it behaves:

- a press runs the alert's `on_ok`
- `true` closes the dialog, `false` keeps it open

### DialogClose

Wraps the element that cancels.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::DialogClose;
use isonomic_ui::*;

fn cancel_button() -> impl IntoElement {
    DialogClose::new().child(Button::new("discard").ghost().label("Discard"))
}
```

How it behaves:

- a press runs the alert's `on_cancel`
- `true`, or no callback, closes the dialog; `false` keeps it open

## Examples

### Delete Confirmation

Open the alert from the button's own click handler.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::{Button, ButtonVariant, ButtonVariants as _};
use isonomic_ui::*;

fn delete_folder_button() -> impl IntoElement {
    Button::new("delete-folder")
        .danger()
        .label("Delete folder")
        .on_click(|_, window, cx| {
            window.open_alert_dialog(cx, |alert, _, _| {
                alert
                    .title("Delete the Invoices folder?")
                    .description("Its 12 files go with it.")
                    .confirm()
                    .ok_text("Delete folder")
                    .ok_variant(ButtonVariant::Danger)
            });
        })
}
```

### Session Timeout

A footer of your own replaces OK and Cancel; here one button closes the
dialog and leads back to sign in.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::DialogFooter;
use isonomic_ui::*;

fn signed_out(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        let again = Button::new("again")
            .primary()
            .flex_1()
            .label("Sign in again")
            .on_click(|_, window, cx| {
                window.close_dialog(cx);
                window.push_notification("Opening the sign in page", cx);
            });
        alert
            .title("You were signed out")
            .footer(DialogFooter::new().child(again))
    });
}
```

### Update Available

Both answers are reported, so you can postpone the update or start it.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{
    AlertDialog, DialogAction, DialogClose, DialogFooter, DialogTitle,
};
use isonomic_ui::*;

fn new_version(cx: &mut App) -> impl IntoElement {
    AlertDialog::new(cx)
        .trigger(
            Button::new("whats-new")
                .outline()
                .label("Version 3.1 is ready"),
        )
        .on_cancel(|_, _, _| {
            println!("remind me tomorrow");
            true
        })
        .on_ok(|_, _, _| true)
        .content(|content, _, _| {
            let later = DialogClose::new().child(Button::new("later").label("Tomorrow"));
            let now = DialogAction::new().child(Button::new("now").primary().label("Restart"));
            content
                .child(DialogTitle::new().child("Restart to update?"))
                .child(DialogFooter::new().child(later).child(now))
        })
}
```

## Best Practices

1. **Pick the form that fits**: `open_alert_dialog` for a quick question,
   `trigger` with `content` for your own layout
2. **Let the wrappers close it**: prefer `DialogAction` and `DialogClose`
   to calling `close_dialog`
3. **Show the weight of a choice**: use the danger variant for deleting
4. **Spell out the consequence**, above all when it cannot be undone
5. **Keep icons for real warnings**
6. **Hold the dialog open only while something must finish**
7. **Stay consistent** in the order and look of the answers

## Related Components

- [`Dialog`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/dialog/dialog.rs):
  the general dialog this one builds on
- [`DialogHeader`, `DialogTitle`, `DialogDescription`, `DialogFooter`](https://github.com/isonomic-org/isonomic-ui-kit/tree/main/crates/component/src/dialog):
  the blocks a dialog's content is made of
- [`DialogAction` and `DialogClose`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/dialog/footer.rs):
  the wrappers for the confirming and the cancelling button
