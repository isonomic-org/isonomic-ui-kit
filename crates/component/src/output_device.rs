// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tells whether the device a player sounds on is still there.

use cpal::traits::{DeviceTrait as _, HostTrait as _};

/// What became of the device an output was opened on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Device {
    /// It is still the one to play on.
    Same,
    /// It is there, but the person chose another.
    Other,
    /// It was taken away.
    Gone,
}

/// What became of the output device with this name.
pub(crate) fn became_of(name: Option<&str>) -> Device {
    let Some(name) = name else {
        return Device::Same;
    };
    let host = cpal::default_host();
    let is_it = |device: cpal::Device| device.name().is_ok_and(|it| it == name);
    if host.default_output_device().is_some_and(is_it) {
        return Device::Same;
    }
    match host.output_devices().is_ok_and(|mut all| all.any(is_it)) {
        true => Device::Other,
        false => Device::Gone,
    }
}
