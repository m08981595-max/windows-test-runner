// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Passwords core — ترجمة جزئية حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: المحرك Chromium يبقى تحت
//! كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب
//! مطابقة صريحًا، والنجاح الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع NOTREACHED/CHECK إيقاف فوري كما الأصل وDCHECK
//! يقابله `debug_assert!` (بند 19).
//!
//! المترجم حتى الآن (الموجة الثامنة) وحدات نقية مكتملة
//! من `components/password_manager/` و
//! `browser/password_manager/` و`browser/autofill/` و
//! `components/password_strength_meter/`:
//! - [`pref_names`]: ثابتا `kBraveAutofillPrivateWindows`
//!   و`kBravePasswordManagerFillEnabled`.
//! - [`brave_sync_features`]: featureا مزامنة كلمات المرور
//!   وافتراضياهما ودالة قراءة الثاني.
//! - [`password_strength_meter`]: واجهة mojom وتنفيذها
//!   المفوّض و`BindInterface`.
//! - [`safari_import_results`]: بنيتا نتائج استيراد Safari
//!   وحالتاهما بقيمهما وافتراضياتهما.
//! - [`csv_safari_password`]: صنف كلمة مرور Safari من CSV
//!   بمنشئاته وفروع تحليله.
//! - [`csv_safari_password_sequence`]: تسلسل الصفوف
//!   وخريطة أسماء الأعمدة وأولويات الملاحظات و
//!   `ConsumeCSVLine`.
//! - [`csv_safari_password_parser_traits`]: سمات mojom
//!   للتحويل والقراءة بترتيب الأصل.
//! - [`csv_safari_password_parser_impl`]: تنفيذ `ParseCSV`
//!   بفرعيه.
//! - [`wipe_model_upon_sync_disabled_behavior`]: قرار مسح
//!   النموذج عند تعطيل المزامنة، باختبار الأصل منعكسًا
//!   بحالاته الأربع.
//! - [`autofill_client_provider_utils`]: إعادة تعيين حالة
//!   خدمة Google للملء التلقائي على Android.
//! - [`saved_password_entry`] و[`callback_delayer`] و
//!   [`password_list_observer`]: وحدات Android الصغيرة
//!   المكتملة من إعدادات كلمات المرور.
//!
//! بقية المكونات لم تُترجم بعد ولا يُدّعى غير ذلك: مستورد
//! Safari نفسه وخدمة إطلاق محلّله، وهجرة الحساب إلى
//! الملف الشخصي، وواجهات Android وJava الباقية، و
//! `browser/password_entry_edit` ومواضع كلمات المرور
//! والملء التلقائي خارج المجلدات الأربعة. حدود Chromium
//! وmojo وAndroid موثقة كعيوب مطابقة صريحة مرقّمة
//! PWD-01.. في رؤوس الوحدات، والتفصيل وخريطة الملفات في
//! `docs/WAVE8-PASSWORDS-AR.md`.

#![forbid(unsafe_code)]

pub mod autofill_client_provider_utils;
pub mod brave_sync_features;
pub mod callback_delayer;
pub mod csv_safari_password;
pub mod csv_safari_password_parser_impl;
pub mod csv_safari_password_parser_traits;
pub mod csv_safari_password_sequence;
pub mod password_list_observer;
pub mod password_strength_meter;
pub mod pref_names;
pub mod safari_import_results;
pub mod saved_password_entry;
pub mod wipe_model_upon_sync_disabled_behavior;

pub use autofill_client_provider_utils::get_android_autofill_framework_availability;
pub use brave_sync_features::{
    is_brave_android_sync_passwords_in_profile_store_enabled, BaseFeature, FeatureList,
    K_BRAVE_ANDROID_SYNC_PASSWORDS_IN_PROFILE_STORE, K_BRAVE_SYNC_DEFAULT_PASSWORDS,
};
pub use csv_safari_password::{
    CsvSafariPassword, CsvSafariPasswordLabel, CsvSafariPasswordStatus, Gurl,
};
pub use csv_safari_password_sequence::CsvSafariPasswordSequence;
pub use password_strength_meter::bind_interface;
pub use pref_names::{K_BRAVE_AUTOFILL_PRIVATE_WINDOWS, K_BRAVE_PASSWORD_MANAGER_FILL_ENABLED};
pub use safari_import_results::{SafariImportEntry, SafariImportResults};
pub use wipe_model_upon_sync_disabled_behavior::get_wipe_model_upon_sync_disabled_behavior;

/// جسر دمج shell (فريق C6-WALLET، بند 22) — انظر رأس الوحدة.
pub mod shell_bridge;
