// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts for a wallet in an app: an address with copy, an amount field, the
//! sheet that asks the person to approve a signature, and its fingerprint
//! or face row.
//!
//! They only show what the owner gives them. Keys, balances, fees and the
//! system's fingerprint check stay with the owner.

mod address_chip;
mod amount_field;
mod biometric_prompt;
mod signing_sheet;

pub use address_chip::{AddressChip, group_address, shorten_address};
pub use amount_field::{AmountError, AmountField, format_amount, parse_amount};
pub use biometric_prompt::{BiometricPrompt, BiometricState};
pub use signing_sheet::SigningSheet;
