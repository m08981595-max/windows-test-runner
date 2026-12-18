// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Playlist — ترجمة جزئية حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: المحرك Chromium يبقى تحت كما
//! هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا تقريب ولا
//! اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب مطابقة صريحًا،
//! والنجاح الاحتفاظ بكل قدرات Brave الأصلي بلا فقدان
//! والسرعة مكسب إضافي بعدها (بند 18)، وفروع
//! NOTREACHED/CHECK إيقاف فوري كما الأصل (بند 19).
//!
//! المترجم حتى الآن من `components/playlist/` (الموجة
//! السابعة):
//! - `core/common/constants.h` → [`constants`]: ثوابت
//!   مكوّن الاستثناءات الثلاثة وتأكيد طول معرّفه.
//! - `core/common/buildflags/buildflags.gni` →
//!   [`buildflags`]: `enable_playlist` و
//!   `enable_playlist_webui` وتأكيدا المنصتين.
//! - `core/common/features.{h,cc}` → [`features`]:
//!   `kPlaylist` (مفعّل افتراضيًا على iOS فقط) و
//!   `kPlaylistFakeUA` (معطّل افتراضيًا).
//! - `core/common/pref_names.h` → [`pref_names`]: الثوابت
//!   العشرة كلها بترتيب الأصل وقيمها حرفيًا.
//! - `core/browser/utils.{h,cc}` → [`utils`]:
//!   `IsPlaylistAllowed` بفرع السياسة المُدارة، باختبار
//!   الأصل منعكسًا بحالاته الخمس.
//! - `content/browser/playlist_constants.h` →
//!   [`playlist_constants`]: `kDefaultPlaylistID`.
//! - `content/browser/mime_util.{h,cc}` → [`mime_util`]:
//!   خريطتا mime↔امتداد (23 و16 مدخلًا) ودوالها الثلاث،
//!   باختبار الأصل منعكسًا بحالاته الثلاث.
//! - `content/browser/playlist_p3a.{h,cc}` →
//!   [`playlist_p3a`]: مقاييس P3A الأربعة ومنطق تبعيتي
//!   `p3a_utils` المستدعى فقط، باختبار الأصل منعكسًا
//!   بحالاته الخمس.
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: الخدمة
//! (`playlist_service`) ومساعد التبويب والخلفية
//! والتنزيلات والبث والمصغرات وكاشف الوسائط والاستثناءات
//! ومحوّل الأنواع ومراقب إطار العرض وملف mojom وواجهة
//! WebUI (`resources/`)، وواجهة المتصفح
//! (`browser/playlist` و`browser/ui/**/playlist`).
//! حدود Chromium (FeatureList وPrefService وTime وUMA
//! والمؤقت وWeeklyStorage وFilePath) موثقة كعيوب مطابقة
//! صريحة مرقّمة في رؤوس الوحدات، والتفصيل وخريطة
//! الملفات في `docs/WAVE7-PLAYLIST-AR.md`.

#![forbid(unsafe_code)]

pub mod buildflags;
pub mod constants;
pub mod features;
pub mod mime_util;
pub mod playlist_constants;
pub mod playlist_p3a;
pub mod pref_names;
pub mod utils;

pub use constants::{
    K_PLAYLIST_EXCLUSIONS_COMPONENT_ID, K_PLAYLIST_EXCLUSIONS_COMPONENT_NAME,
    K_PLAYLIST_EXCLUSIONS_JSON_FILE,
};
pub use features::{k_playlist, BaseFeature, Platform, K_PLAYLIST_FAKE_UA};
pub use mime_util::{
    get_file_extension_for_mimetype, get_mime_type_for_file_extension, get_supported_mimetypes,
};
pub use playlist_constants::K_DEFAULT_PLAYLIST_ID;
pub use playlist_p3a::PlaylistP3A;
pub use utils::is_playlist_allowed;
