//! PSST — Privacy Settings Selection for Sites Tool (الموجة 12).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، المكوّن
//! `components/psst/` (72 ملفًا). خريطة الملفات والعيوب المرقّمة
//! PSST-01... وجدول مواضع الإيقاف الفوري في
//! `docs/WAVE12-PSST-AR.md`.
//!
//! المترجم هنا وحدات نقية مكتملة وقرارات مختبرة قصاد اختبارات
//! الأصل منعكسة بنفس البيانات والترتيب:
//! - `buildflags`: اشتقاق `enable_psst`؛ وجهة الإبلاغ لا تُنسخ.
//! - `features`: تعريف `kEnablePsst` وافتراضيته وقرار قراءته.
//! - `constants`: ثوابت `constants.h` الستة.
//! - `pref_names`: أسماء الـprefs الخمسة وتسجيلها بترتيبه.
//! - `psst_metadata_schema` و`psst_script_responses`: أنواع
//!   الـIDL بحقولها و`FromValue`/`ToValue`.
//! - `psst_ui_common`: قيم mojom وواجهاته traits بأسماء الأصل.
//! - `psst_rule`: أنماط الروابط وتحليل psst.json والمطابقة.
//! - `rule_data_reader` و`matched_rule`: قراءة السكربتات وبناء
//!   القاعدة المطابقة.
//! - `psst_rule_registry`: تحميل القواعد والمطابقة الأولى فقط.
//! - `psst_settings_service`: إعدادات كل موقع وعدّادات infobar
//!   وكبت الصرف 30 يومًا.
//! - `psst_log_service`: خط زمن التشخيص بسقف 1000 إدخال.
//! - `psst_reporter_service` و`psst_report_uploader`: قرارات
//!   الإبلاغ وبناء التقرير والطلب، بلا وجهة منسوخة.
//! - `psst_component_installer`: سياسة المكوّن وهاشه وتسجيله.
//! - `psst_js_handler` و`psst_render_frame_observer`: قرارات
//!   renderer ونص سكربت الإقلاع حرفيًا.
//! - `bounds`: حدود Chromium (GURL وValue وJSON وTime وغيرها)
//!   بأنواع بأسماء الأصل وبدائل صريحة لا تنفيذ مخترع.
//!
//! ما ليس هنا صراحة: واجهة TypeScript في `resources/ui/` (حوار
//! الموافقة وصفحة internals)، ربط Chromium كله (FeatureList
//! وPrefService وHostContentSettingsMap الحقيقي وThreadPool
//! وmojo وV8 والشبكة ومحدّث المكونات)، تدفق التبويب خارج
//! المكوّن (`browser/psst/`)، وسيرفر إبلاغ مقابل عندنا — عيوب
//! PSST-01... في وثيقة الموجة، فلا يُقال عن psst «كامل» ولا
//! «توأم» بعد. صفر تبعيات خارجية.

#![forbid(unsafe_code)]

pub mod bounds;
pub mod buildflags;
pub mod constants;
pub mod features;
pub mod matched_rule;
pub mod pref_names;
pub mod psst_component_installer;
pub mod psst_js_handler;
pub mod psst_log_service;
pub mod psst_metadata_schema;
pub mod psst_render_frame_observer;
pub mod psst_report_uploader;
pub mod psst_reporter_service;
pub mod psst_rule;
pub mod psst_rule_registry;
pub mod psst_script_responses;
pub mod psst_settings_service;
pub mod psst_ui_common;
pub mod rule_data_reader;
