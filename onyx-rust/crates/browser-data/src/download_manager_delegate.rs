// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! قرار إتمام التنزيل مع تجريد بيانات IPTC — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `browser/download/brave_download_manager_delegate.h`
//!   (حقوق 2026): `IptcStrippingState` ومفتاحه.
//! - `browser/download/brave_download_manager_delegate.cc`
//!   (حقوق 2026): فروع `IsDownloadReadyForCompletion`
//!   بترتيبها و`OnImageMetadataStripped`.
//!
//! قلب التنزيلات (`ChromeDownloadManagerDelegate` و
//! `DownloadItem` و`DownloadCompletionBlocker`) عند
//! Chromium كما هو؛ هنا تخصيص Brave فقط. المداخل
//! (`feature_enabled` و`supported_image_path` ونتيجة
//! الأعلى) حدود ربط تمررها الطبقة المستدعية، وبدء مهمة
//! التجريد نفسها فعل ربط تعلنه النتيجة
//! [`DownloadReadyDecision::BlockedStrippingStarted`].
//!
//! بند 19: فرع `NOTREACHED` إيقاف فوري كما الأصل —
//! استحالته أن الحالة لا تُنشأ إلا و`stripping_started`
//! مضبوطة `true` في نفس المرور الأول قبل حفظها على
//! العنصر، فلا توجد حالة محفوظة لم يبدأ تجريدها إلا
//! بخلل برمجي. و`DCHECK_CURRENTLY_ON(UI)` و
//! `DCHECK(stripping_started)` يقابلهما `debug_assert!`.

/// يقابل `IptcStrippingState::kUserDataKey`.
pub const K_USER_DATA_KEY: &str = "brave.image_metadata_strip_data_key";

/// سمات مهمة التجريد كما في الأصل حرفيًا:
/// `{base::MayBlock(), base::TaskPriority::USER_VISIBLE,
/// base::TaskShutdownBehavior::SKIP_ON_SHUTDOWN}` وعميل
/// `StrippingClient::kDownloadManager`، ومدخلها
/// `item->GetFullPath()` وردها `OnImageMetadataStripped`
/// برقم التنزيل عبر WeakPtr.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrippingTaskSpec {
    /// يقابل `base::MayBlock()`.
    pub may_block: bool,
    /// يقابل `base::TaskPriority::USER_VISIBLE`.
    pub user_visible_priority: bool,
    /// يقابل `base::TaskShutdownBehavior::SKIP_ON_SHUTDOWN`.
    pub skip_on_shutdown: bool,
}

/// سمات مهمة التجريد الثابتة في الأصل.
pub const STRIPPING_TASK_SPEC: StrippingTaskSpec = StrippingTaskSpec {
    may_block: true,
    user_visible_priority: true,
    skip_on_shutdown: true,
};

/// يقابل `BraveDownloadManagerDelegate::IptcStrippingState`
/// (الموروث من `DownloadCompletionBlocker` عند Chromium):
/// `stripping_started` علم الأصل، و`complete` و
/// `callback_set` تمثيل حد الربط لحالتي
/// `is_complete()` و`set_callback()` في الأعلى.
// الأصل يحذف النسخ والإسناد (`= delete`) فلا Clone/Copy هنا.
#[derive(Debug, PartialEq, Eq, Default)]
pub struct IptcStrippingState {
    /// A flag to ensure we perform the stripping only once.
    pub stripping_started: bool,
    complete: bool,
    callback_set: bool,
}

impl IptcStrippingState {
    /// يقابل `is_complete()` في `DownloadCompletionBlocker`.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// يقابل `set_callback(...)`: يستبدل رد الاستئناف.
    pub fn set_callback(&mut self) {
        self.callback_set = true;
    }

    /// هل عُيّن رد استئناف؟ (حد ربط للاختبار.)
    pub fn callback_set(&self) -> bool {
        self.callback_set
    }

    /// يقابل `CompleteDownload()`: يعلّم الاكتمال ويشغّل
    /// رد الاستئناف إن وجد؛ يعيد هل كان رد موجودًا.
    pub fn complete_download(&mut self) -> bool {
        self.complete = true;
        let had_callback = self.callback_set;
        self.callback_set = false;
        had_callback
    }
}

/// نتيجة `IsDownloadReadyForCompletion` بفروع الأصل.
#[derive(Debug, PartialEq, Eq)]
pub enum DownloadReadyDecision {
    /// التفويض الكامل للأعلى
    /// (`ChromeDownloadManagerDelegate::...`) ونتيجته.
    DelegateToUpstream(bool),
    /// المرور الثاني بعد اكتمال التجريد: `return true`
    /// بلا استدعاء الأعلى مجددًا.
    ReadyAfterStripping,
    /// التجريد جارٍ: تحديث رد الاستئناف و`return false`.
    BlockedStrippingInFlight,
    /// المرور الأول والأعلى جاهز: أُنشئت الحالة وبدأ
    /// التجريد و`return false`؛ على حد الربط حفظ الحالة
    /// على العنصر بمفتاح [`K_USER_DATA_KEY`] وبدء مهمة
    /// `RemoveIptcMetadata` خارج خيط الواجهة.
    BlockedStrippingStarted(IptcStrippingState),
    /// المرور الأول والأعلى غير جاهز: `return false`
    /// بلا إنشاء حالة.
    BlockedUpstreamNotReady,
}

/// يقابل `IsDownloadReadyForCompletion(item, callback)`
/// بترتيب فروع الأصل حرفيًا. `upstream_ready` يُستدعى
/// فقط حيث يستدعي الأصل دالة الأعلى، و`state` حالة
/// العنصر المحفوظة إن وجدت.
pub fn is_download_ready_for_completion(
    on_ui_thread: bool,
    feature_enabled: bool,
    supported_image_path: bool,
    state: Option<&mut IptcStrippingState>,
    upstream_ready: impl FnOnce() -> bool,
) -> DownloadReadyDecision {
    // DCHECK_CURRENTLY_ON(content::BrowserThread::UI)
    debug_assert!(on_ui_thread);

    if !feature_enabled {
        return DownloadReadyDecision::DelegateToUpstream(upstream_ready());
    }

    // On Android the target path is a MediaStore content URI
    // (content://media/...) with no extension. On Desktop, this
    // falls back to the target basename which is correct.
    if !supported_image_path {
        return DownloadReadyDecision::DelegateToUpstream(upstream_ready());
    }

    if let Some(state) = state {
        // Second pass after OnImageMetadataStripped(): stripping
        // only starts after upstream already returned true, so do
        // not call upstream again.
        if state.is_complete() {
            return DownloadReadyDecision::ReadyAfterStripping;
        }

        // Stripping already in flight: refresh the resume callback
        // and keep blocking. Upstream has already returned ready
        // on a prior pass.
        if state.stripping_started {
            state.set_callback();
            return DownloadReadyDecision::BlockedStrippingInFlight;
        }

        // NOTREACHED() في الأصل: إيقاف فوري (بند 19).
        panic!(
            "Stripping has not started but we somehow created a valid \
             IptcStrippingState."
        );
    }

    // First pass for a strippable image: require upstream
    // readiness, then take over completion for metadata stripping.
    if !upstream_ready() {
        return DownloadReadyDecision::BlockedUpstreamNotReady;
    }

    let mut state = IptcStrippingState::default();
    state.set_callback();
    state.stripping_started = true;
    DownloadReadyDecision::BlockedStrippingStarted(state)
}

/// نتيجة `OnImageMetadataStripped` عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrippedOutcome {
    /// هل استُدعي `CompleteDownload()` على الحالة؟
    pub completed_download: bool,
    /// هل يُسجَّل مقياس FBMD (`RecordFbmd`)؟
    pub record_fbmd: bool,
}

/// يقابل `OnImageMetadataStripped(download_id, stripped)`:
/// البحث عن العنصر والحالة عند حد الربط يمرر `state`
/// (‏`None` إن حُذف التنزيل أو لا حالة)، وسلسلة فحص
/// المقاييس الثلاثية في الأصل تمرر بترتيبها
/// (`g_brave_browser_process` ثم
/// `process_misc_metrics()` ثم
/// `image_metadata_stripper_metrics()`) بقصر الدائرة.
/// التعليق
/// الأصلي: «Marks the download as completed once the iptc
/// metadata is stripped. `stripped` is true only when FBMD
/// IPTC metadata was actually removed; the download is
/// completed either way.»
pub fn on_image_metadata_stripped(
    on_ui_thread: bool,
    state: Option<&mut IptcStrippingState>,
    browser_process_present: bool,
    process_misc_metrics_present: bool,
    stripper_metrics_present: bool,
    stripped: bool,
) -> StrippedOutcome {
    // DCHECK_CURRENTLY_ON(content::BrowserThread::UI)
    debug_assert!(on_ui_thread);

    let mut completed_download = false;
    if let Some(state) = state {
        if !state.is_complete() {
            // DCHECK(state->stripping_started)
            debug_assert!(state.stripping_started);
            state.complete_download();
            completed_download = true;
        }
    }

    // Record the metrics.
    let record_fbmd = browser_process_present
        && process_misc_metrics_present
        && stripper_metrics_present
        && stripped;

    StrippedOutcome {
        completed_download,
        record_fbmd,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn user_data_key_is_literal() {
        assert_eq!(K_USER_DATA_KEY, "brave.image_metadata_strip_data_key");
        assert!(!IptcStrippingState::default().stripping_started);
    }

    #[test]
    fn feature_disabled_delegates_to_upstream() {
        let calls = Cell::new(0);
        let decision = is_download_ready_for_completion(true, false, true, None, || {
            calls.set(calls.get() + 1);
            true
        });
        assert_eq!(decision, DownloadReadyDecision::DelegateToUpstream(true));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn unsupported_path_delegates_to_upstream() {
        let decision = is_download_ready_for_completion(true, true, false, None, || false);
        assert_eq!(decision, DownloadReadyDecision::DelegateToUpstream(false));
    }

    #[test]
    fn complete_state_ready_without_upstream_call() {
        let mut state = IptcStrippingState {
            stripping_started: true,
            ..Default::default()
        };
        state.complete_download();
        let decision = is_download_ready_for_completion(true, true, true, Some(&mut state), || {
            panic!("upstream must not be called on second pass")
        });
        assert_eq!(decision, DownloadReadyDecision::ReadyAfterStripping);
    }

    #[test]
    fn in_flight_state_refreshes_callback_and_blocks() {
        let mut state = IptcStrippingState {
            stripping_started: true,
            ..Default::default()
        };
        let decision = is_download_ready_for_completion(true, true, true, Some(&mut state), || {
            panic!("upstream must not be called while stripping")
        });
        assert_eq!(decision, DownloadReadyDecision::BlockedStrippingInFlight);
        assert!(state.callback_set());
    }

    #[test]
    #[should_panic(expected = "Stripping has not started")]
    fn state_without_stripping_started_is_notreached() {
        // بند 19: فرع NOTREACHED إيقاف فوري كما الأصل.
        let mut state = IptcStrippingState::default();
        let _ = is_download_ready_for_completion(true, true, true, Some(&mut state), || true);
    }

    // بند 20: DCHECKات الأصل الثلاثة `debug_assert!`
    // فقط — توقف في debug ولا توقف في release.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn ready_dcheck_fires_off_ui_thread_in_debug() {
        let _ = is_download_ready_for_completion(false, false, true, None, || true);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn stripped_dcheck_fires_off_ui_thread_in_debug() {
        let _ = on_image_metadata_stripped(false, None, false, false, false, false);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn stripped_dcheck_fires_without_stripping_started_in_debug() {
        let mut state = IptcStrippingState::default();
        let _ = on_image_metadata_stripped(true, Some(&mut state), false, false, false, false);
    }

    #[test]
    fn first_pass_upstream_not_ready_blocks_without_state() {
        let decision = is_download_ready_for_completion(true, true, true, None, || false);
        assert_eq!(decision, DownloadReadyDecision::BlockedUpstreamNotReady);
    }

    #[test]
    fn first_pass_upstream_ready_starts_stripping() {
        let decision = is_download_ready_for_completion(true, true, true, None, || true);
        match decision {
            DownloadReadyDecision::BlockedStrippingStarted(state) => {
                assert!(state.stripping_started);
                assert!(state.callback_set());
                assert!(!state.is_complete());
            }
            other => panic!("unexpected decision: {other:?}"),
        }
    }

    #[test]
    fn stripped_completes_download_either_way_and_records_only_when_stripped() {
        let mut state = IptcStrippingState {
            stripping_started: true,
            ..Default::default()
        };
        state.set_callback();
        let outcome = on_image_metadata_stripped(true, Some(&mut state), true, true, true, false);
        assert!(outcome.completed_download);
        assert!(!outcome.record_fbmd);
        assert!(state.is_complete());

        // Already complete: no second CompleteDownload.
        let outcome = on_image_metadata_stripped(true, Some(&mut state), true, true, true, true);
        assert!(!outcome.completed_download);
        assert!(outcome.record_fbmd);
    }

    #[test]
    fn stripping_task_spec_is_literal() {
        assert_eq!(
            STRIPPING_TASK_SPEC,
            StrippingTaskSpec {
                may_block: true,
                user_visible_priority: true,
                skip_on_shutdown: true,
            }
        );
    }

    #[test]
    fn metrics_chain_requires_all_three_levels() {
        for (a, b, c) in [
            (false, true, true),
            (true, false, true),
            (true, true, false),
        ] {
            let outcome = on_image_metadata_stripped(true, None, a, b, c, true);
            assert!(!outcome.record_fbmd);
        }
        let outcome = on_image_metadata_stripped(true, None, true, true, true, true);
        assert!(outcome.record_fbmd);
    }

    #[test]
    fn stripped_without_item_or_reporter_is_quiet() {
        let outcome = on_image_metadata_stripped(true, None, false, true, true, true);
        assert_eq!(
            outcome,
            StrippedOutcome {
                completed_download: false,
                record_fbmd: false
            }
        );
    }
}
