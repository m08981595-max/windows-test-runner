// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Speedreader (وضع القراءة) — ترجمة جزئية حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 14 و15 و16 و17 و18: المحرك Chromium
//! يبقى تحت كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب مطابقة
//! صريحًا، ولا اختصار لأي قدرة بحجة الخفة أو السرعة —
//! النجاح الاحتفاظ بكل قدرات Brave الأصلي بلا فقدان،
//! والسرعة مكسب إضافي بعدها (بند 18).
//!
//! المترجم حتى الآن من `components/speedreader/`
//! (الموجة السادسة):
//! - `common/constants.h` → [`constants`]: سلاسل WebUI
//!   المحلية الـ25 بترتيبها (أرقام `IDS_*` مولّدة من grit
//!   وغير موجودة في اللقطة؛ أسماء الرموز محفوظة حرفيًا).
//! - `common/features.{h,cc}` → [`features`]: feature
//!   `Speedreader` المفعّل افتراضيًا وبارامتراته الأربعة.
//! - `common/url_readable_hints.{h,cc}` →
//!   [`url_readable_hints`]: `IsURLLooksReadable` بفروعها
//!   ونمطيها، باختبار الأصل `URLHasHints` منعكسًا.
//! - `speedreader_pref_names.h` → [`pref_names`]: الثوابت
//!   الـ13 كلها بترتيب الأصل وقيمها حرفيًا.
//! - `speedreader_pref_migration.{h,cc}` →
//!   [`pref_migration`]: تسجيل الـpref القديم وترحيله.
//! - `speedreader_util.{h,cc}` → [`speedreader_util`]: آلة
//!   حالات التقطير كاملة بانتقالاتها و`DistillPage` بفروعها،
//!   والخدمات والمحرك حدود trait.
//! - `speedreader_metrics.{h,cc}` → [`speedreader_metrics`]:
//!   مقياسا P3A (مشاهدات الصفحات والمواقع المفعّلة) باختبار
//!   الأصل منعكسًا عدا مقطع الزمن الوهمي، ومنطق bucket من
//!   تبعية `components/p3a_utils/bucket.h`.
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: الخدمة
//! (`speedreader_service`) وخدمة إعادة الكتابة
//! (`speedreader_rewriter_service`) ومقطّر الجسم والمنتج
//! ومعالج المعلومات ومشغّل TTS والمندوب، و`renderer/`،
//! و`resources/` (واجهة شريط الأدوات TS/CSS/JS وخطوطها)،
//! وملفا mojom في `common/`، وواجهة المتصفح
//! (`browser/speedreader` و`browser/ui/speedreader`).
//! مكتبة Rust الأصلية المضّمنة في
//! `components/speedreader/rust/` (مصنّف قابلية القراءة
//! ومحرك إعادة الكتابة) أصل Rust قائم بذاته لا ترجمة منا؛
//! مسجلة تبعية/أصلًا في وثيقة الموجة ولم تُنسخ هنا. حدود
//! Chromium (GURL وRE2 وFeatureList وPrefService وUMA
//! والمؤقت ومجمع الخيوط وcontent settings) موثقة كعيوب
//! مطابقة صريحة في رؤوس الوحدات، والتفصيل وخريطة الملفات
//! في `docs/WAVE6-SPEEDREADER-AR.md`.

#![forbid(unsafe_code)]

pub mod constants;
pub mod features;
pub mod pref_migration;
pub mod pref_names;
pub mod speedreader_metrics;
pub mod speedreader_util;
pub mod url_readable_hints;

pub use constants::{LocalizedString, K_LOCALIZED_STRINGS};
pub use features::{SpeedreaderFeatureParams, SPEEDREADER_FEATURE_NAME};
pub use pref_migration::{migrate_obsolete_profile_prefs, register_profile_prefs_for_migration};
pub use speedreader_metrics::SpeedreaderMetrics;
pub use speedreader_util::{
    distill_page, is_distill_reverting, is_distillable, is_distilled, is_distilled_automatically,
    is_distilling, is_not_distillable, is_view_original, transit, DistillState, DistillationResult,
};
pub use url_readable_hints::{is_url_looks_readable, Gurl};
