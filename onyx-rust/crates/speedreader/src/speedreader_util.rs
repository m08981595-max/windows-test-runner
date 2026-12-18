/* Copyright (c) 2021 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! أدوات Speedreader: آلة حالات التقطير و`DistillPage` —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/speedreader/speedreader_util.h`
//! - `components/speedreader/speedreader_util.cc`
//!
//! لا اختبار أصلي لآلة الحالات ولا لـ`DistillPage` في اللقطة
//! (`speedreader_util_unittest.cc` يختبر `IsURLLooksReadable`
//! فقط، وانعكاسه في [`crate::url_readable_hints`])؛ اختبارات
//! أسفل الملف من عندنا على كل فرع انتقال وفروع `DistillPage`.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `SpeedreaderService` و`SpeedreaderRewriterService`
//!   (وحدتان أخريان في المكوّن نفسه لم تُترجما بعد) و`Rewriter`
//!   (غلاف C++ حول مكتبة Rust الأصلية في
//!   `components/speedreader/rust/ffi/`، انظر وثيقة الموجة):
//!   واجهات trait بأسماء الأصل والعمليات التي يستدعيها هذا
//!   الملف فقط، بلا تنفيذ إنتاجي حتى تُترجم تلك الوحدات
//!   ويقوم الربط.
//! - `base::ThreadPool::PostTaskAndReplyWithResult` بسمات
//!   `{USER_BLOCKING, MayBlock}` و`base::OnceCallback`
//!   (Chromium، ليست في اللقطة): حد [`ThreadPool`] يأخذ
//!   مهمة التقطير وردّها؛ الجدولة على خيط آخر والسمات خلف
//!   الحد، والمترجم هنا منطق المهمة والرد وترتيبهما.
//! - `SCOPED_UMA_HISTOGRAM_TIMER("Brave.Speedreader.Distill")`:
//!   حد [`UmaHistogramTimer`] يُستدعى في الموضع نفسه من
//!   المهمة ويرجع حارسًا يعيش حتى نهايتها في كل مسارات
//!   الرجوع كما الماكرو؛ قياس الزمن وتسجيله خلف الحد
//!   (SR-R3-03).
//! - `std::string` في `DistillPage` وردّها ومخرجات
//!   `Rewriter` بايتات (`Vec<u8>`/`&[u8]`) لا `String`:
//!   جسم الصفحة من الشبكة (`speedreader_body_distiller`)
//!   قد لا يكون UTF-8 (مراجعة 3، SR-R3-02).
//! - ترتيب تقييم وسائط `MakeRewriter(url, GetThemeName(),
//!   GetFontFamilyName(), GetFontSizeName(), GetColumnWidth())`
//!   غير محدد في C++؛ هنا يُقيَّم بترتيب الكتابة نفسه.
//! - بند 19 (قرار عبد الله 20:37 Cairo): `NOTREACHED()`
//!   الختامي في `Transit` يحتفظ بالإيقاف الفوري كما الأصل —
//!   يقابله `unreachable!()` (انهيار في كل البناءات)، بلا
//!   قيمة افتراضية آمنة. سبب استحالة الفرع: تركيبات
//!   (حالة، مرغوبة) الواصلة إليه خارج جدول انتقالات آلة
//!   الحالات نفسه — `DistillReverting` لا يخرج إلا إلى
//!   `ViewOriginal`، و`desired` عند المستدعين في اللقطة
//!   (`browser/ui/speedreader/speedreader_tab_helper.cc`)
//!   حالة ملموسة دائمًا لا `monostate` — فوجودها يعني خلل
//!   برمجيًا في المستدعي أو الآلة لا خطأ تشغيل عاديًا، ولا
//!   توسعة للإيقاف الفوري لغيره: أخطاء `DistillPage`
//!   العادية (غياب rewriter، خطأ كتابة، مخرجات قصيرة) ترجع
//!   `kFail` كما في الأصل. اختبارات `should_panic` أسفل
//!   الملف تؤكد نتيجة الأصل نفسها للتركيبات الثلاث. و
//!   `DCHECK(IsViewOriginal(desired))` يقابله `debug_assert!`
//!   وفي release يكمل الأصل راجعًا `false` بلا تغيير حالة —
//!   كما هنا بالضبط.

use std::sync::Arc;

use crate::url_readable_hints::Gurl;

/// يقابل `enum class DistillationResult : int` بقيمه وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DistillationResult {
    /// `kNone`
    None = 0,
    /// `kSuccess`
    Success = 1,
    /// `kFail`
    Fail = 2,
}

/// يقابل `ViewOriginal::Reason` بقيمه وترتيبه وتعليقاته.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum ViewOriginalReason {
    /// `kNone` — Original page shown because no action was
    /// performed.
    #[default]
    None = 0,
    /// `kError` — Original page shown because distillation was
    /// failed.
    Error = 1,
    /// `kUserAction` — Original page shown because toggle is
    /// clicked.
    UserAction = 2,
    /// `kNotDistillable` — Original page shown because page is
    /// not distillable.
    NotDistillable = 3,
}

/// يقابل `struct ViewOriginal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ViewOriginal {
    /// `reason`، افتراضيته `Reason::kNone`.
    pub reason: ViewOriginalReason,
    /// `was_auto_distilled`، افتراضيته `false`.
    pub was_auto_distilled: bool,
}

impl ViewOriginal {
    /// يقابل `ViewOriginal()` الافتراضي.
    pub fn new() -> Self {
        ViewOriginal::default()
    }

    /// يقابل `ViewOriginal(Reason, bool)`.
    pub fn with_reason(reason: ViewOriginalReason, was_auto_distilled: bool) -> Self {
        ViewOriginal {
            reason,
            was_auto_distilled,
        }
    }

    /// يقابل `explicit ViewOriginal(const DistillReverting&)`.
    pub fn from_distill_reverting(state: &DistillReverting) -> Self {
        ViewOriginal::with_reason(state.reason, state.was_auto_distilled)
    }
}

/// يقابل `Distilling::Reason` بقيمه وترتيبه وتعليقاته.
/// لا `Default` له: الأصل لا منشئ افتراضيًا لـ`Distilling`
/// (مراجعة 3، SR-R3-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DistillingReason {
    /// `kNone`
    None = 0,
    /// `kAutomatic` — Speedreader mode.
    Automatic = 1,
    /// `kManual` — Reader mode toggle is clicked or settings
    /// have been changed.
    Manual = 2,
}

/// يقابل `struct Distilling`. منشئه الوحيد في الأصل
/// `explicit Distilling(Reason)` فلا `Default` هنا
/// (مراجعة 3، SR-R3-01):
///
/// ```compile_fail
/// use onyx_rust_speedreader::speedreader_util::Distilling;
/// let _ = Distilling::default();
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Distilling {
    /// `reason`، افتراضيته `Reason::kNone` في البنية، لكن
    /// المنشئ الوحيد في الأصل صريح الوسيط.
    pub reason: DistillingReason,
}

impl Distilling {
    /// يقابل `explicit Distilling(Reason)`.
    pub fn new(reason: DistillingReason) -> Self {
        Distilling { reason }
    }
}

/// يقابل `struct Distilled : Distilling`؛ حقل `reason` هو
/// الموروث من `Distilling` نفسه (`using Reason =
/// Distilling::Reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Distilled {
    /// `reason` الموروث.
    pub reason: DistillingReason,
    /// `result`، افتراضيته `DistillationResult::kNone` في
    /// البنية، وكل منشئ في الأصل يضبطه.
    pub result: DistillationResult,
}

impl Distilled {
    /// يقابل `explicit Distilled(DistillationResult)`:
    /// السبب `Distilling::Reason::kNone`.
    pub fn from_result(result: DistillationResult) -> Self {
        Distilled {
            reason: DistillingReason::None,
            result,
        }
    }

    /// يقابل `Distilled(Reason, DistillationResult)`.
    pub fn new(reason: DistillingReason, result: DistillationResult) -> Self {
        Distilled { reason, result }
    }

    /// يقابل `Distilled(const Distilling&, DistillationResult)`.
    pub fn from_distilling(state: &Distilling, result: DistillationResult) -> Self {
        Distilled::new(state.reason, result)
    }

    /// الجزء الموروث `Distilling` كما يقطعه الأصل عند
    /// الإسناد إلى `Distilling` (يُسقط `result`).
    pub fn as_distilling(&self) -> Distilling {
        Distilling::new(self.reason)
    }
}

/// يقابل `struct DistillReverting : ViewOriginal`؛ الحقلان
/// موروثان من `ViewOriginal` (`using Reason =
/// ViewOriginal::Reason` و`using ViewOriginal::ViewOriginal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DistillReverting {
    /// `reason` الموروث.
    pub reason: ViewOriginalReason,
    /// `was_auto_distilled` الموروث.
    pub was_auto_distilled: bool,
}

impl DistillReverting {
    /// يقابل المنشئ الموروث `ViewOriginal()`.
    pub fn new() -> Self {
        DistillReverting::default()
    }

    /// يقابل المنشئ الموروث `ViewOriginal(Reason, bool)`.
    pub fn with_reason(reason: ViewOriginalReason, was_auto_distilled: bool) -> Self {
        DistillReverting {
            reason,
            was_auto_distilled,
        }
    }

    /// يقابل `DistillReverting(const Distilling&, Reason)`:
    /// `was_auto_distilled` هي كون سبب التقطير `kAutomatic`.
    pub fn from_distilling(state: &Distilling, reason: ViewOriginalReason) -> Self {
        DistillReverting::with_reason(reason, state.reason == DistillingReason::Automatic)
    }

    /// يقابل `DistillReverting(const Distilled&, Reason)`.
    pub fn from_distilled(state: &Distilled, reason: ViewOriginalReason) -> Self {
        DistillReverting::with_reason(reason, state.reason == DistillingReason::Automatic)
    }
}

/// يقابل `using DistillState = std::variant<std::monostate,
/// ViewOriginal, Distilling, Distilled, DistillReverting>`
/// بترتيب البدائل نفسه.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DistillState {
    /// `std::monostate`
    #[default]
    Monostate,
    /// `ViewOriginal`
    ViewOriginal(ViewOriginal),
    /// `Distilling`
    Distilling(Distilling),
    /// `Distilled`
    Distilled(Distilled),
    /// `DistillReverting`
    DistillReverting(DistillReverting),
}

/// يقابل `IsViewOriginal`.
pub fn is_view_original(state: &DistillState) -> bool {
    matches!(state, DistillState::ViewOriginal(_))
}

/// يقابل `IsDistilling`.
pub fn is_distilling(state: &DistillState) -> bool {
    matches!(state, DistillState::Distilling(_))
}

/// يقابل `IsDistilled`.
pub fn is_distilled(state: &DistillState) -> bool {
    matches!(state, DistillState::Distilled(_))
}

/// يقابل `IsDistillReverting`.
pub fn is_distill_reverting(state: &DistillState) -> bool {
    matches!(state, DistillState::DistillReverting(_))
}

/// يقابل `IsNotDistillable`.
pub fn is_not_distillable(state: &DistillState) -> bool {
    match state {
        DistillState::ViewOriginal(view) => view.reason == ViewOriginalReason::NotDistillable,
        _ => false,
    }
}

/// يقابل `IsDistillable`.
pub fn is_distillable(state: &DistillState) -> bool {
    match state {
        DistillState::ViewOriginal(view) => view.reason != ViewOriginalReason::NotDistillable,
        _ => false,
    }
}

/// يقابل `IsDistilledAutomatically`.
pub fn is_distilled_automatically(state: &DistillState) -> bool {
    if let DistillState::Distilled(distilled) = state {
        return distilled.reason == DistillingReason::Automatic;
    }
    false
}

/// يقابل `Transit`: Performs the transition from `state` to
/// `desired`, returns true if transition requires page reload.
/// الفروع وترتيبها وقيم الرجوع كما في الأصل حرفيًا، بما فيها
/// سقوط `DistillReverting` غير المتوافق إلى `NOTREACHED`.
pub fn transit(state: &mut DistillState, desired: &DistillState) -> bool {
    if matches!(state, DistillState::Monostate) {
        *state = *desired;
        return false;
    }

    if is_view_original(state) {
        if let DistillState::DistillReverting(reverting) = desired {
            *state = DistillState::ViewOriginal(ViewOriginal::from_distill_reverting(reverting));
            return false;
        }
        if is_distilling(desired) {
            *state = *desired;
            return true;
        }
        if let DistillState::Distilled(distilled) = desired {
            *state = DistillState::Distilling(distilled.as_distilling());
            return true;
        }
        debug_assert!(is_view_original(desired));
        // Already view original
        return false;
    }

    if is_distill_reverting(state) && is_view_original(desired) {
        if let DistillState::DistillReverting(reverting) = state {
            *state = DistillState::ViewOriginal(ViewOriginal::from_distill_reverting(reverting));
        }
        return false;
    }

    if is_distilling(state) {
        if let DistillState::Distilled(distilled) = desired {
            if distilled.result == DistillationResult::Fail {
                *state = DistillState::ViewOriginal(ViewOriginal::with_reason(
                    ViewOriginalReason::Error,
                    false,
                ));
                return false;
            }
            if let DistillState::Distilling(distilling) = state {
                *state = DistillState::Distilled(Distilled::from_distilling(
                    distilling,
                    distilled.result,
                ));
            }
            return false;
        }
        if is_distill_reverting(desired) || is_distilling(desired) || is_view_original(desired) {
            *state = *desired;
            return false;
        }
    }

    if is_distilled(state) {
        if is_distill_reverting(desired) {
            *state = *desired;
            return true;
        }
        if let DistillState::ViewOriginal(view) = desired {
            if let DistillState::Distilled(distilled) = state {
                *state = DistillState::DistillReverting(DistillReverting::with_reason(
                    view.reason,
                    distilled.reason == DistillingReason::Automatic,
                ));
            }
            return true;
        }
        if is_distilled(desired) || is_distilling(desired) {
            // Already distilled.
            return false;
        }
    }

    unreachable!("NOTREACHED in speedreader::Transit");
}

/// حد `SpeedreaderService` بقدر ما يستدعيه `DistillPage`:
/// أسماء المظهر والخط وحجمه وعرض العمود.
pub trait SpeedreaderService {
    /// يقابل `GetThemeName()`.
    fn get_theme_name(&self) -> String;
    /// يقابل `GetFontFamilyName()`.
    fn get_font_family_name(&self) -> String;
    /// يقابل `GetFontSizeName()`.
    fn get_font_size_name(&self) -> String;
    /// يقابل `GetColumnWidth()`.
    fn get_column_width(&self) -> String;
}

/// حد `Rewriter` (غلاف FFI حول مكتبة Rust الأصلية) بقدر ما
/// يستدعيه `DistillPage`. قيد `Send` لأن الأصل ينقل
/// `unique_ptr<Rewriter>` إلى مهمة مجمع الخيوط.
pub trait Rewriter: Send {
    /// يقابل `Write(const char* chunk, size_t chunk_len)`؛
    /// صفر نجاح وغيره خطأ كما يفحص الأصل.
    fn write(&mut self, chunk: &[u8]) -> i32;
    /// يقابل `End()`؛ قيمة رجوعه يتجاهلها الأصل.
    fn end(&mut self) -> i32;
    /// يقابل `GetOutput()` الراجع `const std::string&`:
    /// بايتات لا نص UTF-8 مفروض (مراجعة 3، SR-R3-02).
    fn get_output(&self) -> &[u8];
}

/// حد `SpeedreaderRewriterService` بقدر ما يستدعيه
/// `DistillPage`: `MakeRewriter` الذي قد يرجع فارغًا.
pub trait SpeedreaderRewriterService {
    /// يقابل `MakeRewriter(url, theme, font_family, font_size,
    /// column_width)`؛ `None` يقابل `unique_ptr` فارغًا.
    fn make_rewriter(
        &mut self,
        url: &Gurl,
        theme: &str,
        font_family: &str,
        font_size: &str,
        column_width: &str,
    ) -> Option<Box<dyn Rewriter>>;
}

/// حارس `SCOPED_UMA_HISTOGRAM_TIMER`: يعيش حتى نهاية مهمة
/// التقطير في كل مسارات الرجوع، وتسجيل المدة عند إسقاطه
/// خلف الحد (مراجعة 3، SR-R3-03).
pub trait UmaHistogramTimerGuard: Send {}

/// حد `SCOPED_UMA_HISTOGRAM_TIMER`: يُستدعى مرة عند بدء مهمة
/// التقطير باسم الـhistogram نفسه ويرجع حارسًا محدد النطاق؛
/// القياس خلف الحد.
pub trait UmaHistogramTimer {
    /// يقابل `SCOPED_UMA_HISTOGRAM_TIMER(name)` ببدئه ونهايته
    /// عند إسقاط الحارس الراجع.
    fn scoped_uma_histogram_timer(&self, name: &str) -> Box<dyn UmaHistogramTimerGuard>;
}

/// حد `base::ThreadPool::PostTaskAndReplyWithResult` بسمات
/// `{USER_BLOCKING, MayBlock}`: ينفذ المهمة ثم الرد بنتيجتها؛
/// الخيوط والسمات خلف الحد.
pub trait ThreadPool {
    /// يقابل `PostTaskAndReplyWithResult(FROM_HERE, traits,
    /// task, reply)`.
    fn post_task_and_reply_with_result(
        &self,
        task: Box<dyn FnOnce() -> DistillTaskResult + Send>,
        reply: Box<dyn FnOnce(DistillTaskResult) + Send>,
    );
}

/// يقابل `struct Result` المحلي في `DistillPage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistillTaskResult {
    /// `result`
    pub result: DistillationResult,
    /// `body` (`std::string` بايتات، SR-R3-02)
    pub body: Vec<u8>,
    /// `transformed` (`std::string` بايتات، SR-R3-02)
    pub transformed: Vec<u8>,
}

/// يقابل `using DistillationResultCallback =
/// base::OnceCallback<void(DistillationResult, std::string,
/// std::string)>`.
pub type DistillationResultCallback = Box<dyn FnOnce(DistillationResult, Vec<u8>, Vec<u8>) + Send>;

/// اسم histogram مؤقت التقطير كما في الأصل حرفيًا.
pub const DISTILL_HISTOGRAM_NAME: &str = "Brave.Speedreader.Distill";

/// يقابل `DistillPage` بفروعه وترتيبه حرفيًا؛ الخدمتان
/// والمؤقت ومجمع الخيوط حدود trait (انظر أعلى الملف).
pub fn distill_page(
    url: &Gurl,
    body: Vec<u8>,
    speedreader_service: &dyn SpeedreaderService,
    rewriter_service: &mut dyn SpeedreaderRewriterService,
    uma_histogram_timer: Arc<dyn UmaHistogramTimer + Send + Sync>,
    thread_pool: &dyn ThreadPool,
    callback: DistillationResultCallback,
) {
    let url = url.clone();
    let distill = move |url: Gurl,
                        data: Vec<u8>,
                        mut rewriter: Box<dyn Rewriter>,
                        timer: &dyn UmaHistogramTimer|
          -> DistillTaskResult {
        let _ = &url;
        let _timer_guard = timer.scoped_uma_histogram_timer(DISTILL_HISTOGRAM_NAME);
        let written = rewriter.write(&data);
        // Error occurred
        if written != 0 {
            return DistillTaskResult {
                result: DistillationResult::Fail,
                body: data,
                transformed: Vec::new(),
            };
        }

        rewriter.end();
        let transformed = rewriter.get_output();

        // If the distillation failed, the rewriter returns an empty string.
        // Also, if the output is too small, we assume that the content of
        // the distilled page does not contain enough text to read.
        if transformed.len() < 1024 {
            return DistillTaskResult {
                result: DistillationResult::Fail,
                body: data,
                transformed: Vec::new(),
            };
        }
        DistillTaskResult {
            result: DistillationResult::Success,
            body: data,
            transformed: transformed.to_vec(),
        }
    };

    let return_result = move |callback: DistillationResultCallback, r: DistillTaskResult| {
        callback(r.result, r.body, r.transformed);
    };

    let rewriter = rewriter_service.make_rewriter(
        &url,
        &speedreader_service.get_theme_name(),
        &speedreader_service.get_font_family_name(),
        &speedreader_service.get_font_size_name(),
        &speedreader_service.get_column_width(),
    );
    let Some(rewriter) = rewriter else {
        callback(DistillationResult::Fail, body, Vec::new());
        return;
    };

    // المؤقت في الأصل ماكرو محلي داخل المهمة؛ هنا حد
    // بمشاركة Arc حتى تحمله المهمة إلى خيط آخر بلا unsafe.
    thread_pool.post_task_and_reply_with_result(
        Box::new(move || distill(url, body, rewriter, &*uma_histogram_timer)),
        Box::new(move |r| return_result(callback, r)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    fn view(reason: ViewOriginalReason, was: bool) -> DistillState {
        DistillState::ViewOriginal(ViewOriginal::with_reason(reason, was))
    }
    fn distilling(reason: DistillingReason) -> DistillState {
        DistillState::Distilling(Distilling::new(reason))
    }
    fn distilled(reason: DistillingReason, result: DistillationResult) -> DistillState {
        DistillState::Distilled(Distilled::new(reason, result))
    }
    fn reverting(reason: ViewOriginalReason, was: bool) -> DistillState {
        DistillState::DistillReverting(DistillReverting::with_reason(reason, was))
    }

    /// لا اختبار أصلي؛ اختباراتنا على المنشئات والقيم.
    #[test]
    fn constructors_and_enum_values() {
        assert_eq!(DistillationResult::None as i32, 0);
        assert_eq!(DistillationResult::Success as i32, 1);
        assert_eq!(DistillationResult::Fail as i32, 2);
        assert_eq!(ViewOriginal::new().reason, ViewOriginalReason::None);
        assert!(!ViewOriginal::new().was_auto_distilled);
        let from_reverting = ViewOriginal::from_distill_reverting(&DistillReverting::with_reason(
            ViewOriginalReason::UserAction,
            true,
        ));
        assert_eq!(from_reverting.reason, ViewOriginalReason::UserAction);
        assert!(from_reverting.was_auto_distilled);
        assert_eq!(
            Distilled::from_result(DistillationResult::Success).reason,
            DistillingReason::None
        );
        assert!(
            DistillReverting::from_distilling(
                &Distilling::new(DistillingReason::Automatic),
                ViewOriginalReason::UserAction
            )
            .was_auto_distilled
        );
        assert!(
            !DistillReverting::from_distilled(
                &Distilled::new(DistillingReason::Manual, DistillationResult::Success),
                ViewOriginalReason::UserAction
            )
            .was_auto_distilled
        );
    }

    #[test]
    fn state_predicates() {
        assert!(is_view_original(&view(ViewOriginalReason::None, false)));
        assert!(is_distilling(&distilling(DistillingReason::Manual)));
        assert!(is_distilled(&distilled(
            DistillingReason::Manual,
            DistillationResult::Success
        )));
        assert!(is_distill_reverting(&reverting(
            ViewOriginalReason::None,
            false
        )));
        assert!(is_not_distillable(&view(
            ViewOriginalReason::NotDistillable,
            false
        )));
        assert!(!is_distillable(&view(
            ViewOriginalReason::NotDistillable,
            false
        )));
        assert!(is_distillable(&view(ViewOriginalReason::Error, false)));
        assert!(!is_distillable(&DistillState::Monostate));
        assert!(is_distilled_automatically(&distilled(
            DistillingReason::Automatic,
            DistillationResult::Success
        )));
        assert!(!is_distilled_automatically(&distilling(
            DistillingReason::Automatic
        )));
    }

    #[test]
    fn transit_from_monostate_takes_desired_without_reload() {
        for desired in [
            DistillState::Monostate,
            view(ViewOriginalReason::None, false),
            distilling(DistillingReason::Automatic),
            distilled(DistillingReason::Manual, DistillationResult::Success),
            reverting(ViewOriginalReason::UserAction, true),
        ] {
            let mut state = DistillState::Monostate;
            assert!(!transit(&mut state, &desired));
            assert_eq!(state, desired);
        }
    }

    #[test]
    fn transit_from_view_original() {
        // إلى DistillReverting: يصبح ViewOriginal بحقولها، بلا reload.
        let mut state = view(ViewOriginalReason::None, false);
        assert!(!transit(
            &mut state,
            &reverting(ViewOriginalReason::UserAction, true)
        ));
        assert_eq!(state, view(ViewOriginalReason::UserAction, true));

        // إلى Distilling: reload.
        let mut state = view(ViewOriginalReason::None, false);
        assert!(transit(
            &mut state,
            &distilling(DistillingReason::Automatic)
        ));
        assert_eq!(state, distilling(DistillingReason::Automatic));

        // إلى Distilled: يصبح Distilling بسببها فقط (النتيجة
        // تُسقط كما في قطع الوراثة في الأصل)، مع reload.
        let mut state = view(ViewOriginalReason::None, false);
        assert!(transit(
            &mut state,
            &distilled(DistillingReason::Manual, DistillationResult::Success)
        ));
        assert_eq!(state, distilling(DistillingReason::Manual));

        // إلى ViewOriginal: بلا reload وبلا تغيير حتى لو اختلف
        // السبب المرغوب (كما في الأصل).
        let mut state = view(ViewOriginalReason::Error, true);
        assert!(!transit(
            &mut state,
            &view(ViewOriginalReason::UserAction, false)
        ));
        assert_eq!(state, view(ViewOriginalReason::Error, true));
    }

    /// desired فارغ من ViewOriginal: DCHECK في debug، وفي
    /// release رجوع false بلا تغيير.
    #[test]
    #[cfg(not(debug_assertions))]
    fn transit_view_original_to_monostate_release() {
        let mut state = view(ViewOriginalReason::None, false);
        assert!(!transit(&mut state, &DistillState::Monostate));
        assert_eq!(state, view(ViewOriginalReason::None, false));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn transit_view_original_to_monostate_debug_dcheck() {
        let mut state = view(ViewOriginalReason::None, false);
        transit(&mut state, &DistillState::Monostate);
    }

    #[test]
    fn transit_from_distill_reverting_to_view_original_ignores_desired_fields() {
        let mut state = reverting(ViewOriginalReason::UserAction, true);
        assert!(!transit(&mut state, &view(ViewOriginalReason::None, false)));
        // الحقول من الحالة الحالية لا من المرغوبة.
        assert_eq!(state, view(ViewOriginalReason::UserAction, true));
    }

    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn transit_from_distill_reverting_elsewhere_is_notreached() {
        let mut state = reverting(ViewOriginalReason::UserAction, true);
        transit(&mut state, &distilling(DistillingReason::Manual));
    }

    /// بقية تركيبات `NOTREACHED` من `DistillReverting`
    /// (مراجعة 3، SR-R3-04): لا يخرج إلا إلى `ViewOriginal`.
    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn transit_from_distill_reverting_to_monostate_is_notreached() {
        let mut state = reverting(ViewOriginalReason::UserAction, true);
        transit(&mut state, &DistillState::Monostate);
    }

    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn transit_from_distill_reverting_to_distilled_is_notreached() {
        let mut state = reverting(ViewOriginalReason::UserAction, true);
        transit(
            &mut state,
            &distilled(DistillingReason::Manual, DistillationResult::Success),
        );
    }

    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn transit_from_distill_reverting_to_reverting_is_notreached() {
        let mut state = reverting(ViewOriginalReason::UserAction, true);
        transit(&mut state, &reverting(ViewOriginalReason::None, false));
    }

    #[test]
    fn transit_from_distilling() {
        // نجاح: Distilled بسبب الحالة الحالية ونتيجة المرغوبة.
        let mut state = distilling(DistillingReason::Automatic);
        assert!(!transit(
            &mut state,
            &distilled(DistillingReason::Manual, DistillationResult::Success)
        ));
        assert_eq!(
            state,
            distilled(DistillingReason::Automatic, DistillationResult::Success)
        );

        // نتيجة kNone ليست فشلًا: تمر كما في الأصل.
        let mut state = distilling(DistillingReason::Manual);
        assert!(!transit(
            &mut state,
            &distilled(DistillingReason::None, DistillationResult::None)
        ));
        assert_eq!(
            state,
            distilled(DistillingReason::Manual, DistillationResult::None)
        );

        // فشل: ViewOriginal(kError, false) حتى لو كان تلقائيًا.
        let mut state = distilling(DistillingReason::Automatic);
        assert!(!transit(
            &mut state,
            &distilled(DistillingReason::Automatic, DistillationResult::Fail)
        ));
        assert_eq!(state, view(ViewOriginalReason::Error, false));

        // إلى Reverting/Distilling/ViewOriginal: المرغوبة كما
        // هي بلا reload.
        for desired in [
            reverting(ViewOriginalReason::UserAction, true),
            distilling(DistillingReason::Manual),
            view(ViewOriginalReason::UserAction, false),
        ] {
            let mut state = distilling(DistillingReason::Automatic);
            assert!(!transit(&mut state, &desired));
            assert_eq!(state, desired);
        }
    }

    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn transit_from_distilling_to_monostate_is_notreached() {
        let mut state = distilling(DistillingReason::Manual);
        transit(&mut state, &DistillState::Monostate);
    }

    #[test]
    fn transit_from_distilled() {
        // إلى DistillReverting: المرغوبة كما هي مع reload.
        let mut state = distilled(DistillingReason::Automatic, DistillationResult::Success);
        assert!(transit(
            &mut state,
            &reverting(ViewOriginalReason::UserAction, false)
        ));
        assert_eq!(state, reverting(ViewOriginalReason::UserAction, false));

        // إلى ViewOriginal: DistillReverting بسبب المرغوبة
        // وwas_auto من سبب الحالة، مع reload.
        let mut state = distilled(DistillingReason::Automatic, DistillationResult::Success);
        assert!(transit(
            &mut state,
            &view(ViewOriginalReason::UserAction, false)
        ));
        assert_eq!(state, reverting(ViewOriginalReason::UserAction, true));

        let mut state = distilled(DistillingReason::Manual, DistillationResult::Success);
        assert!(transit(
            &mut state,
            &view(ViewOriginalReason::UserAction, true)
        ));
        assert_eq!(state, reverting(ViewOriginalReason::UserAction, false));

        // إلى Distilled/Distilling: بلا reload وبلا تغيير.
        for desired in [
            distilled(DistillingReason::Manual, DistillationResult::Fail),
            distilling(DistillingReason::Manual),
        ] {
            let mut state = distilled(DistillingReason::Automatic, DistillationResult::Success);
            assert!(!transit(&mut state, &desired));
            assert_eq!(
                state,
                distilled(DistillingReason::Automatic, DistillationResult::Success)
            );
        }
    }

    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn transit_from_distilled_to_monostate_is_notreached() {
        let mut state = distilled(DistillingReason::Manual, DistillationResult::Success);
        transit(&mut state, &DistillState::Monostate);
    }

    // ---- DistillPage بحدود وهمية اختبارية فقط ----

    struct FakeService {
        log: Rc<RefCell<Vec<&'static str>>>,
    }

    impl SpeedreaderService for FakeService {
        fn get_theme_name(&self) -> String {
            self.log.borrow_mut().push("theme");
            "theme-name".to_string()
        }
        fn get_font_family_name(&self) -> String {
            self.log.borrow_mut().push("font_family");
            "font-family-name".to_string()
        }
        fn get_font_size_name(&self) -> String {
            self.log.borrow_mut().push("font_size");
            "font-size-name".to_string()
        }
        fn get_column_width(&self) -> String {
            self.log.borrow_mut().push("column_width");
            "column-width-name".to_string()
        }
    }

    struct FakeRewriter {
        write_result: i32,
        end_result: i32,
        output: Vec<u8>,
        written: Arc<Mutex<Vec<u8>>>,
    }

    impl Rewriter for FakeRewriter {
        fn write(&mut self, chunk: &[u8]) -> i32 {
            *self.written.lock().expect("lock") = chunk.to_vec();
            self.write_result
        }
        fn end(&mut self) -> i32 {
            self.end_result
        }
        fn get_output(&self) -> &[u8] {
            &self.output
        }
    }

    struct FakeRewriterService {
        rewriter: Option<Box<dyn Rewriter>>,
        make_args: Rc<RefCell<Vec<String>>>,
    }

    impl SpeedreaderRewriterService for FakeRewriterService {
        fn make_rewriter(
            &mut self,
            _url: &Gurl,
            theme: &str,
            font_family: &str,
            font_size: &str,
            column_width: &str,
        ) -> Option<Box<dyn Rewriter>> {
            *self.make_args.borrow_mut() = vec![
                theme.to_string(),
                font_family.to_string(),
                font_size.to_string(),
                column_width.to_string(),
            ];
            self.rewriter.take()
        }
    }

    struct FakeTimer {
        names: Arc<Mutex<Vec<String>>>,
    }

    struct FakeTimerGuard {
        names: Arc<Mutex<Vec<String>>>,
        name: String,
    }

    impl UmaHistogramTimerGuard for FakeTimerGuard {}

    impl Drop for FakeTimerGuard {
        fn drop(&mut self) {
            self.names
                .lock()
                .expect("lock")
                .push(format!("drop:{}", self.name));
        }
    }

    impl UmaHistogramTimer for FakeTimer {
        fn scoped_uma_histogram_timer(&self, name: &str) -> Box<dyn UmaHistogramTimerGuard> {
            self.names
                .lock()
                .expect("lock")
                .push(format!("start:{name}"));
            Box::new(FakeTimerGuard {
                names: self.names.clone(),
                name: name.to_string(),
            })
        }
    }

    /// حد اختباري ينفذ فورًا؛ الجدولة الحقيقية خلف الحد.
    struct ImmediateThreadPool;

    impl ThreadPool for ImmediateThreadPool {
        fn post_task_and_reply_with_result(
            &self,
            task: Box<dyn FnOnce() -> DistillTaskResult + Send>,
            reply: Box<dyn FnOnce(DistillTaskResult) + Send>,
        ) {
            reply(task());
        }
    }

    type DistillRun = (
        (DistillationResult, Vec<u8>, Vec<u8>),
        Vec<&'static str>,
        Vec<String>,
        Arc<Mutex<Vec<String>>>,
    );

    fn run_distill(rewriter: Option<Box<dyn Rewriter>>) -> DistillRun {
        run_distill_with_body(rewriter, b"original-body".to_vec())
    }

    fn run_distill_with_body(rewriter: Option<Box<dyn Rewriter>>, body: Vec<u8>) -> DistillRun {
        let log = Rc::new(RefCell::new(Vec::new()));
        let service = FakeService { log: log.clone() };
        let make_args = Rc::new(RefCell::new(Vec::new()));
        let mut rewriter_service = FakeRewriterService {
            rewriter,
            make_args: make_args.clone(),
        };
        let timer_names = Arc::new(Mutex::new(Vec::new()));
        let timer: Arc<dyn UmaHistogramTimer + Send + Sync> = Arc::new(FakeTimer {
            names: timer_names.clone(),
        });
        type Outcome = Option<(DistillationResult, Vec<u8>, Vec<u8>)>;
        let outcome: Arc<Mutex<Outcome>> = Arc::new(Mutex::new(None));
        let outcome_clone = outcome.clone();
        distill_page(
            &Gurl::from_boundary_parts(true, true, "/blog/x", "example.com"),
            body,
            &service,
            &mut rewriter_service,
            timer,
            &ImmediateThreadPool,
            Box::new(move |result, body, transformed| {
                *outcome_clone.lock().expect("lock") = Some((result, body, transformed));
            }),
        );
        let outcome = outcome
            .lock()
            .expect("lock")
            .take()
            .expect("callback ran once");
        let log = log.borrow().clone();
        let make_args = make_args.borrow().clone();
        (outcome, log, make_args, timer_names)
    }

    #[test]
    fn distill_page_no_rewriter_fails_immediately() {
        let (outcome, log, make_args, timer_names) = run_distill(None);
        assert_eq!(
            outcome,
            (
                DistillationResult::Fail,
                b"original-body".to_vec(),
                Vec::new()
            )
        );
        assert_eq!(
            log,
            vec!["theme", "font_family", "font_size", "column_width"]
        );
        assert_eq!(
            make_args,
            vec![
                "theme-name",
                "font-family-name",
                "font-size-name",
                "column-width-name"
            ]
        );
        // المؤقت داخل المهمة فقط، فلا يُستدعى بلا rewriter.
        assert!(timer_names.lock().expect("lock").is_empty());
    }

    #[test]
    fn distill_page_write_error_fails() {
        let written = Arc::new(Mutex::new(Vec::new()));
        let (outcome, _, _, timer_names) = run_distill(Some(Box::new(FakeRewriter {
            write_result: 1,
            end_result: 0,
            output: "x".repeat(2048).into_bytes(),
            written: written.clone(),
        })));
        assert_eq!(outcome.0, DistillationResult::Fail);
        assert_eq!(outcome.1, b"original-body".to_vec());
        assert_eq!(outcome.2, Vec::<u8>::new());
        assert_eq!(*written.lock().expect("lock"), b"original-body".to_vec());
        // الحارس بدأ قبل الكتابة وسقط عند رجوع المهمة المبكر
        // بخطأ الكتابة، كما نطاق الماكرو في الأصل (SR-R3-03).
        assert_eq!(
            *timer_names.lock().expect("lock"),
            vec![
                "start:Brave.Speedreader.Distill".to_string(),
                "drop:Brave.Speedreader.Distill".to_string()
            ]
        );
    }

    #[test]
    fn distill_page_short_output_fails_at_1023() {
        let (outcome, _, _, _) = run_distill(Some(Box::new(FakeRewriter {
            write_result: 0,
            end_result: 0,
            output: "x".repeat(1023).into_bytes(),
            written: Arc::new(Mutex::new(Vec::new())),
        })));
        assert_eq!(outcome.0, DistillationResult::Fail);
        assert_eq!(outcome.2, Vec::<u8>::new());
    }

    #[test]
    fn distill_page_success_at_1024_and_end_result_ignored() {
        let output = "x".repeat(1024).into_bytes();
        let (outcome, _, _, _) = run_distill(Some(Box::new(FakeRewriter {
            write_result: 0,
            // قيمة End يتجاهلها الأصل.
            end_result: 7,
            output: output.clone(),
            written: Arc::new(Mutex::new(Vec::new())),
        })));
        assert_eq!(outcome.0, DistillationResult::Success);
        assert_eq!(outcome.1, b"original-body".to_vec());
        assert_eq!(outcome.2, output);
    }

    /// مراجعة 3، SR-R3-02: جسم ومخرجات غير UTF-8 تمر كما
    /// `std::string` في الأصل بلا رفض ولا تحويل.
    #[test]
    fn distill_page_non_utf8_body_and_output_round_trip() {
        let body = vec![0xff, 0xfe, b'<', 0x80, 0x00];
        let output = vec![0xff; 1024];
        let written = Arc::new(Mutex::new(Vec::new()));
        let (outcome, _, _, _) = run_distill_with_body(
            Some(Box::new(FakeRewriter {
                write_result: 0,
                end_result: 0,
                output: output.clone(),
                written: written.clone(),
            })),
            body.clone(),
        );
        assert_eq!(outcome.0, DistillationResult::Success);
        assert_eq!(outcome.1, body);
        assert_eq!(outcome.2, output);
        assert_eq!(*written.lock().expect("lock"), body);
    }
}
