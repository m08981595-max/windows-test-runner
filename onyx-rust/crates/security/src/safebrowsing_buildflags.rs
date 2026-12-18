// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من `components/safebrowsing/BUILD.gn`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! الملف كله إعلان وسيط بناء واحد وتوليد ترويسة
//! buildflags منه وهدف `source_set` يعيد تصديرها.
//!
//! خدمة نقطة النهاية نفسها ليست في السورس وتحتاج مقابلًا
//! عندنا؛ الثابت باقٍ حرفيًا كما الأصل حتى يقوم المقابل،
//! ولا طلب شبكة يخرج من هذه الحزمة. مستهلكو الثابت خارج
//! مواضع هذا المسار (عيب صريح في وثيقة الموجة).

/// `import(...)` في أول الملف بترتيبها.
pub const BUILD_GN_IMPORTS: [&str; 2] = [
    "//build/buildflag_header.gni",
    "//build/config/features.gni",
];

/// يقابل وسيط البناء `safebrowsing_api_endpoint` في
/// `declare_args()` بقيمته الافتراضية كما الأصل.
pub const SAFEBROWSING_API_ENDPOINT_ARG: &str = "safebrowsing_api_endpoint";

/// القيمة الافتراضية لوسيط البناء كما الأصل:
/// `safebrowsing_api_endpoint = "safebrowsing.brave.com"`.
pub const SAFEBROWSING_API_ENDPOINT_DEFAULT: &str = "safebrowsing.brave.com";

/// يقابل علم الترويسة المولدة
/// `SAFEBROWSING_ENDPOINT="$safebrowsing_api_endpoint"`
/// في هدف `buildflag_header("buildflags")`؛ التجاوز
/// بوسيط البناء عند الربط، والافتراضي هنا حرفي.
pub const SAFEBROWSING_ENDPOINT: &str = SAFEBROWSING_API_ENDPOINT_DEFAULT;

/// يقابل اسم الترويسة المولدة `buildflags.h` وهدفها
/// `buildflags` وهدف `source_set("safebrowsing")` الذي
/// يعيد تصديرها بـ`public_deps = [ ":buildflags" ]`.
pub const BUILD_FLAGS_HEADER: &str = "buildflags.h";
/// هدف توليد الترويسة في الأصل.
pub const BUILD_FLAGS_TARGET: &str = "buildflags";
/// هدف `source_set` في الأصل.
pub const SAFEBROWSING_TARGET: &str = "safebrowsing";

/// قرار قيمة نقطة النهاية: تجاوز وسيط البناء إن وُجد،
/// وإلا الافتراضي، كما دلالة `declare_args()` في الأصل.
pub fn safebrowsing_endpoint(arg_override: Option<&str>) -> &str {
    arg_override.unwrap_or(SAFEBROWSING_API_ENDPOINT_DEFAULT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_default_and_override() {
        assert_eq!(SAFEBROWSING_API_ENDPOINT_ARG, "safebrowsing_api_endpoint");
        assert_eq!(SAFEBROWSING_ENDPOINT, "safebrowsing.brave.com");
        assert_eq!(safebrowsing_endpoint(None), "safebrowsing.brave.com");
        assert_eq!(
            safebrowsing_endpoint(Some("example.invalid")),
            "example.invalid"
        );
        assert_eq!(BUILD_FLAGS_HEADER, "buildflags.h");
        assert_eq!(BUILD_FLAGS_TARGET, "buildflags");
        assert_eq!(SAFEBROWSING_TARGET, "safebrowsing");
        assert_eq!(
            BUILD_GN_IMPORTS,
            [
                "//build/buildflag_header.gni",
                "//build/config/features.gni"
            ]
        );
    }
}
