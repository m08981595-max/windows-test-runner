// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Constants مكوّن psst — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف: `components/psst/core/common/constants.h`
//! بثوابته الستة بترتيب الأصل وقيمها حرفيًا. رابط «اعرف المزيد»
//! يشير إلى دعم Brave؛ استبداله بمقابل عندنا عيب هوية PSST-08
//! في `docs/WAVE12-PSST-AR.md`، فالقيمة هنا كما الأصل موثقة لا
//! صامتة. لا اختبار أصلي لهذه الوحدة.

/// `kBravePsst`
pub const K_BRAVE_PSST: &str = "bravePsst";

/// `kBravePsstHost`
pub const K_BRAVE_PSST_HOST: &str = "psst";
/// `kBraveUIPsstURL`
pub const K_BRAVE_UI_PSST_URL: &str = "chrome://psst/";
/// `kPsstInternalsHost`
pub const K_PSST_INTERNALS_HOST: &str = "psst-internals";

/// `kPsstNativeObjectName` — تعليق الأصل: لا يُوصل إليه إلا من
/// الكائن الأصلي في عالم PSST المعزول، ويُستعمل لجمع سجلات
/// سكربتات PSST.
pub const K_PSST_NATIVE_OBJECT_NAME: &str = "__bravePsstNative";

/// `kPsstReportDialogLearnMoreUrl` (`char16_t` في الأصل).
pub const K_PSST_REPORT_DIALOG_LEARN_MORE_URL: &str =
    "https://support.brave.app/hc/en-us/articles/47405731650957";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ القيم حرفيًا كما في `constants.h`.
    #[test]
    fn constants_match_original() {
        assert_eq!(K_BRAVE_PSST, "bravePsst");
        assert_eq!(K_BRAVE_PSST_HOST, "psst");
        assert_eq!(K_BRAVE_UI_PSST_URL, "chrome://psst/");
        assert_eq!(K_PSST_INTERNALS_HOST, "psst-internals");
        assert_eq!(K_PSST_NATIVE_OBJECT_NAME, "__bravePsstNative");
        assert_eq!(
            K_PSST_REPORT_DIALOG_LEARN_MORE_URL,
            "https://support.brave.app/hc/en-us/articles/47405731650957"
        );
    }
}
