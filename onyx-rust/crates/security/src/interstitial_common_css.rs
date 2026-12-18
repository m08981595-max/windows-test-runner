// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/security_interstitials/core/common/resources/interstitial_common.css`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! الملف كله ورقة أنماط واحدة فوق أنماط Chromium
//! للصفحات البينية الأمنية، وهو الملف الوحيد في
//! `components/security_interstitials` باللقطة.
//!
//! النص أدناه حرفي بايتًا ببايت شاملًا ترويسة الحقوق،
//! مولّدًا آليًا من ملف الأصل ومتحققًا منه في الاختبار
//! بقيمه المميزة. بقية الصفحات البينية (HTML وJS
//! ومنطق الحجب) في Chromium و`chromium_src/` وpatches
//! خارج مواضع هذا المسار (عيوب صريحة في وثيقة الموجة).
//! ألوان الأصل باقية حرفيًا حتى دور الهوية البصرية.

/// نص `interstitial_common.css` كاملًا حرفيًا.
pub const INTERSTITIAL_COMMON_CSS: &str = r#"/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

body {
  --primary-color: #4a46e0;
  --primary-color-hover: #251491;

  --primary-button-fill-color: var(--primary-color);
  --primary-button-fill-color-active: var(--primary-color-hover);

  --secondary-button-text-color: var(--primary-color);
  --secondary-button-border-color: var(--primary-color);
  --secondary-button-hover-border-color: var(--primary-color-hover);

  --secondary-button-hover-fill-color: transparent;
}

button {
  padding: 9px;
}

button:hover {
  background: var(--primary-button-fill-color-active);
}

button:active {
  opacity: 0.8;
}

.nav-wrapper .secondary-button {
  padding: 8px;
}

.secondary-button:hover {
  box-shadow: 0px 1px 0px 0px rgba(0, 0, 0, 0.05), 0px 1px 4px 0px rgba(0, 0, 0, 0.1);
}

@media (prefers-color-scheme: dark) {
  body {
    --primary-color: #c1c4ff;
    --primary-color-hover: #dfe1ff;

    --link-color: var(--primary-color);
    --small-link-color: var(--link-color);
  }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_values_match_original() {
        for expected in [
            "--primary-color: #4a46e0;",
            "--primary-color-hover: #251491;",
            "--primary-button-fill-color: var(--primary-color);",
            "--primary-button-fill-color-active: var(--primary-color-hover);",
            "--secondary-button-text-color: var(--primary-color);",
            "--secondary-button-border-color: var(--primary-color);",
            "--secondary-button-hover-border-color: var(--primary-color-hover);",
            "--secondary-button-hover-fill-color: transparent;",
            "button {\n  padding: 9px;\n}",
            "button:hover {\n  background: var(--primary-button-fill-color-active);\n}",
            "button:active {\n  opacity: 0.8;\n}",
            ".nav-wrapper .secondary-button {\n  padding: 8px;\n}",
            "box-shadow: 0px 1px 0px 0px rgba(0, 0, 0, 0.05), \
             0px 1px 4px 0px rgba(0, 0, 0, 0.1);",
            "@media (prefers-color-scheme: dark)",
            "--primary-color: #c1c4ff;",
            "--primary-color-hover: #dfe1ff;",
            "--link-color: var(--primary-color);",
            "--small-link-color: var(--link-color);",
        ] {
            assert!(
                INTERSTITIAL_COMMON_CSS.contains(expected),
                "missing: {expected}"
            );
        }
        assert!(INTERSTITIAL_COMMON_CSS.starts_with("/* Copyright (c) 2025"));
        assert!(INTERSTITIAL_COMMON_CSS.ends_with("}\n"));
    }
}
