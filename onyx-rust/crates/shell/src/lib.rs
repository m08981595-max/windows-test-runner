//! هيكل ONYX RUST الشغال — شريحة النواة الأولى (قرار عبد الله
//! 2026-12-17 22:25 Cairo، SPEC-AR.md بند 22): نبني تطبيقنا
//! بالنواة Rust المنسوخة ونكمل من عندنا، نفس Brave شكلًا
//! واستعمالًا بأقل وأفضل، والأولوية متصفح شغال يُقاس جنب Brave
//! بدري.
//!
//! ما هنا: منطق هيكل كامل ومختبر — حالة تبويبات وتنقّل
//! ([`browser`])، تفسير شريط العنوان ([`omnibox`])، صفحة بداية
//! بهوية سوداء وبيضاء ([`start_page`]/[`theme`]) — يعيد استعمال
//! مكوّنات النواة المنسوخة (`onyx-rust-shields` لحالة الحماية
//! الافتراضية، و`onyx-rust-settings` لمنطق شريط الإشارات) دون
//! تعديلها. النافذة نفسها في `main.rs` عارض مؤقت فوق هذا المنطق.
//!
//! ما ليس هنا صراحة: ربط محرك Chromium (عرض صفحات الويب،
//! الشبكة، الإضافات) لم يتم بعد؛ التنقّل لرابط ويب يُحسم ويُحفظ
//! في التاريخ لكن الصفحة لا تُعرض حتى يُربط المحرك. التفاصيل
//! وحدود الإثبات في `docs/CORE-SLICE1-AR.md`.

#![deny(unsafe_code)]

pub mod brave_layout;
pub mod browser;
/// حلّال CNAME حي محلي (DNS سلكي للنظام، كاش غير
/// حاجب) لمسار طلبات stage7 — حدوده في الملف نفسه.
pub mod cname_dns;
pub mod data_stage4;
pub mod engine;
pub mod extensions_stage5;
pub mod favicon_raster;
pub mod ffi;
/// TEAM10-GATES: بوابات CDM/تهديد/محفظة/PDF/جلب
/// بتنفيذ محلي حقيقي وبوابات صريحة مختبرة
/// (`docs/TEAM10-GATES-AR.md`).
pub mod gates;
/// TEAM11-HOST-GATES: توصيل بوابات TEAM10 بالمضيف
/// الحي — حقن محفظة EIP-1193/6963 بموافقة أصل،
/// وحدود DRM/PDF/تهديد/جلب محلية صريحة
/// (`docs/TEAM11-HOST-GATES-AR.md`).
pub mod host_gates;
/// TEAM8-HOST-SURFACES: أسطح قرار/حالة للجسور التي
/// بقيت بلا سطح مضيف في TEAM7-FINAL-VERIFY
/// (DRM/PDF/تهديد/محفظة/عمر أذونات/خبيثة/مكوّنات/
/// prefs خاص/PSST) ببوابات صريحة، بلا ادعاء تنفيذ
/// CEF/Windows (`docs/TEAM8-HOST-SURFACES-AR.md`).
pub mod host_surfaces;
/// TEAM7-INTEGRATION: وحدة التكامل الواحدة
/// (LinkRuntime + OwnServices) بمستدعين حيين من
/// المضيف C++ عبر FFI ومن صفحة الخدمات.
pub mod integration;
/// TEAM7-LINK: مستدعون تشغيليون للكريتات الثمانية عشر
/// التي كانت خارج shell (LINK-01) ولجسور LINK-04،
/// بحدود الخدمات/المضيف الصريحة في
/// `docs/TEAM7-LINK-AR.md`.
pub mod link_bridges;
pub mod link_crates;
pub mod omnibox;
pub mod pages_stage45;
pub mod pages_stage6;
pub mod pages_stage7;
/// TEAM12-PDF: قرار PDF بمعاني Brave/Chromium حرفيًا
/// (فتح/تنزيل/بحث/تنقل/طباعة) بهوية ONYX
/// (`docs/TEAM12-PDF-AR.md`).
pub mod pdf_viewer;
pub mod profile;
pub mod shields_engine;
/// حكم نمو PSS لsoak (H5) بحد صارم — وحدة Sol مراجعة.
pub mod soak_pss;
pub mod stage6;
pub mod stage6_core;
pub mod stage7_core;
pub mod start_page;
pub mod theme;
pub mod vault;
pub mod visual_parity;
/// TEAM12-WALLET: توقيع/RPC/حقن إطار فرعي آمن
/// لمزوّد المحفظة بقواعد Brave (`docs/TEAM12-WALLET-AR.md`).
pub mod wallet_signing;
pub mod wallet_stage5;

pub use browser::{BrowserState, HistoryEntry, Tab, TabId};
pub use host_surfaces::HostSurfaces;
pub use integration::Integration;
pub use link_bridges::LinkRuntime;
pub use link_crates::LinkedCrates;
pub use omnibox::{resolve_input, InternalPage, NavigationTarget};
