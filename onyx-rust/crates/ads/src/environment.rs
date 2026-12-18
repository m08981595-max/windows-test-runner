// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! بيئة Ads (staging/production) — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/mojom/brave_ads.mojom`
//!   (تعداد `EnvironmentType` وحده من هذا الملف؛ بقية الـmojom
//!   لم تُترجم — عيب مطابقة صريح في `docs/WAVE6-ADS-AR.md`)
//! - `components/brave_ads/core/internal/command_line_switches/command_line_switches_constants.h`
//!   (`kDefaultEnvironmentType`)
//! - `components/brave_ads/core/internal/command_line_switches/environment/environment_command_line_switch_parser_util.{h,cc}`
//!   (`ParseEnvironmentCommandLineSwitch`)
//!
//! اختبار الأصل
//! `environment_command_line_switch_parser_util_unittest.cc`
//! يختبر عبر `GlobalState` وسطر أوامر حقيقي قيم
//! `staging=true/1/false/foobar`/غياب المفتاح؛ تحويل نص
//! المفتاح إلى `RewardsFlags::Environment` نفسه في مكوّن
//! Rewards (`rewards_flags.{h,cc}`، مترجم في crate
//! `onyx-rust-rewards`)، والمترجم هنا هو التحويل اللاحق
//! وحده بفروعه. حالات الاختبار أسفل الملف تعكس جدول الأصل
//! بعد تلك الخطوة، ولا تُنسب للأصل حرفيًا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `brave_rewards::RewardsFlags::ForCurrentProcess()`
//!   (قراءة سطر الأوامر وتخزينه المؤقت): قيمة
//!   `environment` تصل من حد الربط كمدخل؛ لا قراءة سطر
//!   أوامر مخترعة هنا، ولا تبعية على crate الـRewards حتى
//!   لا يُفرض ترتيب بناء لم يقرره المنسق — التعداد المدخل
//!   [`RewardsEnvironment`] مرآة قيم الأصل الضمنية.
//! - `NOTREACHED()` في آخر الأصل (بند 19 في SPEC-AR.md،
//!   قرار عبد الله 20:37): يحتفظ بالإيقاف الفوري كما الأصل
//!   لا قيمة افتراضية آمنة. الفرع مستحيل عبر التعداد المغلق
//!   [`RewardsEnvironment`] لأن قيمه الثلاث كلها مغطاة، ولا
//!   يُوصل إليه إلا بقيمة خام خارج التعداد كما في C++ عند
//!   تحويل قيمة غير صالحة؛ لذلك التحويل الداخلي من القيمة
//!   الخام `parse_environment_underlying` خاص بالوحدة
//!   (ليس واجهة عامة كما في الأصل، حتى لا يصير الإيقاف
//!   الفوري قابلًا للوصول بخطأ عادي من مستدعٍ خارجي —
//!   بند 19: لا توسعة) ويوقف فورًا بنفس رسالة الأصل،
//!   واختباره يؤكد نفس النتيجة. لا توسعة للإيقاف الفوري
//!   لأخطاء التشغيل العادية (غياب البيئة `None`).
//!
//! ```compile_fail
//! use onyx_rust_ads::environment::parse_environment_underlying;
//! ```
//! - شرط `OFFICIAL_BUILD` وقت الترجمة ممثل بوسيط منطقي
//!   حتى يُختبر الفرعان على أي مضيف؛ حد الربط يمرر قيمة
//!   البناء الحقيقية.

/// `mojom::EnvironmentType` بقيم الأصل الصريحة والضمنية:
/// `kStaging = 0` ثم `kProduction` (1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnvironmentType {
    /// `kStaging`
    Staging = 0,
    /// `kProduction`
    Production = 1,
}

/// `brave_rewards::RewardsFlags::Environment` من
/// `components/brave_rewards/core/rewards_flags.h` بقيمه
/// الضمنية وترتيبه (`kDevelopment, kStaging, kProduction`)
/// — مدخل حدّي فقط؛ تعريفه وتحليله في مكوّن Rewards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RewardsEnvironment {
    /// `kDevelopment`
    Development = 0,
    /// `kStaging`
    Staging = 1,
    /// `kProduction`
    Production = 2,
}

/// `kDefaultEnvironmentType`: في البناء الرسمي
/// (`OFFICIAL_BUILD`) الإنتاج، وفي غيره staging، كما في
/// الأصل حرفيًا.
pub const fn default_environment_type(official_build: bool) -> EnvironmentType {
    if official_build {
        EnvironmentType::Production
    } else {
        EnvironmentType::Staging
    }
}

/// `ParseEnvironmentCommandLineSwitch`: غياب بيئة Rewards
/// يعني `nullopt`، و`kDevelopment` و`kStaging` معًا
/// يسقطان إلى staging (تعليق الأصل في `ads_util.cc`:
/// بيئة التطوير أُزيلت من Ads وبقيت في Rewards، وأي بيئة
/// غير إنتاجية ترجع إلى سلوك staging)، و`kProduction`
/// إلى production. ترتيب الفروع كما في الأصل.
pub fn parse_environment_command_line_switch(
    environment: Option<RewardsEnvironment>,
) -> Option<EnvironmentType> {
    let environment = environment?;
    Some(parse_environment_underlying(environment as i32))
}

/// نفس تحويل الأصل من القيمة الخام للتعداد: القيم الثلاث
/// المعروفة كما في فروع الأصل، وأي قيمة أخرى تصل فرع
/// `NOTREACHED()` الأصلي فتوقف فورًا بنفس رسالته
/// (بند 19) — لا قيمة افتراضية آمنة.
fn parse_environment_underlying(environment: i32) -> EnvironmentType {
    match environment {
        value
            if value == RewardsEnvironment::Development as i32
                || value == RewardsEnvironment::Staging as i32 =>
        {
            EnvironmentType::Staging
        }
        value if value == RewardsEnvironment::Production as i32 => EnvironmentType::Production,
        value => panic!("Unexpected value for Environment: {value}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_type_values_match_mojom() {
        assert_eq!(EnvironmentType::Staging as i32, 0);
        assert_eq!(EnvironmentType::Production as i32, 1);
        assert_eq!(RewardsEnvironment::Development as i32, 0);
        assert_eq!(RewardsEnvironment::Staging as i32, 1);
        assert_eq!(RewardsEnvironment::Production as i32, 2);
    }

    #[test]
    fn default_environment_type_official_vs_not() {
        // فرعا `OFFICIAL_BUILD` في الأصل.
        assert_eq!(default_environment_type(true), EnvironmentType::Production);
        assert_eq!(default_environment_type(false), EnvironmentType::Staging);
    }

    #[test]
    fn parse_development_and_staging_fall_back_to_staging() {
        // `staging=true` و`staging=1` في جدول الأصل، وفرع
        // `kDevelopment` المشترك معهما في الأصل.
        assert_eq!(
            parse_environment_command_line_switch(Some(RewardsEnvironment::Development)),
            Some(EnvironmentType::Staging)
        );
        assert_eq!(
            parse_environment_command_line_switch(Some(RewardsEnvironment::Staging)),
            Some(EnvironmentType::Staging)
        );
    }

    #[test]
    fn parse_production_is_production() {
        // `staging=false` و`staging=foobar` في جدول الأصل
        // يصلان هنا `kProduction` بعد تحليل RewardsFlags.
        assert_eq!(
            parse_environment_command_line_switch(Some(RewardsEnvironment::Production)),
            Some(EnvironmentType::Production)
        );
    }
    #[test]
    fn parse_absent_environment_is_none() {
        // غياب المفتاح في جدول اختبار الأصل يبقي الافتراضي؛
        // هنا `None` نفسه قبل تطبيق الافتراضي عند المستدعي.
        assert_eq!(parse_environment_command_line_switch(None), None);
    }

    #[test]
    #[should_panic(expected = "Unexpected value for Environment: 3")]
    fn parse_unknown_underlying_hits_notreached() {
        // بند 19: قيمة خام خارج التعداد تصل فرع NOTREACHED
        // الأصلي وتوقف فورًا بنفس الرسالة، لا افتراضي آمن.
        let _ = parse_environment_underlying(3);
    }
}
