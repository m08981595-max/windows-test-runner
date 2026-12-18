/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات CTA الخاصة بـWeb Discovery — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `browser/web_discovery/web_discovery_cta_util.h`
//! - `browser/web_discovery/web_discovery_cta_util.cc`
//!   وثابتا الـpref اللذان يستعملهما الأصل من
//!   `components/constants/pref_names.h` (سطرا
//!   `kWebDiscoveryEnabled` و`kWebDiscoveryCTAState`).
//!
//! اختبارات الأصل `browser/web_discovery/
//! web_discovery_unittest.cc` منعكسة أسفل الملف في حالات
//! `ShouldShowInfoBarTest` و
//! `ShouldNotShowInfoBarWhenManagedByPolicy` بنفس البيانات
//! والترتيب؛ حالتا `InitialDataTest` و
//! `ShouldCreateTabHelperWithPrivateProfileTest` تخصان
//! `WebDiscoveryTabHelper` غير المترجم هنا (عيب صريح).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` و`base::DictValue` و`TemplateURLService`
//!   و`base::Clock` (Chromium) عند حد الربط: قيم الـprefs
//!   وكون الـpref مدارًا بسياسة وكون مزود البحث الافتراضي
//!   Brave ووقت الآن مداخل، وقاموس الحالة [`PrefValue`]
//!   أزواج مرتبة. مقارنة `prepopulate_id()` بـ
//!   `PREPOPULATED_ENGINE_ID_BRAVE` عند الحد لأن قيمة
//!   التعداد تتغير بشرط Android في الأصل.
//! - `base::Time` ممثل بميكروثانية `i64` من حقبة
//!   `base::Time` نفسها و`is_null()` بـ`None` (قيمته
//!   الداخلية صفر)؛ `base::Days(1)` يساوي
//!   86,400,000,000 ميكروثانية، وطرح الوقتين مشبّع كما
//!   حساب `base::TimeDelta` المقيد في Chromium فلا
//!   فيض على قيم متطرفة من الـprefs. تحويلا
//!   `ValueToTime`/`TimeToValue` عند الحد؛ قيمة
//!   `last_displayed` غير الصالحة في الأصل تفك
//!   `std::optional` فارغًا (سلوك غير معرّف) فلا تُخترع
//!   هنا.
//! - متغير الاختبار الثابت `GetWebDiscoveryCTAIDForTesting`
//!   (`base::NoDestructor<std::string>` يرجع مرجعًا
//!   قابلًا للكتابة) ممثل بمخزن ثابت خلف قفل ودالتَي
//!   قراءة وكتابة؛ `testing_id` في
//!   [`get_web_discovery_current_cta_id`] قيمته عند الحد.
//!
//! ## بندا 19 و20 — `DCHECK` و`CHECK_IS_TEST`
//! - `IsBraveSearchDefault` يبدأ بـ`DCHECK(template_service)`
//!   (`web_discovery_cta_util.cc:32`): المستدعي الوحيد
//!   يفحص `!service` قبل النداء (`cc:94`) فقصر الدائرة
//!   يجعل الفراغ مستحيلًا في الاستعمال الصحيح؛ يقابله
//!   `debug_assert!` فقط (بند 20)، فلا إيقاف في release
//!   على هذا الفرع — فك المؤشر الفارغ في أصل release
//!   سلوك غير معرّف لا فرع `CHECK` — وغياب مزود افتراضي
//!   يرجع `false` كما الأصل (`cc:35-36`).
//! - `GetWebDiscoveryCurrentCTAId` يستدعي `CHECK_IS_TEST()`
//!   حين يُضبط معرّف الاختبار: ضبطه خارج اختبار مستحيل
//!   في الاستعمال الصحيح، فيبقى إيقافًا فوريًا `panic!`
//!   باختبار `should_panic` أسفل الملف.

/// يقابل `kWebDiscoveryEnabled` من
/// `components/constants/pref_names.h`.
pub const K_WEB_DISCOVERY_ENABLED: &str = "brave.web_discovery_enabled";
/// يقابل `kWebDiscoveryCTAState` من
/// `components/constants/pref_names.h`.
pub const K_WEB_DISCOVERY_CTA_STATE: &str = "brave.web_discovery.cta_state";

// من الـanonymous namespace في web_discovery_cta_util.cc
// بالترتيب نفسه:
/// يقابل `kMaxDisplayCount`.
pub const K_MAX_DISPLAY_COUNT: i32 = 5;
/// يقابل `kWebDiscoveryCTAStateIdKey`.
pub const K_WEB_DISCOVERY_CTA_STATE_ID_KEY: &str = "id";
/// يقابل `kWebDiscoveryCTAStateCountKey`.
pub const K_WEB_DISCOVERY_CTA_STATE_COUNT_KEY: &str = "count";
/// يقابل `kWebDiscoveryCTAStateDismissedKey`.
pub const K_WEB_DISCOVERY_CTA_STATE_DISMISSED_KEY: &str = "dismissed";
/// يقابل `kWebDiscoveryCTAStateLastDisplayedKey`.
pub const K_WEB_DISCOVERY_CTA_STATE_LAST_DISPLAYED_KEY: &str = "last_displayed";

/// يقابل `base::Days(1)` بالميكروثانية.
const ONE_DAY_MICROS: i64 = 24 * 60 * 60 * 1_000_000;

// Stores the current cta's state.

/// يقابل `struct WebDiscoveryCTAState` بحقوله وترتيبها
/// وافتراضياتها.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebDiscoveryCTAState {
    /// يقابل `std::string id`.
    pub id: String,
    // The number of times Infobar shown so far.
    /// يقابل `int count = 0`.
    pub count: i32,
    /// يقابل `bool dismissed = false`.
    pub dismissed: bool,
    /// يقابل `base::Time last_displayed`؛ `None` يقابل
    /// `is_null()`.
    pub last_displayed: Option<i64>,
}

/// قيمة قاموس prefs بقدر ما يقرأه الأصل ويكتبه:
/// `FindString`/`FindInt`/`FindBool`/`Find` مع
/// `ValueToTime`، وكتابات `DictValue::Set` الأربع.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefValue {
    /// يقابل قيمة `base::Value` نصية.
    String(String),
    /// يقابل قيمة `base::Value` عددية صحيحة.
    Int(i32),
    /// يقابل قيمة `base::Value` منطقية.
    Bool(bool),
    /// يقابل قيمة وقت `base::TimeToValue`؛ `None` يقابل
    /// وقتًا فارغًا `is_null()`.
    Time(Option<i64>),
    /// أي قيمة أخرى لا يطابق نوعها ما يبحث عنه الأصل.
    Other,
}

fn find<'a>(dict: &'a [(&str, PrefValue)], key: &str) -> Option<&'a PrefValue> {
    dict.iter()
        .find(|(entry_key, _)| *entry_key == key)
        .map(|(_, value)| value)
}

/// يقابل `GetWebDiscoveryCTAState(PrefService* prefs,
/// const std::string& cta_id)`؛ `state_dict` قيمة
/// `prefs->GetDict(kWebDiscoveryCTAState)` عند حد الربط،
/// بفروع الأصل وترتيبها حرفيًا.
pub fn get_web_discovery_cta_state(
    state_dict: &[(&str, PrefValue)],
    cta_id: &str,
) -> WebDiscoveryCTAState {
    let mut state = WebDiscoveryCTAState::default();
    let id = match find(state_dict, K_WEB_DISCOVERY_CTA_STATE_ID_KEY) {
        Some(PrefValue::String(id)) => Some(id.as_str()),
        _ => None,
    };
    let Some(id) = id.filter(|id| *id == cta_id) else {
        // Give fresh state with new id.
        state.id = cta_id.to_string();
        return state;
    };

    state.id = id.to_string();

    let count = match find(state_dict, K_WEB_DISCOVERY_CTA_STATE_COUNT_KEY) {
        Some(PrefValue::Int(count)) => Some(*count),
        _ => None,
    };
    let dismissed = match find(state_dict, K_WEB_DISCOVERY_CTA_STATE_DISMISSED_KEY) {
        Some(PrefValue::Bool(dismissed)) => Some(*dismissed),
        _ => None,
    };
    let last_displayed = find(state_dict, K_WEB_DISCOVERY_CTA_STATE_LAST_DISPLAYED_KEY);
    // If state is invalid, give fresh one.
    let (Some(count), Some(dismissed), Some(last_displayed)) = (count, dismissed, last_displayed)
    else {
        return state;
    };

    state.count = count;
    state.dismissed = dismissed;
    state.last_displayed = match last_displayed {
        PrefValue::Time(time) => *time,
        // base::ValueToTime on a non-time value returns
        // nullopt in the original and `*` on it is
        // undefined behavior; not invented here.
        _ => None,
    };

    state
}

/// يقابل `IsBraveSearchDefault(TemplateURLService*
/// template_service)` من الـanonymous namespace؛
/// `default_provider_is_brave` عند حد الربط: `None` غياب
/// `GetDefaultSearchProvider()`، و`Some(b)` نتيجة مقارنة
/// `prepopulate_id()` بـ`PREPOPULATED_ENGINE_ID_BRAVE`.
/// غياب الخدمة نفسها (`service` الخارجي `None`) فرع
/// `DCHECK` المستحيل (بندا 19 و20): `debug_assert!` فقط،
/// ففي release لا إيقاف على هذا الفرع؛ والمستدعي الوحيد
/// يقصر الدائرة على غياب الخدمة قبل النداء كما الأصل.
fn is_brave_search_default(service: Option<Option<bool>>) -> bool {
    debug_assert!(service.is_some(), "DCHECK(template_service)");
    match service {
        Some(default_provider_is_brave) => default_provider_is_brave.unwrap_or(false),
        None => false,
    }
}

/// يقابل `GetWebDiscoveryCurrentCTAId()`؛ `testing_id`
/// قيمة `GetWebDiscoveryCTAIDForTesting()` و`is_test`
/// نتيجة `CHECK_IS_TEST()` عند حد الربط (بند 19).
pub fn get_web_discovery_current_cta_id(testing_id: &str, is_test: bool) -> &str {
    if !testing_id.is_empty() {
        if !is_test {
            panic!("CHECK_IS_TEST()");
        }
        return testing_id;
    }

    // Update this when we want to start cta again.
    // TODO(simonhong): Need to improve for updating current cta id.
    // Maybe fetching new cta id remotely?
    const K_CURRENT_CTA_ID: &str = "v1";
    K_CURRENT_CTA_ID
}

/// يقابل `ShouldShowWebDiscoveryInfoBar(TemplateURLService*
/// service, PrefService* prefs, const WebDiscoveryCTAState&
/// state, base::Clock* test_clock)` بفروعه وترتيبها
/// حرفيًا؛ `web_discovery_enabled` قيمة
/// `prefs->GetBoolean(kWebDiscoveryEnabled)`،
/// و`web_discovery_managed` قيمة
/// `prefs->IsManagedPreference(kWebDiscoveryEnabled)`،
/// و`service` كما في [`is_brave_search_default`]،
/// و`now` قيمة `test_clock->Now()` أو `base::Time::Now()`
/// بالميكروثانية، وكلها عند حد الربط.
pub fn should_show_web_discovery_info_bar(
    web_discovery_enabled: bool,
    web_discovery_managed: bool,
    service: Option<Option<bool>>,
    state: &WebDiscoveryCTAState,
    now: i64,
) -> bool {
    if web_discovery_enabled || web_discovery_managed {
        return false;
    }

    if service.is_none() || !is_brave_search_default(service) {
        return false;
    }

    // Show when |state| is newly created one.
    if state.last_displayed.is_none() && state.count == 0 {
        return true;
    }

    // Don't show if user dismissed explicitely.
    if state.dismissed {
        return false;
    }

    // Don't show same cta more than 5 times.
    if state.count >= K_MAX_DISPLAY_COUNT {
        return false;
    }

    // Don't show if |last_displayed| is not valid.
    // ex) last_displayed is newer than now.
    let last_displayed = state.last_displayed.unwrap_or(0);
    if now < last_displayed {
        return false;
    }

    // Don't show same cta twice in one day.
    // base::TimeDelta subtraction is clamped in Chromium;
    // saturating_sub keeps extreme pref values from
    // overflowing (ordinary input, not a CHECK branch).
    if now.saturating_sub(last_displayed) < ONE_DAY_MICROS {
        return false;
    }

    true
}

/// يقابل `SetWebDiscoveryCTAStateToPrefs(PrefService*
/// prefs, const WebDiscoveryCTAState& state)`؛ يرجع أزواج
/// `DictValue::Set` الأربع بترتيب الأصل ليكتبها حد الربط
/// في `kWebDiscoveryCTAState`.
pub fn set_web_discovery_cta_state_to_prefs(
    state: &WebDiscoveryCTAState,
) -> [(&'static str, PrefValue); 4] {
    [
        (
            K_WEB_DISCOVERY_CTA_STATE_ID_KEY,
            PrefValue::String(state.id.clone()),
        ),
        (
            K_WEB_DISCOVERY_CTA_STATE_COUNT_KEY,
            PrefValue::Int(state.count),
        ),
        (
            K_WEB_DISCOVERY_CTA_STATE_DISMISSED_KEY,
            PrefValue::Bool(state.dismissed),
        ),
        (
            K_WEB_DISCOVERY_CTA_STATE_LAST_DISPLAYED_KEY,
            PrefValue::Time(state.last_displayed),
        ),
    ]
}

/// يقابل `GetWebDiscoveryCTAIDForTesting()`: في الأصل
/// `static base::NoDestructor<std::string>` يرجع مرجعًا
/// قابلًا للكتابة يعيش طوال العملية؛ هنا مخزن ثابت خلف
/// قفل (الأصل غير آمن للخيوط، والقفل لا يغير القيم).
/// القراءة نسخة، والكتابة بـ
/// [`set_web_discovery_cta_id_for_testing`] (تعيين
/// المرجع في الأصل، ومسحه في `TearDown` بتعيين `""`).
pub fn get_web_discovery_cta_id_for_testing() -> String {
    lock_unpoisoned(cta_id_for_testing()).clone()
}

/// كتابة مرجع `GetWebDiscoveryCTAIDForTesting()` في
/// الأصل (`GetWebDiscoveryCTAIDForTesting() = "v2"` و
/// `.clear()` في `TearDown`).
pub fn set_web_discovery_cta_id_for_testing(cta_id: &str) {
    *lock_unpoisoned(cta_id_for_testing()) = cta_id.to_string();
}

/// قفل بلا إيقاف على التسمم: الأصل مخزن بلا قفل أصلًا،
/// فتسمم قفل Rust (لا يحدث إلا بعد `panic!` أثناء حمل
/// القفل) ليس موضع إيقاف في الأصل ولا يُوسَّع إليه
/// (بند 20)؛ يُسترد الحارس وتُقرأ القيمة كما هي.
fn lock_unpoisoned<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn cta_id_for_testing() -> &'static std::sync::Mutex<String> {
    static CTA_ID: std::sync::OnceLock<std::sync::Mutex<String>> = std::sync::OnceLock::new();
    CTA_ID.get_or_init(|| std::sync::Mutex::new(String::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس ShouldShowInfoBarTest من
    // web_discovery_unittest.cc بنفس البيانات والترتيب:
    // مزود غير Brave ثم Brave، تفعيل pref ثم إطفاؤه،
    // count=3 الآن، مرور يوم، count=5، count=4،
    // dismissed، ثم معرّف اختبار جديد "v2".
    #[test]
    fn should_show_info_bar_test() {
        let now = 1_000 * ONE_DAY_MICROS;
        let mut dict: Vec<(&str, PrefValue)> = Vec::new();
        let current_state = |dict: &[(&str, PrefValue)], testing_id: &str| {
            get_web_discovery_cta_state(dict, get_web_discovery_current_cta_id(testing_id, true))
        };

        // Test with search provider change.
        // Set Non as a default provider.
        assert!(!should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(false)),
            &current_state(&dict, ""),
            now
        ));

        // Set Brave as a default provider.
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        // Don't show if already enabled.
        assert!(!should_show_web_discovery_info_bar(
            true,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        let mut state = current_state(&dict, "");
        state.count = 3;
        state.last_displayed = Some(now);
        dict = set_web_discovery_cta_state_to_prefs(&state)
            .into_iter()
            .collect();

        // Should not show because 1day is not passed from previous display
        assert!(!should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        // Should show after one day passed.
        let now = now + ONE_DAY_MICROS;
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        state.count = 5;
        dict = set_web_discovery_cta_state_to_prefs(&state)
            .into_iter()
            .collect();
        assert!(!should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        state.count = 4;
        dict = set_web_discovery_cta_state_to_prefs(&state)
            .into_iter()
            .collect();
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        // Don't show again if dismissed already.
        state.dismissed = true;
        dict = set_web_discovery_cta_state_to_prefs(&state)
            .into_iter()
            .collect();
        assert!(!should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, ""),
            now
        ));

        // Start new CTA when new id is set.
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &current_state(&dict, "v2"),
            now
        ));
    }

    // انعكاس ShouldNotShowInfoBarWhenManagedByPolicy:
    // سياسة معطّلة ثم مفعّلة ثم مزالة.
    #[test]
    fn should_not_show_info_bar_when_managed_by_policy() {
        let now = 1_000 * ONE_DAY_MICROS;
        let state = get_web_discovery_cta_state(&[], "v1");
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &state,
            now
        ));
        // When the policy disables Web Discovery, infobar should not show.
        assert!(!should_show_web_discovery_info_bar(
            false,
            true,
            Some(Some(true)),
            &state,
            now
        ));
        // When the policy enables Web Discovery, infobar should also not show.
        assert!(!should_show_web_discovery_info_bar(
            true,
            true,
            Some(Some(true)),
            &state,
            now
        ));
        // Removing the managed pref should allow the infobar to show again.
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &state,
            now
        ));
    }

    #[test]
    fn cta_state_invalid_dict_gives_fresh_state() {
        // Missing id: fresh state with new id.
        let state = get_web_discovery_cta_state(&[], "v1");
        assert_eq!(state.id, "v1");
        assert_eq!(state.count, 0);
        assert!(!state.dismissed);
        assert_eq!(state.last_displayed, None);
        // Matching id but missing count/dismissed/last_displayed:
        // state with only the id, as in the original.
        let dict = [("id", PrefValue::String("v1".to_string()))];
        let state = get_web_discovery_cta_state(&dict, "v1");
        assert_eq!(state.id, "v1");
        assert_eq!(state.count, 0);
        assert_eq!(state.last_displayed, None);
    }

    #[test]
    fn should_show_remaining_branches() {
        let now = 1_000 * ONE_DAY_MICROS;
        // No service at all.
        let fresh = WebDiscoveryCTAState {
            id: "v1".to_string(),
            ..Default::default()
        };
        assert!(!should_show_web_discovery_info_bar(
            false, false, None, &fresh, now
        ));
        // No default provider.
        assert!(!should_show_web_discovery_info_bar(
            false,
            false,
            Some(None),
            &fresh,
            now
        ));
        // last_displayed newer than now.
        let future = WebDiscoveryCTAState {
            id: "v1".to_string(),
            count: 1,
            dismissed: false,
            last_displayed: Some(now + 1),
        };
        assert!(!should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &future,
            now
        ));
    }

    #[test]
    fn should_show_extreme_and_null_last_displayed() {
        // قيمة متطرفة من الـprefs: طرح الوقتين في الأصل
        // مقيد فلا فيض ولا إيقاف (خطأ عادي لا CHECK).
        let extreme = WebDiscoveryCTAState {
            id: "v1".to_string(),
            count: 1,
            dismissed: false,
            last_displayed: Some(i64::MIN),
        };
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &extreme,
            i64::MAX
        ));
        // last_displayed فارغ مع count غير صفر: قيمته
        // الداخلية صفر في الأصل، فيمر يوم بسهولة.
        let null_last = WebDiscoveryCTAState {
            id: "v1".to_string(),
            count: 3,
            dismissed: false,
            last_displayed: None,
        };
        assert!(should_show_web_discovery_info_bar(
            false,
            false,
            Some(Some(true)),
            &null_last,
            1_000 * ONE_DAY_MICROS
        ));
    }

    #[test]
    fn cta_id_for_testing_storage_roundtrip() {
        // تعيين المرجع ومسحه كما في اختبار الأصل وTearDown.
        set_web_discovery_cta_id_for_testing("v2");
        assert_eq!(get_web_discovery_cta_id_for_testing(), "v2");
        assert_eq!(
            get_web_discovery_current_cta_id(&get_web_discovery_cta_id_for_testing(), true),
            "v2"
        );
        set_web_discovery_cta_id_for_testing("");
        assert_eq!(get_web_discovery_cta_id_for_testing(), "");
    }

    #[test]
    #[should_panic(expected = "CHECK_IS_TEST()")]
    fn current_cta_id_testing_id_outside_test_panics() {
        let _ = get_web_discovery_current_cta_id("v2", false);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK(template_service)")]
    fn is_brave_search_default_without_service_debug_asserts() {
        let _ = is_brave_search_default(None);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn is_brave_search_default_without_service_release_no_stop() {
        // DCHECK في الأصل debug فقط (بند 20): في release
        // لا إيقاف على هذا الفرع، والمستدعي يقصر الدائرة
        // على غياب الخدمة قبل النداء أصلًا.
        assert!(!is_brave_search_default(None));
    }

    #[test]
    fn poisoned_lock_is_recovered_not_a_stop() {
        // تسمم القفل ليس موضع إيقاف في الأصل (مخزن بلا
        // قفل) فلا يُوسَّع إليه الإيقاف (بند 20).
        let mutex = std::sync::Mutex::new("v2".to_string());
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = mutex.lock().unwrap_or_else(|p| p.into_inner());
            panic!("poison the lock");
        }));
        assert_eq!(*lock_unpoisoned(&mutex), "v2");
    }
}
