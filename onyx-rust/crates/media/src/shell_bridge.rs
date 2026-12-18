// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق MERGE2، موجة 20 فريقًا) — طبقة
//! إعادة بناء من عندنا وفق SPEC-AR.md بندي 22 و23، ليست
//! ترجمة حرفية ولا تدّعي ذلك. كل قرار مفوَّض لوحدة
//! مترجمة حرفيًا في هذه الحزمة.
//!
//! حالة الدمج وقت الكتابة: shell لا يعتمد على هذه الحزمة
//! أصلًا؛ قرار DRM عنده (`stage6_core::drm_decision`)
//! ثلاثي بلا استثناء ملف Tor ولا Linux غير x64 ولا شرط
//! أن الصفحة طلبت Widevine فعلًا، وكلها فروع أصل في
//! [`crate::brave_drm_tab_helper`]. خطوات الربط المطلوبة
//! في shell موثقة في
//! `docs/TEAM20-MERGE2-DATA-EXT-AR.md`.
//!
//! حدّ صريح: لا ثنائي Widevine ولا توقيع ولا خادم
//! مكونات هنا ولا عند shell؛ الجسر قرار عرض/تشغيل فقط،
//! وتفعيل CDM الفعلي يحتاج مقابلًا عندنا (بند 6).

use crate::bounds::{BuildFlags, Size, SizeF, K_DEFAULT_PDF_DPI, K_POINTS_PER_INCH};
use crate::brave_drm_tab_helper::{should_show_widevine_opt_in_for, WidevineOptInInputs};

/// اسم pref السؤال عن التثبيت كما الأصل
/// (`brave.ask_widevine_install`).
pub use crate::pref_names::K_ASK_ENABLE_WIDVINE as ASK_WIDEVINE_INSTALL_PREF;
/// افتراضي pref السؤال كما الأصل: `true`.
pub use crate::pref_names::K_ASK_ENABLE_WIDVINE_DEFAULT as ASK_WIDEVINE_INSTALL_DEFAULT;
/// اسم pref موافقة Widevine كما الأصل
/// (`brave.widevine_opted_in`)، ليربطه shell بسجل prefs
/// عنده بدل كتابة النص من عنده.
pub use crate::pref_names::K_WIDEVINE_ENABLED as WIDEVINE_OPTED_IN_PREF;

/// قرار DRM لصفحة طلبت Widevine، بثلاث حالات shell
/// نفسها لكن بفروع الأصل كاملة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmOptInDecision {
    /// موافقة سابقة قائمة: شغّل (ولو Tor/Linux غير x64
    /// بتثبيت يدوي مفعَّل من الإعدادات كما تعليق الأصل).
    PlayWithWidevine,
    /// اعرض طلب الموافقة الآن.
    AskUserToEnable,
    /// لا تشغيل ولا عرض: رفض/إيقاف سؤال، أو ملف Tor،
    /// أو Linux غير x64، أو الصفحة لم تطلب Widevine.
    Blocked,
}

/// قرار موافقة Widevine: التشغيل عند موافقة قائمة،
/// والعرض بفروع `ShouldShowWidevineOptIn` المترجمة
/// وحدها عبر [`should_show_widevine_opt_in_for`]، وغير
/// ذلك حظر. لا فرع قرار جديد هنا.
pub fn drm_opt_in_decision(
    flags: BuildFlags,
    is_tor_profile: bool,
    widevine_opted_in: bool,
    ask_widevine_install: bool,
    page_requested_widevine: bool,
) -> DrmOptInDecision {
    if widevine_opted_in {
        return DrmOptInDecision::PlayWithWidevine;
    }
    let inputs = WidevineOptInInputs {
        is_tor: is_tor_profile,
        widevine_enabled: widevine_opted_in,
        ask_enable_widvine: ask_widevine_install,
    };
    if should_show_widevine_opt_in_for(page_requested_widevine, flags, inputs) {
        DrmOptInDecision::AskUserToEnable
    } else {
        DrmOptInDecision::Blocked
    }
}

/// حجم Bitmap صفحة PDF من حجمها بالنقاط، بنفس حساب
/// المحوّل المترجم: تحجيم 300/72 ثم سقف
/// (`pdf_to_bitmap_converter` في هذه الحزمة). ليعرض
/// shell معاينة PDF بنفس أبعاد الأصل لا بتقريب من عنده.
pub fn pdf_bitmap_size(page_size_points: SizeF) -> Size {
    page_size_points
        .scale(K_DEFAULT_PDF_DPI as f32 / K_POINTS_PER_INCH as f32)
        .to_ceiled_size()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOP: BuildFlags = BuildFlags::BRAVE_COMPONENT_CONFIG;

    #[test]
    fn drm_decision_matches_original_branches() {
        // موافقة قائمة: تشغيل مهما كانت بقية المدخلات.
        assert_eq!(
            drm_opt_in_decision(DESKTOP, true, true, false, false),
            DrmOptInDecision::PlayWithWidevine
        );
        // الحالة العادية: صفحة طلبت، لا موافقة، السؤال مفعّل.
        assert_eq!(
            drm_opt_in_decision(DESKTOP, false, false, true, true),
            DrmOptInDecision::AskUserToEnable
        );
        // فروع يفتقدها قرار shell الحالي:
        // ملف Tor لا عرض (الجلب من Google بلا Tor في الأصل).
        assert_eq!(
            drm_opt_in_decision(DESKTOP, true, false, true, true),
            DrmOptInDecision::Blocked
        );
        // الصفحة لم تطلب Widevine: لا عرض استباقي.
        assert_eq!(
            drm_opt_in_decision(DESKTOP, false, false, true, false),
            DrmOptInDecision::Blocked
        );
        // Linux غير x64: لا عرض.
        let linux_arm = BuildFlags {
            is_linux: true,
            arch_cpu_x86_64: false,
            ..DESKTOP
        };
        assert_eq!(
            drm_opt_in_decision(linux_arm, false, false, true, true),
            DrmOptInDecision::Blocked
        );
        // إيقاف السؤال: حظر.
        assert_eq!(
            drm_opt_in_decision(DESKTOP, false, false, false, true),
            DrmOptInDecision::Blocked
        );
    }

    #[test]
    fn pdf_bitmap_size_scales_72_to_300_dpi_with_ceiling() {
        // بوصة واحدة: 72 نقطة -> 300 بكسل.
        assert_eq!(
            pdf_bitmap_size(SizeF {
                width: 72.0,
                height: 72.0
            }),
            Size {
                width: 300,
                height: 300
            }
        );
        // 100 × 300/72 = 416.66… فسقفها 417 كما المحوّل.
        assert_eq!(
            pdf_bitmap_size(SizeF {
                width: 100.0,
                height: 50.0
            }),
            Size {
                width: 417,
                height: 209
            }
        );
    }
}
