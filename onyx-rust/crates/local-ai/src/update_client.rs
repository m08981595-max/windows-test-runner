// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود `update_client` — لا ملف مقابل في
//! `components/local_ai`؛ هذا الملف أنواع حد ربط Chromium بأسماء
//! الأصل فقط، بقدر ما يستعمله المكوّن في
//! `core/local_models_updater.{h,cc}` و
//! `core/on_device_speech_models_component_installer.{h,cc}`
//! واختباراهما، من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! التعريفات الكاملة في `components/update_client/` (Chromium،
//! ليست في اللقطة)؛ قيم/حقول أخرى غير المستعملة هنا غير مدّعاة
//! (عيب LOCALAI-10)، ولا تنفيذ مخترع لأي منها.

/// `update_client::Error` (`components/update_client/
/// update_client_errors.h`) بالقيم التي يقرأها/يرجعها هذا
/// المكوّن واختباراه فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// `Error::NONE`: لا خطأ؛ ومنه تحديث لم يبدأ لأن نسخة كانت
    /// مثبّتة أصلًا.
    None,
    /// `Error::UPDATE_IN_PROGRESS`: طلب أثناء تحديث جارٍ؛ يبقى
    /// الطلب منتظرًا `ServiceObserver::OnEvent`.
    UpdateInProgress,
    /// `Error::UPDATE_CHECK_ERROR`: يظهر في اختبار الأصل جوابًا
    /// من `EnsureInstalled` ينهي الطلب.
    UpdateCheckError,
}

/// `update_client::ComponentState` (`components/update_client/
/// crx_update_item.h`) بالحالات التي يقرأها هذا المكوّن واختباره
/// فقط. الحالات الطرفية التي لا تخرج منها عملية تحديث عند هذا
/// المكوّن: `kUpdated` و`kUpToDate` و`kUpdateError`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentState {
    /// `kDownloading`: ما زال في الطريق (اختبار الأصل).
    KDownloading,
    /// `kUpdated`.
    KUpdated,
    /// `kUpToDate`.
    KUpToDate,
    /// `kUpdateError`.
    KUpdateError,
}

/// `update_client::CancelMode` (`components/update_client/
/// cancellation.h`) بالقيمة التي يستعملها هذا المكوّن فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelMode {
    /// `kDeletePartialDownload`: إلغاء التحديث وحذف التنزيل
    /// الجزئي حتى لا تهبط الملفات لتُزال.
    KDeletePartialDownload,
}

/// `update_client::InstallError` بالقيمة التي ترجعها سياستا هذا
/// المكوّن فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallError {
    /// `InstallError::NONE`.
    None,
}

/// `update_client::CrxInstaller::Result` بقدر ما تبنيه سياستا هذا
/// المكوّن: من `InstallError` وحده.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrxInstallerResult {
    /// خطأ التثبيت الذي بُنيت منه النتيجة.
    pub error: InstallError,
}

impl CrxInstallerResult {
    /// `CrxInstaller::Result(InstallError::NONE)` كما في
    /// `OnCustomInstall` في السياستين.
    pub const fn none() -> Self {
        Self {
            error: InstallError::None,
        }
    }
}

/// `update_client::InstallerAttributes`: خريطة سمات المثبّت؛
/// سياستا هذا المكوّن ترجعانها فارغة (`InstallerAttributes()`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstallerAttributes {
    /// أزواج السمات؛ فارغة في هذا المكوّن دائمًا.
    pub attributes: Vec<(String, String)>,
}
