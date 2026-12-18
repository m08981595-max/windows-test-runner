/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات ترويج Brave Search في الـomnibox — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/omnibox/browser/promotion_utils.h`
//! - `components/omnibox/browser/promotion_utils.cc`
//! - `ConversionType` من التبعية
//!   `components/brave_search_conversion/types.h` (حقوق
//!   2022) بقيمه وترتيبه، لأن هذا الملف يقرأه ويكتبه.
//! - انعكاس حالة `AutocompleteResultTest` من
//!   `components/omnibox/browser/promotion_unittest.cc`
//!   بنفس البيانات والترتيب؛ بقية الاختبار (وحدة تحكم
//!   الإكمال التلقائي والمزودات) حدود Chromium أدناه.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `AutocompleteMatch` و`AutocompleteResult` و
//!   `omnibox::AutocompleteMatchType` (Chromium
//!   `components/omnibox/browser/`، ليست في اللقطة):
//!   أنواع رمزية بقدر ما يقرأه هذا الملف ([`AutocompleteMatch`]
//!   بنوعه وخريطة معلوماته الإضافية، و[`AutocompleteResult`]
//!   بقائمته وعمليتي `EraseMatchesWhere` بمعنى اسمها و
//!   `MoveMatchToBeLast` بتعريفها في
//!   `chromium_src/components/omnibox/browser/autocomplete_result.h`
//!   (أول محققة فقط)؛ بقية تنفيذ Chromium الداخلي عند حد
//!   الربط).
//!   قيم `AutocompleteMatchType` الرقمية عند حد الربط
//!   والمحفوظ رمزا المستعملين هنا.
//! - `GetAdditionalInfoForDebugging`/`RecordAdditionalInfo`
//!   على المطابقة: خريطة نصية في النوع الرمزي؛ مفتاح
//!   الخاصية وقيمة النوع العددية حرفيًا كما في الأصل.
//! - `base::StringToInt` (Chromium): تحليل `i32` صارم
//!   هنا؛ فروق دقيقة (علامة `+`، مسافات) عند حد الربط،
//!   والفرعان في الأصل (فراغ/فشل تحليل ← `kNone`) محفوظان.
//! - `GetPromoURL` من `brave_search_conversion/utils.h`
//!   لا يستدعيه هذا الملف (يستورده فقط) فلم يُنقل؛ يترجم
//!   مع مكوّنه.
//!
//! ## بند 19 — CHECK وDCHECK
//! - `CHECK(type >= kBannerTypeB && type <= kDDGBannerTypeD)`
//!   في `GetConversionTypeFromMatch`: القيمة المكتوبة في
//!   المطابقة كتبها `SetConversionTypeToMatch` بنوع صالح
//!   من التعداد، فخروجها عن النطاق مستحيل في الاستعمال
//!   الصحيح واستبداله بـ`kNone` تغيير للسلوك. محفوظ
//!   إيقافًا فوريًا `panic!` باختبار `should_panic`، ولا
//!   يمتد للفراغ أو فشل التحليل (خطآن عاديان يرجعان
//!   `kNone` كما الأصل).
//! - `DCHECK(result)` في `SortBraveSearchPromotionMatch`
//!   فحص عدم فراغ مؤشر؛ المرجع هنا غير فارغ بالنوع فلا
//!   فرع يقابله.

use std::collections::HashMap;

/// يقابل `brave_search_conversion::ConversionType` من
/// `components/brave_search_conversion/types.h` بقيمه
/// وترتيبه وتعليقات إهماله حرفيًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum ConversionType {
    /// `kNone = 0`.
    None = 0,
    /// `kButton` — deprecated.
    Button = 1,
    /// `kNTP`.
    Ntp = 2,
    /// `kBannerTypeA` — deprecated.
    BannerTypeA = 3,
    /// `kBannerTypeB`.
    BannerTypeB = 4,
    /// `kBannerTypeC`.
    BannerTypeC = 5,
    /// `kBannerTypeD`.
    BannerTypeD = 6,
    /// `kDDGBannerTypeC`.
    DdgBannerTypeC = 7,
    /// `kDDGBannerTypeD`.
    DdgBannerTypeD = 8,
}

impl ConversionType {
    /// القيمة العددية كما في تعداد الأصل
    /// (`static_cast<int>(type)`).
    pub const fn as_int(self) -> i32 {
        self as i32
    }

    /// يقابل `static_cast<ConversionType>(type_int)` بقدر
    /// القيم المعرفة في التعداد؛ ما خارجها لا يقابله نوع
    /// هنا ويعالجه فرع `CHECK` في المستدعي.
    pub const fn from_int(type_int: i32) -> Option<Self> {
        match type_int {
            0 => Some(Self::None),
            1 => Some(Self::Button),
            2 => Some(Self::Ntp),
            3 => Some(Self::BannerTypeA),
            4 => Some(Self::BannerTypeB),
            5 => Some(Self::BannerTypeC),
            6 => Some(Self::BannerTypeD),
            7 => Some(Self::DdgBannerTypeC),
            8 => Some(Self::DdgBannerTypeD),
            _ => None,
        }
    }
}

/// يقابل `omnibox::AutocompleteMatchType` (Chromium)
/// رمزيًا بقدر الرمزين المستعملين في هذا الملف واختباره؛
/// القيم الرقمية وبقية الأنواع عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutocompleteMatchType {
    /// `kSearchWhatYouTyped`: The input is a search query (with the
    /// default engine).
    SearchWhatYouTyped,
    /// `kNavsuggest`.
    Navsuggest,
    /// أي نوع آخر برمز الأصل كما هو عند حد الربط.
    Other(&'static str),
}

/// يقابل `AutocompleteMatch` (Chromium) بقدر ما يقرأه هذا
/// الملف: `type` وخريطة المعلومات الإضافية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutocompleteMatch {
    /// `type`.
    pub match_type: AutocompleteMatchType,
    /// معلومات `RecordAdditionalInfo`/
    /// `GetAdditionalInfoForDebugging` بمفاتيحها وقيمها
    /// النصية كما في الأصل.
    pub additional_info: HashMap<String, String>,
}

impl AutocompleteMatch {
    /// مطابقة بنوع وبلا معلومات إضافية، كما في بناء
    /// اختبار الأصل.
    pub fn new(match_type: AutocompleteMatchType) -> Self {
        Self {
            match_type,
            additional_info: HashMap::new(),
        }
    }

    /// يقابل `GetAdditionalInfoForDebugging(key)`: فارغ إن
    /// غاب المفتاح كما يفترض فرع الأصل.
    pub fn get_additional_info_for_debugging(&self, key: &str) -> String {
        self.additional_info.get(key).cloned().unwrap_or_default()
    }

    /// يقابل `RecordAdditionalInfo(key, int_value)`: القيمة
    /// العددية تُحفظ نصيًا كما يقرأها
    /// `GetConversionTypeFromMatch` بـ`StringToInt`.
    pub fn record_additional_info(&mut self, key: &str, value: i32) {
        self.additional_info
            .insert(key.to_string(), value.to_string());
    }
}

/// يقابل `AutocompleteResult` (Chromium) بقدر ما يستعمله
/// هذا الملف: قائمة المطابقات وعمليتاه.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutocompleteResult {
    matches: Vec<AutocompleteMatch>,
}

impl AutocompleteResult {
    /// يقابل `AppendMatches(matches)` في اختبار الأصل.
    pub fn append_matches(&mut self, matches: Vec<AutocompleteMatch>) {
        self.matches.extend(matches);
    }

    /// يقابل `Reset()` في اختبار الأصل.
    pub fn reset(&mut self) {
        self.matches.clear();
    }

    /// يقابل `size()`.
    pub fn size(&self) -> usize {
        self.matches.len()
    }

    /// يقابل `match_at(index)`؛ `None` خارج النطاق بدل فك
    /// مؤشر في الأصل.
    pub fn match_at(&self, index: usize) -> Option<&AutocompleteMatch> {
        self.matches.get(index)
    }

    /// يقابل `begin()->type` بقدر ما يقرأه هذا الملف.
    pub fn first_match_type(&self) -> Option<AutocompleteMatchType> {
        self.matches.first().map(|m| m.match_type)
    }

    /// تعيين نوع أول مطابقة كما في اختبار الأصل
    /// (`result.begin()->type = ...`).
    pub fn set_first_match_type(&mut self, match_type: AutocompleteMatchType) {
        if let Some(first) = self.matches.first_mut() {
            first.match_type = match_type;
        }
    }

    /// تكرار المطابقات كما في اختبار الأصل.
    pub fn iter(&self) -> impl Iterator<Item = &AutocompleteMatch> {
        self.matches.iter()
    }

    /// يقابل `EraseMatchesWhere(predicate)` بمعنى اسمها:
    /// حذف كل مطابقة يحققها الشرط مع حفظ ترتيب الباقي؛
    /// تنفيذ Chromium الداخلي عند حد الربط.
    pub fn erase_matches_where(&mut self, predicate: fn(&AutocompleteMatch) -> bool) {
        self.matches.retain(|m| !predicate(m));
    }

    /// يقابل `MoveMatchToBeLast(predicate)` بتعريفها في
    /// `chromium_src/components/omnibox/browser/autocomplete_result.h`:
    /// أول مطابقة محققة للشرط فقط تُنقل إلى الأخير
    /// (`find_if` ثم `rotate`)، لا كل المحققات.
    pub fn move_match_to_be_last(&mut self, predicate: fn(&AutocompleteMatch) -> bool) {
        if let Some(index) = self.matches.iter().position(predicate) {
            let moved = self.matches.remove(index);
            self.matches.push(moved);
        }
    }
}

/// يقابل `kBraveSearchPromotionTypeProperty` في namespace
/// مجهول حرفيًا.
pub(crate) const K_BRAVE_SEARCH_PROMOTION_TYPE_PROPERTY: &str =
    "brave_search_promotion_type_property";

/// Exposed for testing.
///
/// يقابل `SortBraveSearchPromotionMatch(result)` بفروع
/// الأصل وتعليقاتها: لا شيء إن فرغت النتيجة، وحذف مطابقة
/// الترويج إن لم تكن أول مطابقة بحثًا بما كُتب، وإلا نقل
/// مطابقة البانر إلى الأخير. `DCHECK(result)` بلا مقابل
/// لأن المرجع غير فارغ بالنوع (انظر رأس الملف).
pub fn sort_brave_search_promotion_match(result: &mut AutocompleteResult) {
    // DCHECK(result) في الأصل: مرجع غير فارغ بالنوع هنا.

    if result.size() == 0 {
        return;
    }

    // If first match is not from search query with default provider,
    // it means there are better matches from other providers.
    // In this case, remove the promotion match from |result|.
    // NOTE: kSearchWhatYouTyped : The input is a search query (with the
    // default engine).
    if result.first_match_type() != Some(AutocompleteMatchType::SearchWhatYouTyped) {
        result.erase_matches_where(is_brave_search_promotion_match);
        return;
    }

    // Put banner type match at last.
    result.move_match_to_be_last(is_brave_search_promotion_match);
}

/// True when |match| is the brave search conversion promotion match for |input|.
///
/// يقابل `IsBraveSearchPromotionMatch(match)`.
pub fn is_brave_search_promotion_match(match_: &AutocompleteMatch) -> bool {
    get_conversion_type_from_match(match_) != ConversionType::None
}

/// يقابل `GetConversionTypeFromMatch(match)` بفروع الأصل:
/// فراغ أو فشل تحليل يرجع `kNone` (خطآن عاديان)، وخروج
/// عن نطاق البانر `CHECK` إيقاف فوري (بند 19، انظر رأس
/// الملف).
pub fn get_conversion_type_from_match(match_: &AutocompleteMatch) -> ConversionType {
    // TODO: `GetAdditionalInfoForDebugging()` shouldn't be used for non-debugging
    // purposes.
    let type_string =
        match_.get_additional_info_for_debugging(K_BRAVE_SEARCH_PROMOTION_TYPE_PROPERTY);
    // |match| doesn't have type info.
    if type_string.is_empty() {
        return ConversionType::None;
    }
    let Ok(type_int) = type_string.parse::<i32>() else {
        return ConversionType::None;
    };
    // CHECK((type >= ConversionType::kBannerTypeB &&
    //        type <= ConversionType::kDDGBannerTypeD)) في الأصل:
    // إيقاف فوري كما الأصل (بند 19)؛ القيمة كتبها
    // SetConversionTypeToMatch بنوع صالح فخروجها عن النطاق
    // مستحيل في الاستعمال الصحيح.
    let type_ = ConversionType::from_int(type_int)
        .filter(|t| *t >= ConversionType::BannerTypeB && *t <= ConversionType::DdgBannerTypeD);
    match type_ {
        Some(type_) => type_,
        None => panic!(
            "CHECK failed: type >= ConversionType::kBannerTypeB && type <= ConversionType::kDDGBannerTypeD"
        ),
    }
}

/// يقابل `SetConversionTypeToMatch(type, match)`.
pub fn set_conversion_type_to_match(type_: ConversionType, match_: &mut AutocompleteMatch) {
    match_.record_additional_info(K_BRAVE_SEARCH_PROMOTION_TYPE_PROPERTY, type_.as_int());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// يقابل `CreateTestMatches()` في اختبار الأصل بنفس
    /// البيانات والترتيب: أول مطابقة بحث بما كُتب ثم ثلاث
    /// `kNavsuggest`.
    fn create_test_matches() -> Vec<AutocompleteMatch> {
        // Make first item is search query with default provider.
        let mut matches = Vec::new();
        let mut match_ = AutocompleteMatch::new(AutocompleteMatchType::SearchWhatYouTyped);
        matches.push(match_.clone());
        match_.match_type = AutocompleteMatchType::Navsuggest;
        matches.push(match_.clone());
        matches.push(match_.clone());
        matches.push(match_);
        matches
    }

    /// انعكاس `OmniboxPromotionTest.AutocompleteResultTest`
    /// بنفس البيانات والترتيب؛ `destination_url =
    /// GetPromoURL(...)` حد مكوّن آخر لا يقرأه هذا الملف
    /// فلا يقابله شيء هنا.
    #[test]
    fn autocomplete_result_test_mirrors_unittest() {
        let mut result = AutocompleteResult::default();
        let mut matches = create_test_matches();
        // Make 3rd match as banner type promotion and check that promotion is
        // reordered at last.
        set_conversion_type_to_match(ConversionType::BannerTypeB, &mut matches[2]);
        result.append_matches(matches);
        sort_brave_search_promotion_match(&mut result);
        assert!(is_brave_search_promotion_match(
            result.match_at(3).expect("match_at(3)")
        ));

        result.reset();
        let mut matches = create_test_matches();
        set_conversion_type_to_match(ConversionType::BannerTypeB, &mut matches[2]);
        result.append_matches(matches);
        // Make first match is not search query with default provider.
        result.set_first_match_type(AutocompleteMatchType::Navsuggest);
        // Check promotion match is deleted from |result|.
        sort_brave_search_promotion_match(&mut result);
        for match_ in result.iter() {
            assert!(!is_brave_search_promotion_match(match_));
        }
    }

    /// فروع `GetConversionTypeFromMatch` العادية: غياب
    /// المعلومة وفشل التحليل يرجعان `kNone` بلا إيقاف،
    /// وقيم النطاق ترجع كما كُتبت.
    #[test]
    fn conversion_type_ordinary_branches() {
        let match_ = AutocompleteMatch::new(AutocompleteMatchType::Navsuggest);
        assert_eq!(
            get_conversion_type_from_match(&match_),
            ConversionType::None
        );
        assert!(!is_brave_search_promotion_match(&match_));

        let mut match_ = AutocompleteMatch::new(AutocompleteMatchType::Navsuggest);
        match_.additional_info.insert(
            K_BRAVE_SEARCH_PROMOTION_TYPE_PROPERTY.to_string(),
            "x".to_string(),
        );
        assert_eq!(
            get_conversion_type_from_match(&match_),
            ConversionType::None
        );

        for type_ in [
            ConversionType::BannerTypeB,
            ConversionType::BannerTypeC,
            ConversionType::BannerTypeD,
            ConversionType::DdgBannerTypeC,
            ConversionType::DdgBannerTypeD,
        ] {
            let mut match_ = AutocompleteMatch::new(AutocompleteMatchType::Navsuggest);
            set_conversion_type_to_match(type_, &mut match_);
            assert_eq!(get_conversion_type_from_match(&match_), type_);
            assert!(is_brave_search_promotion_match(&match_));
        }

        // تعريف MoveMatchToBeLast في chromium_src ينقل أول
        // مطابقة ترويج فقط: [بحث، B، Navsuggest، C] تصبح
        // [بحث، Navsuggest، C، B] لا [بحث، Navsuggest، B، C].
        let mut result = AutocompleteResult::default();
        let mut matches = create_test_matches();
        set_conversion_type_to_match(ConversionType::BannerTypeB, &mut matches[1]);
        set_conversion_type_to_match(ConversionType::BannerTypeC, &mut matches[3]);
        result.append_matches(matches);
        sort_brave_search_promotion_match(&mut result);
        assert_eq!(
            get_conversion_type_from_match(result.match_at(2).expect("match_at(2)")),
            ConversionType::BannerTypeC
        );
        assert_eq!(
            get_conversion_type_from_match(result.match_at(3).expect("match_at(3)")),
            ConversionType::BannerTypeB
        );

        // نتيجة فارغة: لا شيء كما في فرع الأصل.
        let mut empty = AutocompleteResult::default();
        sort_brave_search_promotion_match(&mut empty);
        assert_eq!(empty.size(), 0);
    }

    /// بند 19: `CHECK` نطاق النوع إيقاف فوري كما الأصل؛
    /// القيمة خارج النطاق مستحيلة لأن الكاتب يكتب نوعًا
    /// صالحًا من التعداد.
    #[test]
    #[should_panic(expected = "CHECK failed: type >= ConversionType::kBannerTypeB")]
    fn out_of_range_conversion_type_panics_like_check() {
        let mut match_ = AutocompleteMatch::new(AutocompleteMatchType::Navsuggest);
        match_.additional_info.insert(
            K_BRAVE_SEARCH_PROMOTION_TYPE_PROPERTY.to_string(),
            ConversionType::Ntp.as_int().to_string(),
        );
        let _ = get_conversion_type_from_match(&match_);
    }
}
