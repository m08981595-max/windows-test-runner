// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قيم وواجهات mojom المشتركة لواجهة PSST — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! `components/psst/core/common/psst_ui_common.mojom`
//! (`module psst.mojom`) بأنواعه وواجهاته بترتيب الأصل وقيمه
//! العددية حرفيًا.
//!
//! نقل mojo نفسه (bindings وpending_remote/receiver) حد ربط
//! Chromium: الواجهات هنا traits بأسماء الأصل ودوالها بلا تنفيذ
//! مخترع (عيب PSST-09). `mojo_base.mojom.DictionaryValue` يقابله
//! `DictValue` الحدّي. لا إيقاف فوري في هذا الملف.

use crate::bounds::DictValue;

/// `enum PsstStatus` في الـmojom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum PsstStatus {
    #[default]
    KInProgress = 0,
    KCompleted = 1,
    KFailed = 2,
}

/// `enum PsstLogLevel` في الـmojom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum PsstLogLevel {
    // الافتراضية قيمة الصفر كما تهيئة mojom المولّدة، لا kInfo
    // (عيب R9-PSST-02؛ سقوط غير المعروف إلى info في
    // LevelFromString وحده).
    #[default]
    KDebug = 0,
    KInfo = 1,
    KWarn = 2,
    KError = 3,
}

/// `enum PsstLogSource` في الـmojom — تعليق الأصل: من أين جاء
/// إدخال السجل (تدفق C++ في المتصفح، أو أحد السكربتات المحقونة).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum PsstLogSource {
    #[default]
    KNative = 0,
    KScript = 1,
}

impl PsstStatus {
    /// `kMaxValue` المولّد من mojom.
    pub const K_MAX_VALUE: PsstStatus = PsstStatus::KFailed;
}

impl PsstLogLevel {
    /// `kMaxValue` المولّد من mojom.
    pub const K_MAX_VALUE: PsstLogLevel = PsstLogLevel::KError;
}

impl PsstLogSource {
    /// `kMaxValue` المولّد من mojom.
    pub const K_MAX_VALUE: PsstLogSource = PsstLogSource::KScript;
}

/// `struct PsstLogEntry` — تعليق الأصل: إدخال في خط زمن تشخيص
/// PSST يظهر على brave://psst-internals؛ الإدخالات تعيش في
/// الذاكرة فقط ولا تُحفظ أبدًا. الحقول بترتيب الـmojom.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PsstLogEntry {
    /// الطابع الزمني لتوليد الإدخال (`double`).
    pub timestamp_ms: f64,
    /// التبويب الذي ينتمي إليه الإدخال، لتجميع الخط الزمني
    /// (`int32?`).
    pub tab_id: Option<i32>,
    pub level: PsstLogLevel,
    pub source: PsstLogSource,
    /// eTLD+1 الذي يتصل به الإدخال، يشتقه المتصفح.
    pub site: String,
    /// رسالة السجل.
    pub message: String,
    /// حمولة منظمة اختيارية، مسلسلة JSON للعرض (`string?`).
    pub data: Option<String>,
}

impl PsstLogEntry {
    /// `mojom::PsstLogEntry::Clone()` المولّد.
    pub fn clone_entry(&self) -> Self {
        self.clone()
    }
}

/// `interface PsstLogSink` — تعليق الأصل: مصرف من renderer إلى
/// المتصفح لسجلات سكربتَي المستخدم والسياسة المحقونين. حد ربط
/// mojo بلا تنفيذ.
pub trait PsstLogSink {
    /// `Log(PsstLogLevel, string, DictionaryValue?)`.
    fn log(&mut self, level: PsstLogLevel, message: String, data: Option<DictValue>);
}

/// `enum ConsentStatus` في الـmojom — تعليق الأصل: يعكس
/// `psst::ConsentStatus` من `psst_metadata_schema.idl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum ConsentStatus {
    #[default]
    KNone = 0,
    KAsk = 1,
    KAllow = 2,
    KBlock = 3,
}

impl ConsentStatus {
    /// `kMaxValue` المولّد من mojom (يثبته static_assert خارج
    /// المكوّن مساويًا لقيمة IDL).
    pub const K_MAX_VALUE: ConsentStatus = ConsentStatus::KBlock;
}

/// `struct PsstWebsiteSettingsEntry` — تعليق الأصل: لقطة إعدادات
/// PSST لموقع، تظهر على brave://psst-internals. الحقول بترتيب
/// الـmojom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsstWebsiteSettingsEntry {
    pub site: String,
    pub infobar_shown_count: i32,
    pub infobar_decline_count: i32,
    pub infobar_review_sugg_counter: i32,
    pub consent_status: ConsentStatus,
    pub script_version: i32,
    pub user_id: String,
    pub uids_to_perform: Vec<String>,
}

/// `interface PsstInternalsHandler` — تعليق الأصل: واجهة WebUI
/// إلى المتصفح لصفحة brave://psst-internals. حد ربط mojo بلا
/// تنفيذ؛ `BindPage` يعيد الإدخالات المخزنة حاليًا ويشترك
/// الصفحة في الإضافات اللاحقة (الاشتراك نفسه حدّي).
pub trait PsstInternalsHandler {
    /// `BindPage(pending_remote<PsstInternalsPage>) =>
    /// (array<PsstLogEntry>)`.
    fn bind_page(&mut self, page: Box<dyn PsstInternalsPage>) -> Vec<PsstLogEntry>;
    /// `Clear()` — يتخلص من كل الإدخالات المخزنة.
    fn clear(&mut self);
    /// `GetPsstWebsiteSettingsEntries() =>
    /// (array<PsstWebsiteSettingsEntry>)` — عدّادات infobar
    /// وإعدادات PSST لكل موقع؛ تُجلب مرة عند تحميل الصفحة.
    fn get_psst_website_settings_entries(&mut self) -> Vec<PsstWebsiteSettingsEntry>;
}

/// `interface PsstInternalsPage` — تعليق الأصل: واجهة المتصفح
/// إلى WebUI لصفحة brave://psst-internals. حد ربط mojo بلا تنفيذ.
pub trait PsstInternalsPage {
    /// `OnPsstSettingsChanged(array<PsstWebsiteSettingsEntry>)`.
    fn on_psst_settings_changed(&mut self, entries: Vec<PsstWebsiteSettingsEntry>);
    /// `OnEntriesAdded(array<PsstLogEntry>)`.
    fn on_entries_added(&mut self, entries: Vec<PsstLogEntry>);
    /// `OnCleared()`.
    fn on_cleared(&mut self);
}

/// `interface PsstConsentFactory` — تعليق الأصل: تستعمله صفحة
/// WebUI لإقامة الاتصال ثنائي الاتجاه. حد ربط mojo بلا تنفيذ.
pub trait PsstConsentFactory {
    /// `CreatePsstConsentHandler(pending_receiver<
    /// PsstConsentHelper>, pending_remote<PsstConsentDialog>)` —
    /// تناديه WebUI عند تهيئة الصفحة أول مرة.
    fn create_psst_consent_handler(
        &mut self,
        psst_consent_helper: Box<dyn PsstConsentHelper>,
        psst_consent_dialog: Box<dyn PsstConsentDialog>,
    );
}

/// `interface PsstConsentHelper` — تعليق الأصل: معالج نداءات
/// الواجهة إلى الخلفية. حد ربط mojo بلا تنفيذ.
pub trait PsstConsentHelper {
    /// `GetSettingCardData() => (SettingCardData)` — يعيد
    /// الإعدادات التي يعرض الحوار ضبطها للموقع الحالي.
    fn get_setting_card_data(&mut self) -> SettingCardData;
    /// `PerformPrivacyTuning(array<string>)` — ينفذ ضبط
    /// الخصوصية للـUIDs المختارة.
    fn perform_privacy_tuning(&mut self, perform_for_uids: Vec<String>);
    /// `ReportFailedContent()` — يجهز تقريرًا بالإعدادات التي
    /// تعذر ضبطها وسببها.
    fn report_failed_content(&mut self);
    /// `CloseDialog()` — يغلق حوار الموافقة.
    fn close_dialog(&mut self);
}

/// `struct SettingCardDataItem` بحقول الـmojom بترتيبها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingCardDataItem {
    pub description: String,
    pub uid: String,
}

/// `struct SettingCardData` بحقول الـmojom بترتيبها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingCardData {
    pub site_url: String,
    pub site_name: String,
    pub items: Vec<SettingCardDataItem>,
}

/// `interface PsstConsentDialog` — تعليق الأصل: معالج نداءات
/// الخلفية إلى الواجهة. حد ربط mojo بلا تنفيذ.
pub trait PsstConsentDialog {
    /// `OnSetRequestStatus(string uid, string? error)` — يعلم
    /// الحوار بحالة عملية الضبط الحالية لإعداد معين.
    fn on_set_request_status(&mut self, uid: String, error: Option<String>);
    /// `OnPsstErrorsReportSent()` — يعلم أن إرسال تقرير أخطاء
    /// PSST اكتمل.
    fn on_psst_errors_report_sent(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذه الوحدة؛ القيم العددية حرفيًا كما
    /// الـmojom.
    #[test]
    fn mojom_enum_values_match_original() {
        assert_eq!(PsstStatus::KInProgress as i32, 0);
        assert_eq!(PsstStatus::KCompleted as i32, 1);
        assert_eq!(PsstStatus::KFailed as i32, 2);
        assert_eq!(PsstLogLevel::KDebug as i32, 0);
        assert_eq!(PsstLogLevel::KInfo as i32, 1);
        assert_eq!(PsstLogLevel::KWarn as i32, 2);
        assert_eq!(PsstLogLevel::KError as i32, 3);
        assert_eq!(PsstLogSource::KNative as i32, 0);
        assert_eq!(PsstLogSource::KScript as i32, 1);
        assert_eq!(ConsentStatus::KNone as i32, 0);
        assert_eq!(ConsentStatus::KAsk as i32, 1);
        assert_eq!(ConsentStatus::KAllow as i32, 2);
        assert_eq!(ConsentStatus::KBlock as i32, 3);
        assert_eq!(PsstStatus::K_MAX_VALUE, PsstStatus::KFailed);
        assert_eq!(PsstLogLevel::K_MAX_VALUE, PsstLogLevel::KError);
        assert_eq!(PsstLogSource::K_MAX_VALUE, PsstLogSource::KScript);
        assert_eq!(ConsentStatus::K_MAX_VALUE, ConsentStatus::KBlock);
        // افتراضية mojom صفرية القيمة (R9-PSST-02).
        assert_eq!(PsstLogLevel::default(), PsstLogLevel::KDebug);
        assert_eq!(PsstLogEntry::default().level, PsstLogLevel::KDebug);
    }
}
