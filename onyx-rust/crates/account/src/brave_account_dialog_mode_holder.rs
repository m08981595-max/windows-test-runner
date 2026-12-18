/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! حامل وضع حوار Brave Account — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/brave_account/brave_account_dialog_mode_holder.h`
//! - `browser/brave_account/brave_account_dialog_mode_holder.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على سلوك الأصل: الافتراضي `kDefault`
//! عند الغياب، والضبط يستبدل أي وضع سابق.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `content::WebContentsUserData<BraveAccountDialogModeHolder>`
//!   و`content::WebContents` و`UserDataKey()` و
//!   `WEB_CONTENTS_USER_DATA_KEY_DECL/IMPL` (Chromium،
//!   ليست في اللقطة): خانة الحامل على `WebContents`
//!   ممثلة هنا بـ`Option<BraveAccountDialogModeHolder>`
//!   يمررها حد الربط، ولا تنفيذ مخترع لملكية
//!   `WebContents` أو دورة حياته. منع النسخ/الإسناد في
//!   الأصل (`= delete`) يقابله غياب `Clone`/`Copy` هنا،
//!   و`dialog_mode_` الثابت يقابله حقل بلا تعديل بعد
//!   الإنشاء.

use crate::brave_account_mojom::DialogMode;

// WebContentsUserData that holds onto the dialog mode the brave://account WebUI
// page was opened in. Set by the host surface that opens the page, before the
// page is loaded; read back when the page asks via
// `mojom::DialogController::GetDialogMode()`.
/// يقابل `BraveAccountDialogModeHolder`. الإنشاء خاص في
/// الأصل (لا ينشئه إلا `SetDialogMode`) وهو كذلك هنا.
pub struct BraveAccountDialogModeHolder {
    dialog_mode: DialogMode,
}

impl BraveAccountDialogModeHolder {
    fn new(dialog_mode: DialogMode) -> Self {
        BraveAccountDialogModeHolder { dialog_mode }
    }
}

/// Replaces any dialog mode already set on `web_contents`.
///
/// يقابل `BraveAccountDialogModeHolder::SetDialogMode(
/// content::WebContents& web_contents,
/// mojom::DialogMode dialog_mode)`؛ خانة `web_contents`
/// هي `slot` عند حد الربط (انظر رأس الملف)، والاستبدال
/// الكامل لأي حامل سابق كما في الأصل
/// (`SetUserData` بحامل جديد).
pub fn set_dialog_mode(slot: &mut Option<BraveAccountDialogModeHolder>, dialog_mode: DialogMode) {
    *slot = Some(BraveAccountDialogModeHolder::new(dialog_mode));
}

/// Returns `kDefault` if no dialog mode was set.
///
/// يقابل `BraveAccountDialogModeHolder::GetDialogMode(
/// content::WebContents& web_contents)` بفرعيه كما في
/// الأصل: الحامل إن وجد، وإلا `kDefault`.
pub fn get_dialog_mode(slot: &Option<BraveAccountDialogModeHolder>) -> DialogMode {
    match slot {
        Some(holder) => holder.dialog_mode,
        None => DialogMode::KDefault,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على فرعي الأصل والاستبدال.
    #[test]
    fn default_then_set_then_replace() {
        let mut slot: Option<BraveAccountDialogModeHolder> = None;
        // Returns `kDefault` if no dialog mode was set.
        assert_eq!(get_dialog_mode(&slot), DialogMode::KDefault);

        set_dialog_mode(&mut slot, DialogMode::KAccountDeletion);
        assert_eq!(get_dialog_mode(&slot), DialogMode::KAccountDeletion);

        // Replaces any dialog mode already set.
        set_dialog_mode(&mut slot, DialogMode::KDefault);
        assert_eq!(get_dialog_mode(&slot), DialogMode::KDefault);
    }
}
