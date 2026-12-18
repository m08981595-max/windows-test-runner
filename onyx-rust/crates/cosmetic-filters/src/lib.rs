// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cosmetic filters — ترجمة جزئية حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–20: المحرك Chromium يبقى تحت كما
//! هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا تقريب ولا
//! اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب مطابقة صريحًا،
//! والنجاح الاحتفاظ بكل قدرات Brave الأصلي بلا فقدان
//! والسرعة مكسب إضافي بعدها (بند 18)، ومواضع
//! NOTREACHED/CHECK إيقاف فوري كامل كما الأصل فقط حيث
//! يستخدمه وDCHECK بـ`debug_assert!` (بندا 19/20).
//!
//! المترجم حتى الآن من `components/cosmetic_filters/`
//! (الموجة 11):
//! - `common/scriptlet_constants.{h,cc}` →
//!   [`scriptlet_constants`]: قالب globals الـscriptlets
//!   ودالته بفرعيها.
//! - `common/cosmetic_filters.mojom` → [`mojom`]: البنية
//!   والواجهات الثلاث بأسماء الأصل وترتيبها.
//! - `browser/cosmetic_filters_resources.{h,cc}` →
//!   [`resources`]: استخراج classes/ids وبناء سكربت
//!   الإجراءات الإجرائية وحذف مفتاحها.
//! - `renderer/cosmetic_filters_js_handler.{h,cc}` →
//!   [`js_handler`]: الثوابت والقوالب وقرارات ProcessURL
//!   وApplyRules وCSSRulesRoutine وOnHiddenClassIdSelectors
//!   ونقطة دخول الحزمة، بأسماء دوال cf_worker وخرائط
//!   الخصائص بترتيب الأصل.
//! - `renderer/cosmetic_filters_js_render_frame_observer.{h,cc}`
//!   → [`render_frame_observer`]: تهيئة العالم المعزول
//!   وقرارات التنقل وبدء المستند وسياق السكربت.
//! - [`value`]: تمثيل حدّي أدنى لـ`base::Value` ومواضع
//!   استعماله في المكوّن فقط.
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: حزم
//! TypeScript/JS في `resources/data/` (content_cosmetic
//! وelement_picker وprocedural_filters ونسخة iOS)، وحدود
//! Chromium (Mojo وV8/gin وBlink وJSON وregistry-controlled
//! domains وFeatureList والموارد) وحدّ adblock
//! (`AdBlockEngineWrapper`) واجهات بأسماء الأصل بلا تنفيذ
//! مخترع. العيوب الصريحة COSM-01..COSM-12 وخريطة
//! الأصل←Rust وجدول مواضع الإيقاف في
//! `docs/WAVE11-COSMETIC-FILTERS-AR.md` ومراجعتها المستقلة
//! `docs/REVIEW8-COSMETIC-FILTERS-AR.md`. لا ملفات/أهداف
//! اختبار داخل المكوّن نفسه في اللقطة (اختبار iOS غير
//! مباشر يمر بـ`GetScriptletGlobalsScript` فقط)؛
//! الاختبارات هنا حالات فروع الأصل الموثقة.

#![forbid(unsafe_code)]

pub mod js_handler;
pub mod mojom;
pub mod render_frame_observer;
pub mod resources;
pub mod scriptlet_constants;
pub mod value;

pub use js_handler::{is_vetted_search_engine, CosmeticFiltersJSHandler};
pub use mojom::ElementPickerLocalization;
pub use render_frame_observer::CosmeticFiltersJsRenderFrameObserver;
pub use resources::CosmeticFiltersResources;
pub use scriptlet_constants::get_scriptlet_globals_script;
pub use value::{DictValue, ListValue, Value};
