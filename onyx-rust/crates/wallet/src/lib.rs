// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! محفظة العملات الرقمية — ترجمة جزئية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! المترجم حتى الآن من `components/brave_wallet/`:
//! - `common/hex_utils.{h,cc}` → [`hex_utils`]: تحقق صيغة
//!   hex وحشو ودمج وتحويلات 256 بت وبايتات، باختبارات تعكس
//!   `hex_utils_unittest.cc` حالة بحالة.
//! - نوعا 256 بت وثابتا حديهما فقط من
//!   `common/brave_wallet_types.h` → [`brave_wallet_types`].
//! - دالتا جسر ONYX (بند 22، ليستا ترجمة):
//!   [`to_hex_unprefixed`] و
//!   [`from_hex_unprefixed_or_prefixed`] لصيغة خزنة shell
//!   بلا بادئة، بدل مكررها المحلي الذي ينهار على غير
//!   ASCII (REV4-01)؛ التفصيل في [`hex_utils`].
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: بقية
//! `common/` (الشبكات والمفاتيح والعناوين والتشفير) و
//! `browser/` و`api/` والواجهة وربط Mojo. خدمات الشبكات
//! الخارجية (RPC وغيرها) ليست في السورس أصلًا وتحتاج
//! مقابلات عندنا (SPEC-AR.md بند 6)؛ العميل فقط هو ميدان
//! الترجمة، ومحرك Chromium يبقى تحت كما هو بقرار عبد الله
//! (بند 14)، والترجمة حرفية مكوّنًا بمكوّن (بند 15) وعيوب
//! المطابقة مسجلة صراحة في [`hex_utils`] و
//! `docs/WAVE4-WALLET-AR.md`.

#![forbid(unsafe_code)]

pub mod brave_wallet_types;
pub mod hex_utils;

pub use brave_wallet_types::{Int256, Uint256, K_MAX_256_BIT_INT, K_MIN_256_BIT_INT};
pub use hex_utils::{
    concat_hex_strings, concat_hex_strings_many, from_hex_unprefixed_or_prefixed,
    hex_value_to_int256, hex_value_to_int256_into, hex_value_to_uint256, hex_value_to_uint256_into,
    is_valid_hex_string, pad_hex_encoded_parameter, prefixed_hex_string_to_bytes,
    prefixed_hex_string_to_bytes_into, prefixed_hex_string_to_fixed, to_hex, to_hex_bytes,
    to_hex_unprefixed, uint256_value_to_hex,
};

/// جسر دمج shell (فريق C6-WALLET، بند 22) — انظر رأس الوحدة.
pub mod shell_bridge;
