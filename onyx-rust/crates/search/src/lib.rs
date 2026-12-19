// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Brave Search ومحركات البحث والـomnibox — ترجمة جزئية
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: المحرك Chromium يبقى تحت
//! كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب
//! مطابقة صريحًا، والنجاح الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع NOTREACHED/CHECK إيقاف فوري كما الأصل وDCHECK
//! يقابله `debug_assert!` (بند 19).
//!
//! محرك بحث Brave خدمة بسيرفر ليست في السورس؛ المترجم
//! هنا عميل فقط، وثوابت النطاقات باقية حرفيًا، والخدمة
//! عيب صريح يحتاج مقابلًا عندنا ولا تُخترع.
//!
//! المترجم حتى الآن (الموجة الثامنة) وحدات نقية مكتملة
//! من ستة مواضع:
//! - [`brave_search_pref_names`][]: أسماء prefs من
//!   `components/brave_search/common/pref_names.h` و
//!   `components/brave_search/browser/prefs.h` بشرط
//!   Android.
//! - [`brave_search_features`][]: features وparams وقرارا
//!   `IsBackupResultsFullRenderEnabled` و
//!   `IsSearchNewTabV1SourceEnabled` من
//!   `components/brave_search/common/features.{h,cc}`.
//! - [`brave_search_utils`][]: `kVettedHosts` و
//!   `IsAllowedHost` و`IsDefaultAPIEnabled` و
//!   `OverrideWithNewTabSource` بفرع AI Chat حدًا،
//!   باختبار الأصل منعكسًا بحالاته الثماني.
//! - [`backup_results_allowed_urls`][]:
//!   `IsBackupResultURLAllowed` وقائمة TLD الـ224،
//!   باختبار الأصل منعكسًا بحالتيه.
//! - [`search_engines_pref_names`][]: أسماء prefs من
//!   `components/search_engines/` و
//!   `browser/search_engines/`.
//! - [`brave_prepopulated_engines`][]: معرّفات المحركات
//!   والمحركات المسبقة و`kBraveEngines` من
//!   `components/search_engines/brave_prepopulated_engines.{h,cc}`،
//!   بانعكاس جزئي موثق لاختبار الأصل.
//! - [`search_engine_provider_util`][]: قرارات مزود البحث
//!   الخاص والاقتراحات من
//!   `browser/search_engines/search_engine_provider_util.{h,cc}`.
//! - [`brave_omnibox_prefs`][]: أسماء prefs الـomnibox
//!   وتسجيلها من `components/omnibox/browser/`.
//! - [`omnibox_buildflags`][]: شرط فحص الاستعلام الصارم من
//!   `components/omnibox/buildflags/buildflags.gni`.
//! - [`promotion_utils`][]: ترتيب مطابقة الترويج ونوع
//!   التحويل من `components/omnibox/browser/promotion_utils.{h,cc}`،
//!   بانعكاس حالة اختبار الأصل.
//! - [`semantic_history_scope`][]: قرار نطاق @history من
//!   `components/omnibox/browser/semantic_history_scope.{h,cc}`.
//! - [`brave_autocomplete_scheme_classifier`][]: تجاوز
//!   مخطط `brave` من `browser/autocomplete/`.
//!
//! بقية المواضع الستة لم تُترجم بعد ولا يُدّعى غير ذلك:
//! خدمات النتائج الاحتياطية ومضيفا الافتراضي/الاحتياطي
//! والـrenderer والـmojom في brave_search، وخدمات مزود
//! محرك البحث ومتتبعه في browser/search_engines،
//! ومزودات الـomnibox وفحص الاستعلام الصارم و
//! `query_check_constants` في components/omnibox،
//! واختبار عميل مزود الإكمال في browser/autocomplete.
//! حدود Chromium موثقة كعيوب مطابقة صريحة مرقّمة
//! SRCH-01.. في `docs/WAVE8-SEARCH-AR.md` مع خريطة
//! الملفات للمراجعة المستقلة.

#![forbid(unsafe_code)]

pub mod backup_results_allowed_urls;
pub mod brave_autocomplete_scheme_classifier;
pub mod brave_omnibox_prefs;
pub mod brave_prepopulated_engines;
pub mod brave_search_features;
pub mod brave_search_pref_names;
pub mod brave_search_utils;
/// بحث Google تنقّلًا باختيار المستخدم أو Custom Search
/// الرسمي لعملاء حاليين فقط، فشل مغلق (فريق 12).
pub mod google_official;
pub mod omnibox_buildflags;
pub mod promotion_utils;
pub mod search_engine_provider_util;
pub mod search_engines_pref_names;
pub mod semantic_history_scope;

pub use backup_results_allowed_urls::is_backup_result_url_allowed;
pub use brave_autocomplete_scheme_classifier::BraveAutocompleteSchemeClassifier;
pub use brave_omnibox_prefs::register_brave_profile_prefs;
pub use brave_prepopulated_engines::{BravePrepopulatedEngineId, K_BRAVE_CURRENT_DATA_VERSION};
pub use brave_search_features::{
    is_backup_results_full_render_enabled, is_search_new_tab_v1_source_enabled,
};
pub use brave_search_utils::{
    is_allowed_host, is_default_api_enabled, override_with_new_tab_source,
};
pub use promotion_utils::{
    get_conversion_type_from_match, is_brave_search_promotion_match, set_conversion_type_to_match,
    sort_brave_search_promotion_match, ConversionType,
};
pub use search_engine_provider_util::{
    prepare_default_private_search_provider_data_if_needed, prepare_search_suggestions_config,
    reset_default_private_search_provider, set_brave_as_default_private_search_provider,
    update_default_private_search_provider_data, update_default_search_suggestions_prefs,
};
pub use semantic_history_scope::is_semantic_history_scope;
