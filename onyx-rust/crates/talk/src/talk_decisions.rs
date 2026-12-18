//! قرارات Talk النقية خارج `components/brave_talk/` — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! المكوّن نفسه لا منطق فيه غير prefين وbuildflag؛ القرارات
//! أدناه هي كل ما وُجد نقيًا في المستهلكين (بحث موثق في
//! `docs/WAVE7-TALK-AR.md`)، وكل قرار بمرجع ملفه الأصلي.
//! ما يملكه مكوّن آخر (Sidebar/NTP/Commands/Policy/Origin)
//! تُرجم هنا قرارُ Talk فيه فقط، لا المكوّن كله؛ عند ترجمة
//! مالكه يُنقل القرار إليه أو يُستدعى من هنا — لا يُكرَّر.
//!
//! بوابة `ENABLE_BRAVE_TALK` مدخل صريح حيث للأصل فرع `#else`
//! صريح؛ وحيث الحالة موجودة فقط داخل `#if` (بلا فرع مقابل)
//! الدالة بلا بوابة ويُوثَّق أن المستدعي مدمج شرطيًا في الأصل.
//! لا فرع `NOTREACHED`/`CHECK` في ملفات Talk نفسها
//! (`components/brave_talk/` و`brave_talk_api.*`: بحث بلا
//! نتائج)، لكن حالة Talk في
//! `SidePanelIdFromSideBarItemType`
//! (`browser/ui/sidebar/sidebar_utils.cc`) تسقط صراحة إلى
//! `NOTREACHED()` — مترجمة إيقافًا فوريًا في
//! [`talk_side_panel_entry_id`] باختبار `should_panic`
//! (SPEC-AR.md بند 19؛ عيب مراجعة R4-TALK-01). الـ`NOTREACHED`
//! في آخر `SidebarService::IsBuiltInItemAvailable` و
//! `MakeBuiltInItem` لا تبلغه حالة Talk (ترجع قيمة) ويخص
//! مفتاح Sidebar كله ومالكه ترجمة Sidebar.

use crate::pref_names::{PrefService, K_DISABLED_BY_POLICY, K_NEW_TAB_PAGE_SHOW_BRAVE_TALK};

/// `sidebar::kBraveTalkURL` (`components/sidebar/browser/
/// constants.h`، داخل `#if BUILDFLAG(ENABLE_BRAVE_TALK)`).
/// نطاق Brave حرفيًا: خدمة المكالمات على سيرفر Brave ليست في
/// السورس وتحتاج مقابلًا عندنا (بند 6، عيب TALK-01)؛ لا
/// يُخترع نطاق بديل الآن.
pub const K_BRAVE_TALK_URL: &str = "https://talk.brave.com/widget";

/// `sidebar::kBraveTalkHost` (الملف نفسه والبوابة نفسها).
pub const K_BRAVE_TALK_HOST: &str = "talk.brave.com";

/// قيمة `SidebarItem::BuiltInItemType::kBraveTalk = 1`
/// (`components/sidebar/browser/sidebar_item.h`). القيم
/// صريحة في الأصل ومحفوظة في pref الـsidebar ولا يُعاد
/// ترقيمها؛ النوع نفسه ملك ترجمة Sidebar، وهنا القيمة فقط
/// لأنها معرّف Talk المحفوظ.
pub const K_BRAVE_TALK_BUILT_IN_ITEM_TYPE_VALUE: i32 = 1;

/// `IDC_SHOW_BRAVE_TALK` (`app/brave_command_ids.h`).
pub const IDC_SHOW_BRAVE_TALK: i32 = 56049;

/// اسم سياسة `policy::key::kBraveTalkDisabled` المولّد من
/// `components/policy/resources/templates/policy_definitions/
/// BraveSoftware/BraveTalkDisabled.yaml` (ويظهر حرفيًا
/// `policy-key="BraveTalkDisabled"` في
/// `browser/resources/settings/brave_origin_page/
/// brave_origin_page.html.ts`).
pub const K_BRAVE_TALK_DISABLED_POLICY_KEY: &str = "BraveTalkDisabled";

/// `base::Value::Type::BOOLEAN` في مدخل خريطة السياسات
/// (`browser/policy/brave_simple_policy_map.h`). النوع الكامل
/// ملك طبقة Chromium/Policy؛ هنا قيمة المدخل فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyValueType {
    Boolean,
}

/// مدخل Talk في `kBraveSimplePolicyMap`
/// (`browser/policy/brave_simple_policy_map.h`، داخل
/// `#if BUILDFLAG(ENABLE_BRAVE_TALK)`):
/// `{policy::key::kBraveTalkDisabled,
/// brave_talk::prefs::kDisabledByPolicy,
/// base::Value::Type::BOOLEAN}`.
pub const BRAVE_TALK_POLICY_MAP_ENTRY: (&str, &str, PolicyValueType) = (
    K_BRAVE_TALK_DISABLED_POLICY_KEY,
    K_DISABLED_BY_POLICY,
    PolicyValueType::Boolean,
);

/// `settings_api::PrefType::kBoolean` في قائمة سماح إعدادات
/// Brave (`browser/extensions/api/settings_private/
/// brave_prefs_util.cc`). النوع الكامل ملك طبقة الإعدادات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPrefType {
    Boolean,
}

/// مدخل Talk في `s_brave_allowlist` (الملف نفسه، داخل
/// `#if BUILDFLAG(ENABLE_BRAVE_TALK)`):
/// `(*s_brave_allowlist)[kNewTabPageShowBraveTalk] =
/// settings_api::PrefType::kBoolean`. لاحظ أن
/// `kDisabledByPolicy` غير موجود في القائمة في الأصل.
pub const BRAVE_TALK_SETTINGS_ALLOWLIST_ENTRY: (&str, SettingsPrefType) =
    (K_NEW_TAB_PAGE_SHOW_BRAVE_TALK, SettingsPrefType::Boolean);

/// `BraveOriginServiceFactory::BraveOriginPrefMetadata`
/// بحقلي الأصل (`browser/brave_origin/
/// brave_origin_service_factory.h`). النوع الكامل ملك
/// ترجمة Brave Origin؛ هنا مدخل Talk فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BraveOriginPrefMetadata {
    pub origin_default_value: bool,
    pub user_settable: bool,
}

/// مدخل Talk في خريطة Brave Origin
/// (`browser/brave_origin/brave_origin_service_factory.cc`،
/// داخل `#if BUILDFLAG(ENABLE_BRAVE_TALK)`):
/// `{kDisabledByPolicy, BraveOriginPrefMetadata(true,
/// /*user_settable=*/false)}`.
pub const BRAVE_TALK_ORIGIN_PREF_ENTRY: (&str, BraveOriginPrefMetadata) = (
    K_DISABLED_BY_POLICY,
    BraveOriginPrefMetadata {
        origin_default_value: true,
        user_settable: false,
    },
);

/// قرار `SidebarService::IsBuiltInItemAvailable` لحالة
/// `kBraveTalk` (`components/sidebar/browser/
/// sidebar_service.cc`): `return
/// !prefs_->GetBoolean(kDisabledByPolicy)`. الحالة موجودة
/// فقط داخل `#if BUILDFLAG(ENABLE_BRAVE_TALK)` بلا فرع
/// مقابل، فلا بوابة هنا.
pub fn is_talk_built_in_item_available(prefs: &impl PrefService) -> bool {
    !prefs.get_boolean(K_DISABLED_BY_POLICY)
}

/// قرار `AcceleratorService::IsCommandDisabledByPolicy`
/// لحالة `IDC_SHOW_BRAVE_TALK`
/// (`browser/ui/commands/accelerator_service.cc`): مدمجًا
/// يرجع قيمة `kDisabledByPolicy`، وغير مدمج يرجع `true`
/// دائمًا (تعليق الأصل: «Talk not compiled in, always
/// disabled»).
pub const fn is_show_brave_talk_command_disabled_by_policy(
    enable_brave_talk: bool,
    disabled_by_policy: bool,
) -> bool {
    if enable_brave_talk {
        disabled_by_policy
    } else {
        true
    }
}

/// قرار تفعيل أمر Talk في `BraveBrowserCommandController`
/// (`browser/ui/brave_browser_command_controller.cc`):
/// `UpdateCommandEnabled(IDC_SHOW_BRAVE_TALK,
/// !GetBoolean(kDisabledByPolicy))` داخل `#if` فقط.
pub fn is_show_brave_talk_command_enabled(prefs: &impl PrefService) -> bool {
    !prefs.get_boolean(K_DISABLED_BY_POLICY)
}

/// قيمة `talkFeatureEnabled` في
/// `NewTabPageInitializer::AddLoadTimeValues`
/// (`browser/ui/webui/brave_new_tab_page_refresh/
/// new_tab_page_initializer.cc`): مدمجًا
/// `!GetBoolean(kDisabledByPolicy)`، وغير مدمج `false`.
pub const fn talk_feature_enabled(enable_brave_talk: bool, disabled_by_policy: bool) -> bool {
    if enable_brave_talk {
        !disabled_by_policy
    } else {
        false
    }
}

/// عرض ويدجت Talk في NTP القديم
/// (`components/brave_new_tab_ui/storage/new_tab_storage.ts`
/// و`containers/newTab/index.tsx`):
/// `braveTalkSupported && showBraveTalk &&
/// !isBraveTalkDisabledByPolicy` بترتيب الأصل.
pub const fn should_display_talk_widget(
    brave_talk_supported: bool,
    show_brave_talk: bool,
    is_brave_talk_disabled_by_policy: bool,
) -> bool {
    brave_talk_supported && show_brave_talk && !is_brave_talk_disabled_by_policy
}

/// عرض ويدجت Talk في NTP الجديد
/// (`browser/resources/brave_new_tab_page_refresh/
/// components/widgets/widget_stack.tsx`):
/// `talkFeatureEnabled && showTalkWidget`.
pub const fn should_display_talk_widget_refresh(
    talk_feature_enabled: bool,
    show_talk_widget: bool,
) -> bool {
    talk_feature_enabled && show_talk_widget
}

/// إظهار بطاقة إعدادات Talk في NTP القديم
/// (`components/brave_new_tab_ui/containers/newTab/
/// settings/cards.tsx`):
/// `braveTalkSupported && !isBraveTalkDisabledByPolicy`.
pub const fn should_show_talk_settings_card(
    brave_talk_supported: bool,
    is_brave_talk_disabled_by_policy: bool,
) -> bool {
    brave_talk_supported && !is_brave_talk_disabled_by_policy
}

/// شريحة Talk من `ConvertURLToBuiltInItemURL`
/// (`browser/ui/sidebar/sidebar_utils.cc`): إن كان host
/// الرابط `kBraveTalkHost` يرجع `kBraveTalkURL`، وإلا
/// الرابط نفسه. تحويلا Bookmarks/Wallet في الدالة نفسها
/// ملك مالكيهما. استخراج الـhost من `GURL` حد طبقة
/// Chromium، فيُمرَّر `url_host` جاهزًا؛ المقارنة حرفية
/// كما في الأصل (`url.host() == kBraveTalkHost`) بلا
/// تطبيع من عندنا. البوابة مدخل لأن المقطع داخل `#if`.
pub fn convert_talk_url_to_built_in_item_url<'a>(
    enable_brave_talk: bool,
    url: &'a str,
    url_host: &str,
) -> &'a str {
    if enable_brave_talk && url_host == K_BRAVE_TALK_HOST {
        K_BRAVE_TALK_URL
    } else {
        url
    }
}

/// رابط `brave::ShowBraveTalk` (`browser/ui/brave_pages.cc`):
/// `ShowSingletonTabOverwritingNTP(browser,
/// GURL(sidebar::kBraveTalkURL))` داخل `#if` فقط. فتح
/// التبويب نفسه حد طبقة Chromium/UI لم يُترجم (TALK-03)؛
/// هنا قرار الرابط فقط.
pub const fn show_brave_talk_url() -> &'static str {
    K_BRAVE_TALK_URL
}

/// مفتاح إعداد NTP القديم لTalk
/// (`browser/ui/webui/new_tab_page/
/// brave_new_tab_message_handler.cc`): المدخل
/// `"showBraveTalk"` يقابل `kNewTabPageShowBraveTalk` داخل
/// `#if`؛ غير ذلك لا مقابل Talk (بقية المفاتيح ملك NTP،
/// وفرع `LOG(ERROR) << "Invalid setting key"` في الأصل
/// يخص الدالة كلها لا Talk).
pub fn talk_settings_key_to_pref(
    enable_brave_talk: bool,
    settings_key_input: &str,
) -> Option<&'static str> {
    if enable_brave_talk && settings_key_input == "showBraveTalk" {
        Some(K_NEW_TAB_PAGE_SHOW_BRAVE_TALK)
    } else {
        None
    }
}

/// مفاتيح بيانات prefs المرسلة لواجهة NTP القديم
/// (`brave_new_tab_message_handler.cc`، داخل `#if`):
/// `pref_data.Set("showBraveTalk", ...)` و
/// `pref_data.Set("isBraveTalkDisabledByPolicy", ...)`
/// بترتيب الأصل.
pub const TALK_NTP_PREF_DATA_KEYS: [&str; 2] = ["showBraveTalk", "isBraveTalkDisabledByPolicy"];

/// رابط الخصوصية في ويدجت Talk القديم والجديد حرفيًا
/// (`components/brave_new_tab_ui/components/default/
/// braveTalk/index.tsx` و`browser/resources/
/// brave_new_tab_page_refresh/components/widgets/
/// talk_widget.tsx`).
pub const TALK_PRIVACY_URL: &str = "https://brave.com/privacy/browser/#brave-talk-learn";

/// اسم تبويب ويدجت Talk في NTP الجديد
/// (`widget_stack.tsx`: `TabName` فيه `'talk'`).
pub const TALK_WIDGET_TAB_NAME: &str = "talk";

/// مفتاح ويدجت Talk في مكدس NTP القديم وربطه بحقل الحالة
/// (`components/brave_new_tab_ui/reducers/
/// stack_widget_reducer.ts`: `'braveTalk': 'showBraveTalk'`؛
/// ونوع `StackWidget` في `components/definitions/
/// newTab.d.ts`).
pub const TALK_STACK_WIDGET_KEY: &str = "braveTalk";
pub const TALK_STACK_WIDGET_STATE_KEY: &str = "showBraveTalk";

/// قيم حالة NTP القديم الافتراضية لTalk
/// (`components/brave_new_tab_ui/storage/
/// new_tab_storage.ts` `defaultState` بترتيب الأصل:
/// `showBraveTalk` ثم `isBraveTalkDisabledByPolicy` ثم
/// `braveTalkSupported`، كلها `false` قبل وصول البيانات).
pub const SHOW_BRAVE_TALK_DEFAULT_STATE: bool = false;
pub const IS_BRAVE_TALK_DISABLED_BY_POLICY_DEFAULT_STATE: bool = false;
pub const BRAVE_TALK_SUPPORTED_DEFAULT_STATE: bool = false;

/// قيم حالة NTP الجديد الافتراضية لTalk
/// (`browser/resources/brave_new_tab_page_refresh/state/
/// new_tab_store.ts` `defaultNewTabStore`:
/// `showTalkWidget: false` و`talkFeatureEnabled: false`).
pub const SHOW_TALK_WIDGET_DEFAULT_STATE: bool = false;
pub const TALK_FEATURE_ENABLED_DEFAULT_STATE: bool = false;

/// إظهار مفتاح تبديل ويدجت Talk في لوحة إعدادات NTP الجديد
/// (`browser/resources/brave_new_tab_page_refresh/
/// components/settings/widgets_panel.tsx`):
/// `{talkFeatureEnabled && (<Toggle .../>)}` — بلا شرط
/// إضافي.
pub const fn should_show_talk_widget_toggle(talk_feature_enabled: bool) -> bool {
    talk_feature_enabled
}

/// بوابة متجر NTP الجديد لعمليات Talk الثلاث
/// (`browser/resources/brave_new_tab_page_refresh/state/
/// browser_new_tab_store.ts`): قراءة `getShowTalkWidget`
/// وكتابة `setShowTalkWidget` وتسجيل مستمع
/// `onTalkStateUpdated` كلها بشرط
/// `talkFeatureEnabled && '<method>' in handler`
/// (الطريقة مولّدة شرطيًا بالbuildflag في mojom).
pub const fn talk_store_handler_gate(talk_feature_enabled: bool, method_in_handler: bool) -> bool {
    talk_feature_enabled && method_in_handler
}

/// بيانات زر Talk في صفحة Brave Origin
/// (`browser/resources/settings/brave_origin_page/
/// brave_origin_page.html.ts` داخل
/// `<if expr="enable_brave_talk">`): المعرف و`inverted`
/// والأيقونة؛ `policy-key` هو
/// [`K_BRAVE_TALK_DISABLED_POLICY_KEY`] نفسه.
pub const BRAVE_ORIGIN_TALK_TOGGLE_ID: &str = "toggleTalkButton";
pub const BRAVE_ORIGIN_TALK_TOGGLE_INVERTED: bool = true;
pub const TALK_ICON_NAME: &str = "product-brave-talk";

/// `SidebarItem::PanelType` بقيم الأصل وترتيبه
/// (`components/sidebar/browser/sidebar_item.h`): النوع
/// الكامل ملك ترجمة Sidebar؛ هنا لأن نوع لوحة Talk قرار
/// Talk. عنصر Talk يُنشأ بـ`kWebPanel`
/// (`SidebarService::MakeBuiltInItem`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarPanelType {
    None,
    SidePanel,
    WebPanel,
}

pub const TALK_PANEL_TYPE: SidebarPanelType = SidebarPanelType::WebPanel;

/// `SidebarItem::is_web_panel_type()` لعنصر Talk:
/// `panel_type == kWebPanel &&
/// FeatureList::IsEnabled(features::kSidebarWebPanel)` —
/// والميزة مدخل لأن قيمتها ملك Sidebar/Chromium. حين
/// الميزة مطفأة يفتح Talk في تبويب
/// (`sidebar_service_unittest.cc:
/// BraveTalkPanelTypeTest` بفرعيه).
pub const fn talk_is_web_panel_type(sidebar_web_panel_feature_enabled: bool) -> bool {
    sidebar_web_panel_feature_enabled
}

/// `SidebarItem::opens_in_panel()` لعنصر Talk:
/// `is_side_panel_type() || is_web_panel_type()` والأول
/// `false` دائمًا لTalk.
pub const fn talk_opens_in_panel(sidebar_web_panel_feature_enabled: bool) -> bool {
    talk_is_web_panel_type(sidebar_web_panel_feature_enabled)
}

/// شرط الأيقونة الملوّنة لعنصر Talk في شريط sidebar
/// (`browser/ui/views/sidebar/
/// sidebar_items_contents_view.cc` داخل `#if
/// BUILDFLAG(ENABLE_BRAVE_TALK)`): إن لم يفتح العنصر في
/// لوحة وكان نوعه Talk تُحدَّث حالته بحسب وجود تبويب Talk
/// مفتوح. هنا شريحة Talk من الشرط فقط.
pub const fn talk_item_uses_opened_tab_icon_state(sidebar_web_panel_feature_enabled: bool) -> bool {
    !talk_opens_in_panel(sidebar_web_panel_feature_enabled)
}

/// موضع Talk في ترتيب العرض الافتراضي للعناصر المدمجة
/// (`browser/ui/sidebar/sidebar_service_factory.h`
/// `kDefaultBuiltInItemTypes`): بعد `kChatUI` إن كان AI
/// Chat مدمجًا، وقبل `kWallet` و`kBookmarks` و
/// `kReadingList` و`kPlaylist` و`kBraveNews`. الدالة
/// تفترض Talk مدمجًا (الحالة داخل `#if` في الأصل).
pub const fn talk_default_built_in_item_index(enable_ai_chat: bool) -> usize {
    if enable_ai_chat {
        1
    } else {
        0
    }
}

/// حالة Talk في `SidePanelIdFromSideBarItemType`
/// (`browser/ui/sidebar/sidebar_utils.cc`): `case
/// BuiltInItemType::kBraveTalk: break;` تسقط إلى
/// `NOTREACHED() << "Asked for a panel Id from a sidebar
/// item which could not have a panel Id."` لأن Talk لوحة
/// ويب لا لوحة جانبية؛ طلب معرّف لوحة جانبية له مستحيل
/// في الاستعمال الصحيح (المستدعي يسأل فقط عن عناصر
/// اللوحة الجانبية)، فيُحفظ الإيقاف الفوري كما الأصل
/// (بند 19) ولا يُستبدل بقيمة افتراضية.
pub fn talk_side_panel_entry_id() -> ! {
    panic!("Asked for a panel Id from a sidebar item which could not have a panel Id.")
}

/// شريحة Talk من ترحيل «إخفاء كل الويدجت»
/// (`NewTabPageInitializer::MigrateProfilePrefs` في
/// `new_tab_page_initializer.cc`): إن كان
/// `kNewTabPageHideAllWidgets` مضبوطًا يُضبط
/// `kNewTabPageShowBraveTalk` على `false` (داخل `#if`).
/// بقية الترحيل (Rewards/VPN/مسح المفتاح) ملك NTP.
pub fn migrate_hide_all_widgets_talk(
    prefs: &mut impl PrefService,
    enable_brave_talk: bool,
    hide_all_widgets: bool,
) {
    if hide_all_widgets && enable_brave_talk {
        prefs.set_boolean(K_NEW_TAB_PAGE_SHOW_BRAVE_TALK, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pref_names::K_DISABLED_BY_POLICY_DEFAULT;
    use std::collections::HashMap;

    /// بديل اختبار لـ`TestingPrefServiceSyncable` في الأصل:
    /// قيمة افتراضية مسجلة + قيمة مدارة (managed) فوقها.
    /// سلوك PrefService الكامل ملك طبقة Chromium؛ هنا ما
    /// يحتاجه اختبار السياسة الأصلي فقط.
    #[derive(Default)]
    struct TestingPrefServiceSyncable {
        defaults: HashMap<&'static str, bool>,
        managed: HashMap<&'static str, bool>,
        user: HashMap<&'static str, bool>,
    }

    impl TestingPrefServiceSyncable {
        fn register_boolean_pref(&mut self, path: &'static str, default_value: bool) {
            self.defaults.insert(path, default_value);
        }

        fn set_managed_pref(&mut self, path: &'static str, value: bool) {
            self.managed.insert(path, value);
        }
    }

    impl PrefService for TestingPrefServiceSyncable {
        fn get_boolean(&self, path: &str) -> bool {
            if let Some(value) = self.managed.get(path) {
                return *value;
            }
            if let Some(value) = self.user.get(path) {
                return *value;
            }
            *self.defaults.get(path).expect("pref must be registered")
        }

        fn set_boolean(&mut self, path: &str, value: bool) {
            let path: &'static str = match path {
                p if p == K_NEW_TAB_PAGE_SHOW_BRAVE_TALK => K_NEW_TAB_PAGE_SHOW_BRAVE_TALK,
                p if p == K_DISABLED_BY_POLICY => K_DISABLED_BY_POLICY,
                _ => panic!("unexpected pref path in test service"),
            };
            self.user.insert(path, value);
        }

        fn is_managed_preference(&self, path: &str) -> bool {
            self.managed.contains_key(path)
        }

        fn find_preference(&self, path: &str) -> bool {
            self.defaults.contains_key(path)
        }
    }

    fn policy_test_service() -> TestingPrefServiceSyncable {
        // منشئ BraveTalkPolicyTest في الأصل: تسجيل pref
        // السياسة بافتراضي false.
        let mut service = TestingPrefServiceSyncable::default();
        service.register_boolean_pref(K_DISABLED_BY_POLICY, K_DISABLED_BY_POLICY_DEFAULT);
        service
    }

    /// مقابل `BraveTalkPolicyTest.PolicyDisablesBraveTalk`
    /// (`browser/policy/brave_talk_policy_unittest.cc`).
    #[test]
    fn policy_disables_brave_talk() {
        let mut service = policy_test_service();
        assert!(!service.get_boolean(K_DISABLED_BY_POLICY));
        assert!(!service.is_managed_preference(K_DISABLED_BY_POLICY));

        service.set_managed_pref(K_DISABLED_BY_POLICY, true);

        assert!(service.find_preference(K_DISABLED_BY_POLICY));
        assert!(service.is_managed_preference(K_DISABLED_BY_POLICY));
        assert!(service.get_boolean(K_DISABLED_BY_POLICY));
    }

    /// مقابل `BraveTalkPolicyTest.PolicyEnablesBraveTalk`.
    #[test]
    fn policy_enables_brave_talk() {
        let mut service = policy_test_service();
        service.set_managed_pref(K_DISABLED_BY_POLICY, false);

        assert!(service.find_preference(K_DISABLED_BY_POLICY));
        assert!(service.is_managed_preference(K_DISABLED_BY_POLICY));
        assert!(!service.get_boolean(K_DISABLED_BY_POLICY));
    }

    /// مقابل `BraveTalkPolicyTest.PolicyChangesAreReflected`.
    #[test]
    fn policy_changes_are_reflected() {
        let mut service = policy_test_service();
        service.set_managed_pref(K_DISABLED_BY_POLICY, false);
        assert!(!service.get_boolean(K_DISABLED_BY_POLICY));
        assert!(service.is_managed_preference(K_DISABLED_BY_POLICY));

        service.set_managed_pref(K_DISABLED_BY_POLICY, true);
        assert!(service.get_boolean(K_DISABLED_BY_POLICY));
        assert!(service.is_managed_preference(K_DISABLED_BY_POLICY));
    }

    /// مقابل `BraveTalkPolicyTest.DefaultValueWhenNotManaged`.
    #[test]
    fn default_value_when_not_managed() {
        let service = policy_test_service();
        assert!(!service.get_boolean(K_DISABLED_BY_POLICY));
        assert!(!service.is_managed_preference(K_DISABLED_BY_POLICY));
    }

    /// شريحة Talk من `AcceleratorServiceUnitTest.
    /// PolicyFiltering` (`browser/ui/commands/
    /// accelerator_service_unittest.cc`): معطّل ← مفعّل
    /// بالسياسة ← معطّل. فرع غير المدمج في الأصل للTalk
    /// بلا اختبار مقابل (الاختبار داخل `#if`)؛ نختبره من
    /// عندنا لأن فرع `#else` صريح في الكود.
    #[test]
    fn show_brave_talk_command_policy_filtering() {
        assert!(!is_show_brave_talk_command_disabled_by_policy(true, false));
        assert!(is_show_brave_talk_command_disabled_by_policy(true, true));
        assert!(!is_show_brave_talk_command_disabled_by_policy(true, false));
        assert!(is_show_brave_talk_command_disabled_by_policy(false, false));
        assert!(is_show_brave_talk_command_disabled_by_policy(false, true));
    }

    /// لا اختبار أصلي مباشر لقراري Sidebar/الأمر؛ جدول
    /// الحقيقة من الكود الأصلي حرفيًا.
    #[test]
    fn sidebar_and_command_availability_follow_policy_pref() {
        let mut service = policy_test_service();
        assert!(is_talk_built_in_item_available(&service));
        assert!(is_show_brave_talk_command_enabled(&service));
        service.set_managed_pref(K_DISABLED_BY_POLICY, true);
        assert!(!is_talk_built_in_item_available(&service));
        assert!(!is_show_brave_talk_command_enabled(&service));
    }

    /// مقابل حالات Talk في `SidebarUtilTest.
    /// ConvertURLToBuiltInItemURLTest`
    /// (`browser/ui/sidebar/sidebar_unittest.cc`)؛ استخراج
    /// host من GURL حد Chromium فيُمرَّر جاهزًا، وحالة عدم
    /// التحويل من الاختبار نفسه (`https://www.brave.com/`).
    #[test]
    fn convert_url_to_built_in_item_url_talk_cases() {
        assert_eq!(
            convert_talk_url_to_built_in_item_url(true, "https://talk.brave.com", "talk.brave.com"),
            K_BRAVE_TALK_URL
        );
        assert_eq!(
            convert_talk_url_to_built_in_item_url(
                true,
                "https://talk.brave.com/1Ar1vHfLBWX2sAdi",
                "talk.brave.com"
            ),
            K_BRAVE_TALK_URL
        );
        assert_eq!(
            convert_talk_url_to_built_in_item_url(true, "https://www.brave.com/", "www.brave.com"),
            "https://www.brave.com/"
        );
        // غير مدمج: المقطع مستبعد في الأصل فلا تحويل.
        assert_eq!(
            convert_talk_url_to_built_in_item_url(
                false,
                "https://talk.brave.com",
                "talk.brave.com"
            ),
            "https://talk.brave.com"
        );
    }

    /// لا اختبارات أصلية لقرارات NTP هذه؛ جداول الحقيقة
    /// الكاملة من التعبيرات الأصلية حرفيًا.
    #[test]
    fn ntp_talk_decisions_truth_tables() {
        for supported in [false, true] {
            for show in [false, true] {
                for disabled in [false, true] {
                    assert_eq!(
                        should_display_talk_widget(supported, show, disabled),
                        supported && show && !disabled
                    );
                    assert_eq!(
                        should_show_talk_settings_card(supported, disabled),
                        supported && !disabled
                    );
                }
            }
        }
        for enabled in [false, true] {
            for show in [false, true] {
                assert_eq!(
                    should_display_talk_widget_refresh(enabled, show),
                    enabled && show
                );
            }
        }
        assert!(talk_feature_enabled(true, false));
        assert!(!talk_feature_enabled(true, true));
        assert!(!talk_feature_enabled(false, false));
        assert!(!talk_feature_enabled(false, true));
    }

    #[test]
    fn constants_and_entries_match_originals() {
        assert_eq!(K_BRAVE_TALK_URL, "https://talk.brave.com/widget");
        assert_eq!(K_BRAVE_TALK_HOST, "talk.brave.com");
        assert_eq!(K_BRAVE_TALK_BUILT_IN_ITEM_TYPE_VALUE, 1);
        assert_eq!(IDC_SHOW_BRAVE_TALK, 56049);
        assert_eq!(show_brave_talk_url(), K_BRAVE_TALK_URL);
        assert_eq!(
            BRAVE_TALK_POLICY_MAP_ENTRY,
            (
                "BraveTalkDisabled",
                "brave.talk.disabled_by_policy",
                PolicyValueType::Boolean
            )
        );
        assert_eq!(
            BRAVE_TALK_SETTINGS_ALLOWLIST_ENTRY,
            (
                "brave.new_tab_page.show_together",
                SettingsPrefType::Boolean
            )
        );
        assert_eq!(
            BRAVE_TALK_ORIGIN_PREF_ENTRY,
            (
                "brave.talk.disabled_by_policy",
                BraveOriginPrefMetadata {
                    origin_default_value: true,
                    user_settable: false,
                }
            )
        );
        assert_eq!(
            TALK_NTP_PREF_DATA_KEYS,
            ["showBraveTalk", "isBraveTalkDisabledByPolicy"]
        );
        assert_eq!(
            talk_settings_key_to_pref(true, "showBraveTalk"),
            Some("brave.new_tab_page.show_together")
        );
        assert_eq!(talk_settings_key_to_pref(false, "showBraveTalk"), None);
        assert_eq!(talk_settings_key_to_pref(true, "showRewards"), None);
    }

    /// R4-TALK-01: حالة Talk في `SidePanelIdFromSideBarItemType`
    /// تسقط إلى NOTREACHED في الأصل؛ الإيقاف الفوري محفوظ
    /// (بند 19) وسببه موثق في الدالة.
    #[test]
    #[should_panic(
        expected = "Asked for a panel Id from a sidebar item which could not have a panel Id."
    )]
    fn talk_side_panel_entry_id_is_notreached() {
        talk_side_panel_entry_id();
    }

    /// R4-TALK-04/05/06/07: ثوابت وقرارات فاتت الموجة
    /// السابعة، بقيم الأصل حرفيًا.
    #[test]
    fn review4_missed_slices_match_originals() {
        assert_eq!(
            TALK_PRIVACY_URL,
            "https://brave.com/privacy/browser/#brave-talk-learn"
        );
        assert_eq!(TALK_WIDGET_TAB_NAME, "talk");
        assert_eq!(TALK_STACK_WIDGET_KEY, "braveTalk");
        assert_eq!(TALK_STACK_WIDGET_STATE_KEY, "showBraveTalk");
        const { assert!(!SHOW_BRAVE_TALK_DEFAULT_STATE) };
        const { assert!(!IS_BRAVE_TALK_DISABLED_BY_POLICY_DEFAULT_STATE) };
        const { assert!(!BRAVE_TALK_SUPPORTED_DEFAULT_STATE) };
        const { assert!(!SHOW_TALK_WIDGET_DEFAULT_STATE) };
        const { assert!(!TALK_FEATURE_ENABLED_DEFAULT_STATE) };
        assert!(should_show_talk_widget_toggle(true));
        assert!(!should_show_talk_widget_toggle(false));
        for enabled in [false, true] {
            for present in [false, true] {
                assert_eq!(
                    talk_store_handler_gate(enabled, present),
                    enabled && present
                );
            }
        }
        assert_eq!(BRAVE_ORIGIN_TALK_TOGGLE_ID, "toggleTalkButton");
        const { assert!(BRAVE_ORIGIN_TALK_TOGGLE_INVERTED) };
        assert_eq!(TALK_ICON_NAME, "product-brave-talk");
        assert_eq!(TALK_PANEL_TYPE, SidebarPanelType::WebPanel);
        // BraveTalkPanelTypeTest بفرعيه: الميزة مطفأة ← تبويب،
        // مفعّلة ← لوحة ويب.
        assert!(!talk_is_web_panel_type(false));
        assert!(!talk_opens_in_panel(false));
        assert!(talk_item_uses_opened_tab_icon_state(false));
        assert!(talk_is_web_panel_type(true));
        assert!(talk_opens_in_panel(true));
        assert!(!talk_item_uses_opened_tab_icon_state(true));
        assert_eq!(talk_default_built_in_item_index(true), 1);
        assert_eq!(talk_default_built_in_item_index(false), 0);
    }

    #[test]
    fn migrate_hide_all_widgets_talk_slice() {
        let mut service = TestingPrefServiceSyncable::default();
        service.register_boolean_pref(K_NEW_TAB_PAGE_SHOW_BRAVE_TALK, true);

        // hide-all غير مضبوط: لا لمس.
        migrate_hide_all_widgets_talk(&mut service, true, false);
        assert!(service.get_boolean(K_NEW_TAB_PAGE_SHOW_BRAVE_TALK));

        // مضبوط ومدمج: يُخفى Talk.
        migrate_hide_all_widgets_talk(&mut service, true, true);
        assert!(!service.get_boolean(K_NEW_TAB_PAGE_SHOW_BRAVE_TALK));

        // مضبوط وغير مدمج: المقطع مستبعد في الأصل.
        service.set_boolean(K_NEW_TAB_PAGE_SHOW_BRAVE_TALK, true);
        migrate_hide_all_widgets_talk(&mut service, false, true);
        assert!(service.get_boolean(K_NEW_TAB_PAGE_SHOW_BRAVE_TALK));
    }
}

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
