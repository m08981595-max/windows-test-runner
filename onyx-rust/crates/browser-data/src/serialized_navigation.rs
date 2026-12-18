// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تخصيص Brave لتنقّل الجلسة المسلسل — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `components/sessions/content/
//!   content_serialized_navigation_driver.cc` (حقوق
//!   2026): `RestoreBraveSchemeAsChromeScheme` و
//!   `BraveSanitizePageStateForPickle` و
//!   `BraveSanitizeNavigation` بفروع الحاويات.
//! - `components/sessions/content/
//!   content_serialized_navigation_builder.cc` (حقوق
//!   2026): `BraveSerializeNavigationEntry` و
//!   `BraveRestoreNavigationEntry` بفروع الحاويات.
//! - ثابتا المخطط من `chromium_src/content/public/common/
//!   url_constants.h`.
//!
//! قلب الجلسات و`SerializedNavigationEntry` و`PageState`
//! عند Chromium كما هو؛ هنا تخصيص Brave فقط. شرط
//! `BUILDFLAG(ENABLE_CONTAINERS)` وfeature الحاويات
//! مدخلا حد ربط، وتحويلات PageState و`containers::`
//! أفعال ربط تعلنها القرارات ولا تُخترع. اختبار الأصل
//! `SanitizeConvertsBraveVirtualUrlToChrome` منعكس؛
//! اختبارا تنقية PageState على سائق Chromium الأعلى
//! فلا ينعكسان هنا (عيب في الوثيقة).

/// يقابل `content::kChromeUIScheme`.
pub const K_CHROME_UI_SCHEME: &str = "chrome";

/// يقابل `content::kBraveUIScheme`.
pub const K_BRAVE_UI_SCHEME: &str = "brave";

/// حقول `SerializedNavigationEntry` التي يقرأها ويكتبها
/// تخصيص Brave، عند حد الربط.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SerializedNavigation {
    /// يقابل `virtual_url()`/`set_virtual_url(...)` بنصه.
    pub virtual_url: String,
    /// يقابل `virtual_url_prefix()`/`set_virtual_url_prefix(...)`.
    pub virtual_url_prefix: String,
    /// يقابل `encoded_page_state()`/`set_encoded_page_state(...)`.
    pub encoded_page_state: String,
    /// يقابل `storage_partition_key()`/`set_storage_partition_key(...)`
    /// رمزيًا؛ بنيته عند Chromium/الحاويات.
    pub storage_partition_key: Option<String>,
}

/// يقابل `RestoreBraveSchemeAsChromeScheme(navigation)`:
/// إن كان مخطط الرابط الافتراضي `brave` استُبدل بـ
/// `chrome` وبقي بقية الرابط كما هو
/// (`GURL::Replacements::SetSchemeStr`).
pub fn restore_brave_scheme_as_chrome_scheme(navigation: &mut SerializedNavigation) {
    // `GURL::SchemeIs` يقارن المخطط المطبّع (صغير
    // الأحرف)؛ النص هنا spec مطبّع أصلًا، والمقارنة غير
    // الحساسة للحالة تحفظ الحكم إن وصل غير مطبّع.
    let url = &navigation.virtual_url;
    if url.len() > K_BRAVE_UI_SCHEME.len()
        && url
            .get(..K_BRAVE_UI_SCHEME.len())
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case(K_BRAVE_UI_SCHEME))
        && url.as_bytes()[K_BRAVE_UI_SCHEME.len()] == b':'
    {
        let rest = url[K_BRAVE_UI_SCHEME.len() + 1..].to_string();
        navigation.virtual_url = format!("{K_CHROME_UI_SCHEME}:{rest}");
    }
}

/// قرار فرع الحاويات في `BraveSanitizePageStateForPickle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SanitizePageStateDecision {
    /// إرجاع `page_state` كما هو (الحاويات معطلة بناءً
    /// أو feature أو بادئة فارغة أو حالة فارغة).
    KeepAsIs,
    /// على حد الربط تنفيذ `MaybePrefixContainerPageState`:
    /// فك PageState وإضافة بادئة الرابط الافتراضي
    /// لأعلاها وإعادة ترميزها.
    PrefixContainerPageState,
}

/// يقابل `BraveSanitizePageStateForPickle(navigation,
/// page_state)` بقراره: التعليق الأصلي «Called when
/// saving a session, at the end of
/// ContentSerializedNavigationDriver::
/// GetSanitizedPageStateForPickle(), right before the
/// PageState is written to disk. `navigation` has already
/// been populated by ContentSerializedNavigationBuilder::
/// FromNavigationEntry() (see BraveSerializeNavigationEntry()),
/// and `page_state` is upstream's sanitized PageState.
/// Returns the PageState to persist.»
pub fn brave_sanitize_page_state_for_pickle(
    containers_build_enabled: bool,
    containers_feature_enabled: bool,
    navigation: &SerializedNavigation,
    page_state: &str,
) -> SanitizePageStateDecision {
    if containers_build_enabled
        && containers_feature_enabled
        && !navigation.virtual_url_prefix.is_empty()
        && !page_state.is_empty()
    {
        return SanitizePageStateDecision::PrefixContainerPageState;
    }
    SanitizePageStateDecision::KeepAsIs
}

/// نتيجة تحليل رابط حاوية عند حد الربط
/// (`containers::RestoreStoragePartitionKeyFromUrl`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredContainerUrl {
    /// يقابل `result->url_prefix_length`.
    pub url_prefix_length: usize,
    /// يقابل `result->url` بنصه.
    pub url: String,
    /// يقابل `result->storage_partition_key` رمزيًا.
    pub storage_partition_key: String,
}

/// يقابل `BraveSanitizeNavigation(navigation)`: التعليق
/// الأصلي «Called when restoring a session, at the start
/// of ContentSerializedNavigationDriver::Sanitize(), right
/// after `navigation` has been read from disk or sync and
/// before it is converted into a NavigationEntry by
/// ContentSerializedNavigationBuilder::ToNavigationEntry()
/// (see BraveRestoreNavigationEntry()).»
///
/// يعيد هل يلزم حد الربط إزالة بادئة أعلى PageState
/// (`RemoveTopURLPrefix`) بعد أن طبّق هنا بقية فرع
/// `MaybeRestoreContainerStoragePartitionKey` بترتيبه.
/// `restore_container_url` فعل ربط الحاويات ولا يُستدعى
/// إلا حيث يستدعيه الأصل.
pub fn brave_sanitize_navigation(
    containers_build_enabled: bool,
    containers_feature_enabled: bool,
    navigation: &mut SerializedNavigation,
    restore_container_url: impl FnOnce(&str) -> Option<RestoredContainerUrl>,
) -> bool {
    restore_brave_scheme_as_chrome_scheme(navigation);

    if !containers_build_enabled || !containers_feature_enabled {
        return false;
    }
    let Some(result) = restore_container_url(&navigation.virtual_url.clone()) else {
        return false;
    };
    // `std::string::substr(0, n)` في الأصل يقصّ n عند
    // طول النص ولا يوقف؛ القصّ هنا مثله حتى لا يتوسع
    // الإيقاف الفوري لخطأ عادي من حد الربط (بند 19).
    let mut prefix_len = result.url_prefix_length.min(navigation.virtual_url.len());
    while prefix_len > 0 && !navigation.virtual_url.is_char_boundary(prefix_len) {
        prefix_len -= 1;
    }
    navigation.virtual_url_prefix = navigation.virtual_url[..prefix_len].to_string();
    navigation.virtual_url = result.url;
    navigation.storage_partition_key = Some(result.storage_partition_key);
    !navigation.encoded_page_state.is_empty()
}

/// قرار `BraveSerializeNavigationEntry` عند الحفظ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerializeNavigationDecision {
    /// لا شيء (الحاويات معطلة أو لا مفتاح قسم أو بادئة
    /// غير صالحة).
    Nothing,
    /// على حد الربط ضبط `virtual_url_prefix` ثم
    /// `storage_partition_key` على التنقّل المسلسل
    /// بهاتين القيمتين بترتيب الأصل.
    SaveContainerStoragePartitionKey {
        /// يقابل `*url_prefix`.
        url_prefix: String,
        /// يقابل `*storage_partition_key_to_restore` رمزيًا.
        storage_partition_key: String,
    },
}

/// يقابل `BraveSerializeNavigationEntry(entry, navigation)`
/// بقراره وترتيب شروطه وقصر دائرته: التعليق الأصلي
/// «Called when saving a session, at the end of
/// ContentSerializedNavigationBuilder::FromNavigationEntry(),
/// once upstream has populated `navigation` from the
/// in-memory `entry`.» جلب مفتاح القسم
/// (`GetStoragePartitionKeyToRestore`) وتوليد البادئة
/// (`StoragePartitionKeyToUrlPrefix`) فعلا ربط كسولان
/// لا يُستدعيان إلا حيث يستدعيهما الأصل.
pub fn brave_serialize_navigation_entry(
    containers_build_enabled: bool,
    containers_feature_enabled: bool,
    storage_partition_key_to_restore: impl FnOnce() -> Option<String>,
    url_prefix_for_key: impl FnOnce(&str) -> Option<String>,
) -> SerializeNavigationDecision {
    if !containers_build_enabled || !containers_feature_enabled {
        return SerializeNavigationDecision::Nothing;
    }
    let Some(storage_partition_key) = storage_partition_key_to_restore() else {
        return SerializeNavigationDecision::Nothing;
    };
    let Some(url_prefix) = url_prefix_for_key(&storage_partition_key) else {
        return SerializeNavigationDecision::Nothing;
    };
    SerializeNavigationDecision::SaveContainerStoragePartitionKey {
        url_prefix,
        storage_partition_key,
    }
}

/// يقابل `BraveRestoreNavigationEntry(navigation, entry)`
/// بقراره: التعليق الأصلي «Called when restoring a
/// session, at the end of
/// ContentSerializedNavigationBuilder::ToNavigationEntry(),
/// once upstream has created `entry` from `navigation`.»
/// يعيد هل يضبط حد الربط مفتاح قسم التخزين على المدخل.
pub fn brave_restore_navigation_entry(
    containers_build_enabled: bool,
    containers_feature_enabled: bool,
    navigation: &SerializedNavigation,
) -> bool {
    containers_build_enabled
        && containers_feature_enabled
        && navigation.storage_partition_key.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn navigation(virtual_url: &str) -> SerializedNavigation {
        SerializedNavigation {
            virtual_url: virtual_url.to_string(),
            ..Default::default()
        }
    }

    // انعكاس BraveContentSerializedNavigationDriverTest.
    // SanitizeConvertsBraveVirtualUrlToChrome.
    #[test]
    fn sanitize_converts_brave_virtual_url_to_chrome() {
        let mut nav = navigation("brave://flags");
        let remove_prefix = brave_sanitize_navigation(false, false, &mut nav, |_| {
            panic!("containers restore must not run when build-disabled")
        });
        assert!(!remove_prefix);
        assert_eq!(nav.virtual_url, "chrome://flags");
    }

    #[test]
    fn scheme_restore_leaves_other_urls_untouched() {
        for url in [
            "chrome://flags",
            "https://example.com/",
            "brave:flags",
            "BRAVE://flags",
        ] {
            let mut nav = navigation(url);
            restore_brave_scheme_as_chrome_scheme(&mut nav);
            let expected = match url {
                "brave:flags" => "chrome:flags",
                "BRAVE://flags" => "chrome://flags",
                other => other,
            };
            assert_eq!(nav.virtual_url, expected);
        }
    }

    #[test]
    fn sanitize_page_state_decision_branches() {
        let mut nav = navigation("https://example.com/");
        nav.virtual_url_prefix = "containers+uuid:".to_string();
        assert_eq!(
            brave_sanitize_page_state_for_pickle(true, true, &nav, "state"),
            SanitizePageStateDecision::PrefixContainerPageState
        );
        assert_eq!(
            brave_sanitize_page_state_for_pickle(false, true, &nav, "state"),
            SanitizePageStateDecision::KeepAsIs
        );
        assert_eq!(
            brave_sanitize_page_state_for_pickle(true, false, &nav, "state"),
            SanitizePageStateDecision::KeepAsIs
        );
        assert_eq!(
            brave_sanitize_page_state_for_pickle(true, true, &nav, ""),
            SanitizePageStateDecision::KeepAsIs
        );
        nav.virtual_url_prefix.clear();
        assert_eq!(
            brave_sanitize_page_state_for_pickle(true, true, &nav, "state"),
            SanitizePageStateDecision::KeepAsIs
        );
    }

    #[test]
    fn sanitize_navigation_restores_container_key_in_order() {
        let mut nav = navigation("containers+uuid:https://example.com/");
        nav.encoded_page_state = "state".to_string();
        let remove_prefix = brave_sanitize_navigation(true, true, &mut nav, |url| {
            assert_eq!(url, "containers+uuid:https://example.com/");
            Some(RestoredContainerUrl {
                url_prefix_length: "containers+uuid:".len(),
                url: "https://example.com/".to_string(),
                storage_partition_key: "key".to_string(),
            })
        });
        assert!(remove_prefix);
        assert_eq!(nav.virtual_url_prefix, "containers+uuid:");
        assert_eq!(nav.virtual_url, "https://example.com/");
        assert_eq!(nav.storage_partition_key.as_deref(), Some("key"));

        // Feature off: prefix stays, URL remains unhandleable.
        let mut nav = navigation("containers+uuid:https://example.com/");
        let remove_prefix = brave_sanitize_navigation(true, false, &mut nav, |_| {
            panic!("containers restore must not run when feature-disabled")
        });
        assert!(!remove_prefix);
        assert_eq!(nav.virtual_url, "containers+uuid:https://example.com/");
    }

    #[test]
    fn sanitize_navigation_clamps_oversized_prefix_length() {
        // substr الأصل يقصّ ولا يوقف (بند 19: لا توسعة).
        let mut nav = navigation("containers+uuid:https://example.com/");
        let remove_prefix = brave_sanitize_navigation(true, true, &mut nav, |_| {
            Some(RestoredContainerUrl {
                url_prefix_length: usize::MAX,
                url: "https://example.com/".to_string(),
                storage_partition_key: "key".to_string(),
            })
        });
        assert!(!remove_prefix);
        assert_eq!(
            nav.virtual_url_prefix,
            "containers+uuid:https://example.com/"
        );
    }

    #[test]
    fn serialize_and_restore_decisions() {
        assert_eq!(
            brave_serialize_navigation_entry(
                true,
                true,
                || Some("key".to_string()),
                |key| {
                    assert_eq!(key, "key");
                    Some("containers+uuid:".to_string())
                }
            ),
            SerializeNavigationDecision::SaveContainerStoragePartitionKey {
                url_prefix: "containers+uuid:".to_string(),
                storage_partition_key: "key".to_string(),
            }
        );
        // قصر الدائرة بترتيب الأصل.
        assert_eq!(
            brave_serialize_navigation_entry(
                false,
                true,
                || panic!("key must not be fetched when build-disabled"),
                |_| panic!("prefix must not be generated when build-disabled")
            ),
            SerializeNavigationDecision::Nothing
        );
        assert_eq!(
            brave_serialize_navigation_entry(
                true,
                false,
                || panic!("key must not be fetched when feature-disabled"),
                |_| panic!("prefix must not be generated when feature-disabled")
            ),
            SerializeNavigationDecision::Nothing
        );
        assert_eq!(
            brave_serialize_navigation_entry(
                true,
                true,
                || None,
                |_| { panic!("prefix must not be generated without a key") }
            ),
            SerializeNavigationDecision::Nothing
        );
        assert_eq!(
            brave_serialize_navigation_entry(true, true, || Some("key".to_string()), |_| None),
            SerializeNavigationDecision::Nothing
        );

        let mut nav = navigation("https://example.com/");
        assert!(!brave_restore_navigation_entry(true, true, &nav));
        nav.storage_partition_key = Some("key".to_string());
        assert!(brave_restore_navigation_entry(true, true, &nav));
        assert!(!brave_restore_navigation_entry(false, true, &nav));
        assert!(!brave_restore_navigation_entry(true, false, &nav));
    }
}
