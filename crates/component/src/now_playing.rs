// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lets one player sound at a time across the whole app.

use std::rc::Rc;

use gpui::{App, Entity, EntityId, Global, Subscription, Window};

struct NowPlaying {
    player: EntityId,
    pause: Rc<dyn Fn(&mut App)>,
}

impl Global for NowPlaying {}

/// Says that `player` starts, and pauses the one before it once the current
/// update is over. `pause` must not keep the player alive.
pub(crate) fn start(player: EntityId, pause: impl Fn(&mut App) + 'static, cx: &mut App) {
    if let Some(before) = cx.try_global::<NowPlaying>()
        && before.player != player
    {
        let pause = before.pause.clone();
        cx.defer(move |cx| pause(cx));
    }
    cx.set_global(NowPlaying {
        player,
        pause: Rc::new(pause),
    });
}

/// Draws the view around a player again whenever the player's `state` changes.
///
/// The state is no view itself, and a view that keeps what it drew, such as a
/// dock panel, only draws again when something in it says so.
pub(crate) fn redraw_with<T: 'static>(state: &Entity<T>, window: &mut Window, cx: &mut App) {
    window.use_keyed_state(("player-redraw", state.entity_id()), cx, |_, cx| {
        cx.observe(state, |_: &mut Subscription, _, cx| cx.notify())
    });
}
