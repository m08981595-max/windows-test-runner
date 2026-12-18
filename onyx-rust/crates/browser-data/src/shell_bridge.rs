// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق MERGE2، موجة 20 فريقًا) — طبقة
//! إعادة بناء من عندنا وفق SPEC-AR.md بندي 22 و23، ليست
//! ترجمة حرفية ولا تدّعي ذلك. غرضها أن يستهلك
//! `crates/shell` قرارات هذه الحزمة المترجمة حرفيًا
//! بأنواع بسيطة بدل إعادة اشتقاقها داخل shell أو تركها
//! غير مربوطة: كل دالة هنا تفوّض لوحدة مترجمة ولا تضيف
//! فرع قرار من عندها إلا تحويل التمثيل (عتبة أيام إلى
//! حد زمني Unix يقارنه مخزن تاريخ shell).
//!
//! حالة الدمج وقت الكتابة: shell لا يعتمد على هذه الحزمة
//! أصلًا (تنزيلاته وإشاراته وتاريخه وجلسته في
//! `data_stage4`/`stage6_core` بمنطق خاص)، فلا احتفاظ
//! تاريخ يُطبَّق ولا تجريد IPTC عند إتمام التنزيل.
//! خطوات الربط المطلوبة في shell موثقة في
//! `docs/TEAM20-MERGE2-DATA-EXT-AR.md`.

use crate::download_manager_delegate::{
    is_download_ready_for_completion, DownloadReadyDecision, IptcStrippingState,
};
use crate::history_retention::{
    history_retention_days_to_time_delta, k_top_sites_number, HistoryRetentionThreshold,
};

/// اسم pref الاحتفاظ بالتاريخ كما الأصل
/// (`brave.history.retention_days`)، ليربطه shell بسجل
/// prefs عنده بدل كتابة النص من عنده.
pub use crate::history_retention::K_BRAVE_HISTORY_RETENTION_DAYS as HISTORY_RETENTION_PREF;
/// افتراضي الاحتفاظ (90 يومًا) كما الأصل.
pub use crate::history_retention::K_DEFAULT_HISTORY_RETENTION_DAYS as HISTORY_RETENTION_DEFAULT_DAYS;
/// قيمة «للأبد» (-1) كما الأصل.
pub use crate::history_retention::K_KEEP_HISTORY_FOREVER as HISTORY_KEEP_FOREVER;
/// مفاتيح جلسة Brave الأربعة كما الأصل، لاستعمالها عند
/// تبادل بيانات جلسة مع صيغة الأصل؛ صيغة جلسة shell
/// الحالية خاصة بها ولا تحملها بعد (عيب دمج موثق).
pub use crate::session_keys::{
    K_BRAVE_PINNED_TAB_URL_KEY, K_BRAVE_TREE_NODE_COLLAPSED_KEY, K_BRAVE_TREE_NODE_ID_KEY,
    K_BRAVE_TREE_PARENT_NODE_ID_KEY,
};

/// حد الاحتفاظ بالتاريخ بثواني Unix: سجل زيارته أقدم
/// من الحد منتهٍ، وعند الحد نفسه يبقى. `None` يعني
/// الاحتفاظ للأبد (قيمة pref ‏-1 في الأصل). تحويل
/// العتبة نفسه بفروع الأصل في
/// [`history_retention_days_to_time_delta`]: صفر أو سالب
/// غير -1 يرجع للافتراضي 90 يومًا لا «حذف الكل».
pub fn history_retention_cutoff_unix(now_unix: i64, retention_days_pref: i32) -> Option<i64> {
    match history_retention_days_to_time_delta(retention_days_pref) {
        HistoryRetentionThreshold::Max => None,
        HistoryRetentionThreshold::Days(days) => {
            Some(now_unix.saturating_sub(i64::from(days).saturating_mul(86_400)))
        }
    }
}

/// هل انتهى سجل تاريخ واحد بحسب pref الاحتفاظ؟ يفوّض
/// لـ[`history_retention_cutoff_unix`]؛ مخزن shell يحتفظ
/// بما ليست منتهية. سجل بوقت 0 (صيغة قديمة بلا وقت)
/// منتهٍ متى وُجد حد، فلا يعيش للأبد صامتًا.
pub fn history_record_expired(visited_unix: i64, now_unix: i64, retention_days_pref: i32) -> bool {
    match history_retention_cutoff_unix(now_unix, retention_days_pref) {
        None => false,
        Some(cutoff) => visited_unix < cutoff,
    }
}

/// بوابة إتمام تنزيل shell: تفويض مباشر لقرار الأصل في
/// [`is_download_ready_for_completion`] بافتراض خيط
/// الواجهة (shell ينادي من خيط واجهته؛ `DCHECK` الأصل
/// يبقى `debug_assert!` داخل المفوَّض إليه). بلا هذا
/// الربط يُتمّ shell تنزيل الصور بلا تجريد IPTC كما
/// يفعل Brave، وهو اختلاف سلوك لا اختلاف شكل.
pub fn download_completion_gate(
    feature_enabled: bool,
    supported_image_path: bool,
    state: Option<&mut IptcStrippingState>,
    upstream_ready: impl FnOnce() -> bool,
) -> DownloadReadyDecision {
    is_download_ready_for_completion(
        true,
        feature_enabled,
        supported_image_path,
        state,
        upstream_ready,
    )
}

/// عدد مواقع قمة NTP كما الأصل (12، و15 على Android)،
/// بدل رقم يختاره shell من عنده لقائمة اختصاراته.
pub fn top_sites_limit(is_android: bool) -> usize {
    k_top_sites_number(is_android)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    #[test]
    fn retention_cutoff_branches_match_original_threshold() {
        // -1 للأبد: لا حد.
        assert_eq!(history_retention_cutoff_unix(NOW, -1), None);
        assert!(!history_record_expired(0, NOW, -1));
        // 90 افتراضيًا، وصفر/سالب آخر يرجعان له لا لحذف الكل.
        let ninety = NOW - 90 * 86_400;
        assert_eq!(history_retention_cutoff_unix(NOW, 90), Some(ninety));
        assert_eq!(history_retention_cutoff_unix(NOW, 0), Some(ninety));
        assert_eq!(history_retention_cutoff_unix(NOW, -2), Some(ninety));
        // قيمة صريحة كما هي.
        assert_eq!(
            history_retention_cutoff_unix(NOW, 30),
            Some(NOW - 30 * 86_400)
        );
    }

    #[test]
    fn retention_boundary_keeps_record_at_cutoff() {
        let cutoff = NOW - 90 * 86_400;
        assert!(!history_record_expired(cutoff, NOW, 90));
        assert!(history_record_expired(cutoff - 1, NOW, 90));
        assert!(!history_record_expired(NOW, NOW, 90));
        // سجل بلا وقت (0) ينتهي متى وُجد حد.
        assert!(history_record_expired(0, NOW, 90));
    }

    #[test]
    fn download_gate_delegates_original_branches() {
        // الميزة مطفأة أو المسار غير صورة مدعومة: تفويض للأعلى.
        assert_eq!(
            download_completion_gate(false, true, None, || true),
            DownloadReadyDecision::DelegateToUpstream(true)
        );
        assert_eq!(
            download_completion_gate(true, false, None, || false),
            DownloadReadyDecision::DelegateToUpstream(false)
        );
        // صورة مدعومة والأعلى غير جاهز: حظر بلا حالة.
        assert_eq!(
            download_completion_gate(true, true, None, || false),
            DownloadReadyDecision::BlockedUpstreamNotReady
        );
        // المرور الأول والأعلى جاهز: يبدأ التجريد ويحظر الإتمام.
        match download_completion_gate(true, true, None, || true) {
            DownloadReadyDecision::BlockedStrippingStarted(state) => {
                assert!(state.stripping_started);
                assert!(state.callback_set());
            }
            other => panic!("expected stripping to start, got {other:?}"),
        }
    }

    #[test]
    fn top_sites_limit_matches_original() {
        assert_eq!(top_sites_limit(false), 12);
        assert_eq!(top_sites_limit(true), 15);
    }
}
