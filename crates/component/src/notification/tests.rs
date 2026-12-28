use super::*;
use crate::theme::Theme;
use gpui::{TestAppContext, VisualTestContext};

struct FooKind;
struct BarKind;

struct TestRoot {
    list: Entity<NotificationList>,
    other_focus: FocusHandle,
}

fn ids(list: &Entity<NotificationList>, cx: &mut VisualTestContext) -> Vec<NotificationId> {
    list.read_with(cx, |l, cx| {
        l.notifications
            .iter()
            .map(|(_, n, _)| n.read(cx).id.clone())
            .collect()
    })
}

/// Drive the dismiss animation timer + propagate the resulting `DismissEvent`
/// so that closed notifications are removed from the list.
fn flush_dismiss(cx: &mut VisualTestContext) {
    cx.background_executor
        .advance_clock(NOTIFICATION_EXIT_DURATION + Duration::from_millis(50));
    cx.run_until_parked();
}

mod cases;
mod events;
