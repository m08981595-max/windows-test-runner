// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية للمنطق النقي وقرارات
//! `components/cosmetic_filters/renderer/cosmetic_filters_js_render_frame_observer.{h,cc}`
//! (brave-core commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، 1.104.1):
//! تهيئة العالم المعزول مرة واحدة، وقرارات
//! `ReadyToCommitNavigation` و`RunScriptsAtDocumentStart` و
//! `DidCreateScriptContext` بفروعها وترتيبها.
//!
//! حدود بلا تنفيذ مخترع (عيوب صريحة في
//! `docs/WAVE11-COSMETIC-FILTERS-AR.md`):
//! - COSM-10: `content::RenderFrameObserver` و
//!   `RenderFrameObserverTracker` و`base::OneShotEvent` و
//!   `WeakPtrFactory` و`blink::SetIsolatedWorldInfo` و`GURL`
//!   و`url::Origin` وميزة `kCosmeticFilteringSyncLoad`
//!   (مفعلة افتراضيًا باسم `"CosmeticFilterSyncLoad"` في
//!   `brave_shields/core/common/features.cc`) حدود Chromium؛
//!   تُمرَّر نتائجها كقيم ويُمثَّل `ready_` بعلم إشارة.
//! - `DCHECK_EQ` الوحيد في المكوّن (سطر 31) يقابله
//!   `debug_assert_eq!` بنفس الرسالة (SPEC بندا 19/20)؛
//!   لا `CHECK` ولا `NOTREACHED` في هذا الملف.

/// مقابل `kSecurityOrigin`.
pub const K_SECURITY_ORIGIN: &str = "chrome://cosmetic_filters";

/// مقابل `kContentSecurityPolicy`: CSP فارغ حتى لا يُستعمل
/// CSP العالم الرئيسي في العالم المعزول (تعليق الأصل).
pub const K_CONTENT_SECURITY_POLICY: &str = "";

/// مقابل حالة `EnsureIsolatedWorldInitialized`: متغير
/// `static std::optional<int> last_used_world_id` في الأصل.
/// مشاركته على مستوى العملية حدّ موثق ضمن COSM-10.
#[derive(Debug, Default)]
pub struct IsolatedWorldInit {
    last_used_world_id: Option<i32>,
}

impl IsolatedWorldInit {
    /// مقابل `EnsureIsolatedWorldInitialized(world_id)`:
    /// إن سبقت التهيئة عودة مبكرة مع `DCHECK_EQ` أن
    /// المعرّف نفسه دائمًا؛ وإلا يُحفظ المعرّف ويُضبط
    /// `WebIsolatedWorldInfo` عند الحدّ بأصل أمان
    /// [`K_SECURITY_ORIGIN`] وCSP فارغ. يعيد هل حدثت
    /// التهيئة الآن.
    pub fn ensure_isolated_world_initialized(&mut self, world_id: i32) -> bool {
        if let Some(last_used_world_id) = self.last_used_world_id {
            // Early return since the isolated world info. is
            // already initialized. (تعليق الأصل)
            debug_assert_eq!(
                last_used_world_id, world_id,
                "EnsureIsolatedWorldInitialized should always be called with the same |world_id|"
            );
            return false;
        }

        self.last_used_world_id = Some(world_id);
        true
    }
}

/// قرار `ReadyToCommitNavigation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadyToCommitDecision {
    /// هل يُستبدل الرابط برابط أصل أمان الإطار الرئيسي
    /// (رابط فارغ أو غير صالح أو `about:blank`).
    pub use_fallback_url: bool,
    pub action: ReadyToCommitAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadyToCommitAction {
    /// مخطط غير HTTP/HTTPS: عودة بلا معالجة.
    Return,
    /// ميزة `kCosmeticFilteringSyncLoad` مفعلة:
    /// `ProcessURL(url, std::nullopt)` متزامنًا، وتُشعَل
    /// `ready_` إن أعاد `true`.
    ProcessUrlSync,
    /// `ProcessURL(url, callback)` غير متزامن؛ الإشارة عند
    /// `OnProcessURL`.
    ProcessUrlAsync,
}

/// مقابل قرار `ReadyToCommitNavigation(document_loader)`:
/// قبل القرار يعيد الأصل إنشاء `ready_` ويبطل المؤشرات
/// الضعيفة حتى لا تأتي callbacks من تحميل الرابط السابق —
/// أثرا حدّ موثقان ضمن COSM-10 ويمثلهما تصفير علم الإشارة
/// في [`CosmeticFiltersJsRenderFrameObserver`].
/// `fallback_url_scheme_is_http_or_https` هي
/// `SchemeIsHTTPOrHTTPS()` بعد الاستبدال المحتمل برابط
/// الأصل، و`url_scheme_is_http_or_https` قبلها؛ أيّهما
/// يُفحص يقرره فرع الاستبدال كما في الأصل.
#[allow(clippy::too_many_arguments)]
pub fn ready_to_commit_navigation_decision(
    url_is_empty: bool,
    url_is_valid: bool,
    url_spec_is_about_blank: bool,
    url_scheme_is_http_or_https: bool,
    fallback_url_scheme_is_http_or_https: bool,
    cosmetic_filtering_sync_load_enabled: bool,
) -> ReadyToCommitDecision {
    // قد توجد روابط فارغة وغير صالحة و"about:blank"، ويجب
    // أن ترجع إلى قواعد الإطار الرئيسي (تعليق الأصل).
    let use_fallback_url = url_is_empty || !url_is_valid || url_spec_is_about_blank;

    let scheme_is_http_or_https = if use_fallback_url {
        fallback_url_scheme_is_http_or_https
    } else {
        url_scheme_is_http_or_https
    };
    if !scheme_is_http_or_https {
        return ReadyToCommitDecision {
            use_fallback_url,
            action: ReadyToCommitAction::Return,
        };
    }

    ReadyToCommitDecision {
        use_fallback_url,
        action: if cosmetic_filtering_sync_load_enabled {
            ReadyToCommitAction::ProcessUrlSync
        } else {
            ReadyToCommitAction::ProcessUrlAsync
        },
    }
}

/// مقابل `cosmetic_filters::CosmeticFiltersJsRenderFrameObserver`
/// بحالته النقية: ينتظر تحميل الصفحة ثم يضيف كائن عامل
/// JavaScript (تعليق الأصل). مقبض `CosmeticFiltersJSHandler`
/// وإغلاق `get_de_amp_enabled` والمؤشرات الضعيفة حدود
/// (COSM-10).
#[derive(Debug)]
pub struct CosmeticFiltersJsRenderFrameObserver {
    isolated_world_id: i32,
    /// علم إشارة `ready_` (`base::OneShotEvent`).
    ready_signaled: bool,
    /// عدد callbacks المعلقة بـ`ready_->Post` قبل الإشارة:
    /// كل `RunScriptsAtDocumentStart` قبل الجاهزية ينشر
    /// `ApplyRules` واحدة، وكلها تعمل عند الإشارة؛ إعادة
    /// إنشاء `ready_` في تنقل جديد تسقط المعلقة على
    /// الحدث القديم كما في الأصل (مراجعة 8).
    pending_apply_rules: usize,
    /// مقابل `url_` المخزَّن في `DidStartNavigation`.
    url: String,
}

impl CosmeticFiltersJsRenderFrameObserver {
    pub fn new(isolated_world_id: i32) -> Self {
        Self {
            isolated_world_id,
            ready_signaled: false,
            pending_apply_rules: 0,
            url: String::new(),
        }
    }

    pub fn isolated_world_id(&self) -> i32 {
        self.isolated_world_id
    }

    pub fn ready_is_signaled(&self) -> bool {
        self.ready_signaled
    }

    /// مقابل `DidStartNavigation(url, navigation_type)`:
    /// يخزن الرابط فقط؛ نوع التنقل غير مستعمل في الأصل.
    pub fn did_start_navigation(&mut self, url: &str) {
        self.url = url.to_string();
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn has_url(&self) -> bool {
        !self.url.is_empty()
    }

    pub fn pending_apply_rules(&self) -> usize {
        self.pending_apply_rules
    }

    /// بداية مقابل `ReadyToCommitNavigation`: إعادة إنشاء
    /// `ready_` (علم إشارة مصفَّر وcallbacks معلقة على
    /// الحدث القديم ساقطة) قبل القرار. إبطال المؤشرات
    /// الضعيفة حدّ (COSM-10).
    pub fn begin_ready_to_commit_navigation(&mut self) {
        self.ready_signaled = false;
        self.pending_apply_rules = 0;
    }

    /// إشارة `ready_` وتفريغ المعلقة: يعيد عدد مرات
    /// `ApplyRules` الواجب تشغيلها الآن عند الحدّ.
    fn signal_ready(&mut self) -> usize {
        self.ready_signaled = true;
        let pending = self.pending_apply_rules;
        self.pending_apply_rules = 0;
        pending
    }

    /// إتمام المسار المتزامن: إن أعاد `ProcessURL` قيمة
    /// `true` تُشعَل `ready_` (`ready_->Signal()`) ويُعاد
    /// عدد المعلقة الواجب تشغيلها؛ وإن أعاد `false` لا
    /// إشارة وتبقى المعلقة معلقة كما في الأصل.
    pub fn on_sync_process_url_result(&mut self, process_url_result: bool) -> usize {
        if process_url_result {
            self.signal_ready()
        } else {
            0
        }
    }

    /// مقابل `OnProcessURL`: إشارة `ready_`، ويُعاد عدد
    /// المعلقة الواجب تشغيلها الآن.
    pub fn on_process_url(&mut self) -> usize {
        self.signal_ready()
    }

    /// مقابل قرار `RunScriptsAtDocumentStart`: إن كانت
    /// `ready_` مشعلة تُطبق القواعد الآن (`ApplyRules`)،
    /// وإلا تُنشر (`ready_->Post`) لتُطبق عند الإشارة —
    /// وكل نشر قبل الإشارة يتراكم. يعيد هل تُطبق الآن.
    pub fn run_scripts_at_document_start(&mut self) -> bool {
        if self.ready_signaled {
            true
        } else {
            self.pending_apply_rules += 1;
            false
        }
    }

    /// مقابل قرار `DidCreateScriptContext(context, world_id)`:
    /// عالم غير عالم العزل يعني عودة؛ وإلا يُضاف كائن
    /// JavaScript إلى الإطار عند الحدّ. يعيد هل يُضاف.
    pub fn did_create_script_context(&self, world_id: i32) -> bool {
        world_id == self.isolated_world_id
    }

    /// مقابل `DidCreateNewDocument`: تهيئة العالم المعزول
    /// بمعرّف هذا المراقب. يعيد هل حدثت التهيئة الآن.
    pub fn did_create_new_document(&self, init: &mut IsolatedWorldInit) -> bool {
        init.ensure_isolated_world_initialized(self.isolated_world_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_world_initialized_once() {
        let mut init = IsolatedWorldInit::default();
        assert!(init.ensure_isolated_world_initialized(5));
        assert!(!init.ensure_isolated_world_initialized(5));
        assert!(!init.ensure_isolated_world_initialized(5));
    }

    /// بندا 19/20: `DCHECK_EQ` يقابله `debug_assert_eq!`
    /// فقط — يوقف في debug ولا يوقف في release (عودة
    /// مبكرة كما في الأصل).
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "should always be called with the same |world_id|")]
    fn isolated_world_different_id_debug_asserts() {
        let mut init = IsolatedWorldInit::default();
        init.ensure_isolated_world_initialized(5);
        init.ensure_isolated_world_initialized(6);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn isolated_world_different_id_release_returns_early() {
        let mut init = IsolatedWorldInit::default();
        assert!(init.ensure_isolated_world_initialized(5));
        assert!(!init.ensure_isolated_world_initialized(6));
    }

    #[test]
    fn ready_to_commit_fallback_cases() {
        // فارغ / غير صالح / about:blank: رجوع لرابط الأصل،
        // ومخططه هو المفحوص.
        for (empty, valid, blank) in [
            (true, true, false),
            (false, false, false),
            (false, true, true),
        ] {
            let decision =
                ready_to_commit_navigation_decision(empty, valid, blank, false, true, true);
            assert!(decision.use_fallback_url);
            assert_eq!(decision.action, ReadyToCommitAction::ProcessUrlSync);
        }
        // رابط أصل غير HTTP/HTTPS: عودة رغم fallback.
        let decision = ready_to_commit_navigation_decision(true, true, false, true, false, true);
        assert!(decision.use_fallback_url);
        assert_eq!(decision.action, ReadyToCommitAction::Return);
    }

    #[test]
    fn ready_to_commit_scheme_and_sync_branches() {
        // رابط عادي غير HTTP/HTTPS: عودة بلا fallback.
        let decision = ready_to_commit_navigation_decision(false, true, false, false, true, true);
        assert!(!decision.use_fallback_url);
        assert_eq!(decision.action, ReadyToCommitAction::Return);
        // ميزة التحميل المتزامن معطلة: مسار غير متزامن.
        let decision = ready_to_commit_navigation_decision(false, true, false, true, false, false);
        assert_eq!(decision.action, ReadyToCommitAction::ProcessUrlAsync);
        // مفعلة: متزامن.
        let decision = ready_to_commit_navigation_decision(false, true, false, true, false, true);
        assert_eq!(decision.action, ReadyToCommitAction::ProcessUrlSync);
    }

    #[test]
    fn observer_ready_lifecycle() {
        let mut observer = CosmeticFiltersJsRenderFrameObserver::new(3);
        assert!(!observer.has_url());
        observer.did_start_navigation("https://example.com/");
        assert!(observer.has_url());
        assert_eq!(observer.url(), "https://example.com/");
        assert!(!observer.run_scripts_at_document_start());
        // مسار متزامن فاشل: لا إشارة.
        observer.begin_ready_to_commit_navigation();
        assert_eq!(observer.on_sync_process_url_result(false), 0);
        assert!(!observer.ready_is_signaled());
        // مسار متزامن ناجح: إشارة وتطبيق فوري.
        observer.begin_ready_to_commit_navigation();
        assert_eq!(observer.on_sync_process_url_result(true), 0);
        assert!(observer.ready_is_signaled());
        assert!(observer.run_scripts_at_document_start());
        // تنقل جديد يصفّر، وcallback غير المتزامن يشعل.
        observer.begin_ready_to_commit_navigation();
        assert!(!observer.ready_is_signaled());
        assert_eq!(observer.on_process_url(), 0);
        assert!(observer.ready_is_signaled());
    }

    #[test]
    fn observer_pending_apply_rules_queue_and_drop_on_navigation() {
        let mut observer = CosmeticFiltersJsRenderFrameObserver::new(3);
        // نشران قبل الجاهزية يتراكمان كما في OneShotEvent.
        assert!(!observer.run_scripts_at_document_start());
        assert!(!observer.run_scripts_at_document_start());
        assert_eq!(observer.pending_apply_rules(), 2);
        // إشارة غير متزامنة تفرّغ الاثنتين.
        assert_eq!(observer.on_process_url(), 2);
        assert_eq!(observer.pending_apply_rules(), 0);
        // بعد الإشارة التطبيق فوري بلا تعليق.
        assert!(observer.run_scripts_at_document_start());
        assert_eq!(observer.pending_apply_rules(), 0);
        // تنقل جديد يسقط المعلقة على الحدث القديم.
        observer.begin_ready_to_commit_navigation();
        assert!(!observer.run_scripts_at_document_start());
        observer.begin_ready_to_commit_navigation();
        assert_eq!(observer.pending_apply_rules(), 0);
        assert_eq!(observer.on_sync_process_url_result(true), 0);
    }

    #[test]
    fn observer_script_context_world_filter() {
        let observer = CosmeticFiltersJsRenderFrameObserver::new(3);
        assert!(observer.did_create_script_context(3));
        assert!(!observer.did_create_script_context(0));
        assert!(!observer.did_create_script_context(4));
    }

    #[test]
    fn observer_new_document_initializes_isolated_world() {
        let observer = CosmeticFiltersJsRenderFrameObserver::new(9);
        let mut init = IsolatedWorldInit::default();
        assert!(observer.did_create_new_document(&mut init));
        assert!(!observer.did_create_new_document(&mut init));
        assert_eq!(K_SECURITY_ORIGIN, "chrome://cosmetic_filters");
        assert_eq!(K_CONTENT_SECURITY_POLICY, "");
    }
}
