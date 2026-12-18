// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.
//
//! مزامنة ONYX RUST (عميل فقط؛ سيرفر المزامنة ليس في سورس brave-core
//! أصلًا — انظر SPEC-AR.md بند 6 وdocs/WAVE2-SYNC-AR.md).
//!
//! ترجمة وفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1). المترجم حتى
//! الآن من `components/brave_sync/`:
//! - `qr_code_data.{h,cc}` → [`qr_code_data`]: صيغة JSON لكود QR
//!   الخاص بسلسلة المزامنة (إصدار + seed hex + وقت انتهاء).
//! - `qr_code_validator.{h,cc}` → [`qr_code_validator`]: التحقق من
//!   الكود (إصدار/انتهاء/صلاحية زائدة/seed) بما فيه كود v1 الخام
//!   ويوم غروبه.
//!
//! بقية المكوّن (crypto، time_limited_words، prefs، p3a،
//! network_time_helper، sync_service_impl_helper) لم تُترجم بعد ولا
//! يُدّعى غير ذلك؛ أسباب الترتيب وما ينقص كل وحدة في
//! `docs/WAVE2-SYNC-AR.md`.

#![forbid(unsafe_code)]

pub mod qr_code_data;
pub mod qr_code_validator;

pub use qr_code_data::{QrCodeData, CURRENT_QR_CODE_DATA_VERSION, MINUTES_FROM_NOW_FOR_VALID_CODE};
pub use qr_code_validator::{
    qr_v1_sunset_day_unix_ms, validate_qr_data_json, QrCodeDataValidationResult,
};
