// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق C6-WALLET) — طبقة إعادة بناء من
//! عندنا وفق SPEC-AR.md بند 22، ليست ترجمة حرفية. غرضها
//! ربط GPC بلا كسر مفتاح المستخدم: الدالة المترجمة
//! حرفيًا ترجع `true` دائمًا عند غياب سياسة مفروضة
//! مهما كانت القيمة المخزنة، فتمرير مفتاح إعدادات
//! shell (`profile.gpc_enabled`) لها كما هو يجعل إطفاء
//! المستخدم بلا أثر (خطر MERGE3 الموثق). هذا الجسر
//! يفصل الطبقتين: سياسة مفروضة تحسم عبر الدالة
//! المترجمة، وبلا سياسة يحسم مفتاح المستخدم (افتراضيه
//! `true` في shell كما افتراضي pref الأصل).
//!
//! حدود: debounce لا مقابل له في shell وقائمة قواعده
//! خدمة بلا مقابل عندنا (بند 6) فلا يُربط هنا. حقن
//! `navigator.globalPrivacyControl` يبقى في shell
//! ويستهلك ناتج [`gpc_effective`] فقط. خطوات الربط في
//! `docs/TEAM6-WALLET-AR.md`.

use crate::global_privacy_control::is_global_privacy_control_enabled;
use crate::pref_service::{PrefService, Preference};

/// اسم pref ‏GPC كما الأصل، ليربطه shell بسجل prefs
/// عنده بدل كتابة النص من عنده.
pub use crate::global_privacy_control::pref_names::K_GLOBAL_PRIVACY_CONTROL_ENABLED as GPC_PREF;

/// محوّل قيمتين لحد `PrefService` المترجم: سياسة
/// مفروضة بقيمتها، أو غير مفروضة. ليس تنفيذ PrefService
/// إنتاجيًا؛ هو تمرير قيم shell الحالية للدالة الحرفية.
struct GpcPrefs {
    managed: Option<bool>,
}

impl PrefService for GpcPrefs {
    fn is_managed_preference(&self, name: &str) -> bool {
        name == GPC_PREF && self.managed.is_some()
    }
    fn get_boolean(&self, name: &str) -> bool {
        if name == GPC_PREF {
            self.managed.unwrap_or(true)
        } else {
            false
        }
    }
    fn find_preference(&self, name: &str) -> Option<Preference> {
        (name == GPC_PREF).then(|| Preference {
            name: name.to_string(),
            bool_value: self.get_boolean(name),
        })
    }
}

/// GPC الفعّال لطلب/صفحة: `policy` قيمة سياسة مفروضة
/// إن وُجدت (`Some`) فتحسم وحدها عبر الدالة المترجمة
/// حرفيًا، و`None` بلا سياسة فيحسم `user_enabled`
/// (مفتاح `profile.gpc_enabled` في shell، افتراضي
/// `true`). بهذا إطفاء المستخدم يعمل، وفرض السياسة
/// تشغيلًا أو إطفاءً يتقدم عليه كما الأصل.
pub fn gpc_effective(user_enabled: bool, policy: Option<bool>) -> bool {
    match policy {
        Some(_) => is_global_privacy_control_enabled(Some(&GpcPrefs { managed: policy })),
        None => user_enabled,
    }
}

/// ترويسة GPC بدلالات `shields_engine::gpc_header` في
/// shell حرفيًا: مفعّل يعني `Sec-GPC: 1`، ومطفأ لا
/// ترويسة. شرط Shields المفعلة في المضيف يبقى عنده.
pub fn gpc_header(enabled: bool) -> Option<(&'static str, &'static str)> {
    enabled.then_some(("Sec-GPC", "1"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_toggle_works_without_policy() {
        // الخطر الذي يمنعه الجسر: الدالة الحرفية وحدها
        // ترجع true هنا حتى والمستخدم مطفئ.
        assert!(gpc_effective(true, None));
        assert!(!gpc_effective(false, None));
    }

    #[test]
    fn managed_policy_overrides_user() {
        assert!(gpc_effective(false, Some(true)));
        assert!(!gpc_effective(true, Some(false)));
        assert!(gpc_effective(true, Some(true)));
        assert!(!gpc_effective(false, Some(false)));
    }

    #[test]
    fn header_and_pref_name_match_shell_and_origin() {
        assert_eq!(gpc_header(true), Some(("Sec-GPC", "1")));
        assert_eq!(gpc_header(false), None);
        assert_eq!(GPC_PREF, "brave.global_privacy_control_enabled");
        assert_eq!(gpc_header(gpc_effective(false, None)), None);
    }
}
