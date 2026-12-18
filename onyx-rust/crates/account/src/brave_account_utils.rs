/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات Brave Account — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_account/brave_account_utils.h`.
//! الخريطة الوحيدة في الملف بمداخلها الأربعة بترتيب
//! الكتابة وقيمها، وتأكيد اكتمالها وقت الترجمة كما في
//! الأصل.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على المداخل كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::MakeFixedFlatMap` و`base::fixed_flat_map`
//!   (Chromium `base/containers/fixed_flat_map.h`، ليست
//!   في اللقطة): ترتيب تكرار الخريطة في الأصل مرتب
//!   بالمفتاح بعد البناء، وهنا ترتيب الكتابة نفسه لأن
//!   المفاتيح معلنة بترتيب قيمها العددية أصلًا
//!   (0،1،2،3) فالترتيبان متطابقان في هذه الخريطة
//!   تحديدًا. البحث الثنائي الداخلي عند حد الربط؛
//!   [`service_to_string`] `match` مستنفد على `Service`
//!   المغلق بنفس نتيجة كل مدخل. بند 20: الأصل خريطة +
//!   `static_assert` فقط
//!   (`components/brave_account/brave_account_utils.h:17-26`)
//!   والبحث `kServiceToString.at(service)`
//!   (`components/brave_account/flows/get_service_token.cc:34`)،
//!   وسلوك `at` في `fixed_flat_map` خارج اللقطة فلا دليل
//!   `CHECK` يبرر فرع إيقاف؛ الاستنفاد يزيله بنيويًا بدل
//!   اختراعه، وتأكيدا الاكتمال أسفله يبقيان الخريطة
//!   مطابقة لفروع الـ`match`.

use crate::brave_account_mojom::Service;

/// يقابل `kServiceToString`:
/// `base::MakeFixedFlatMap<mojom::Service, std::string_view>`
/// بمداخله الأربعة بترتيب الكتابة.
pub const K_SERVICE_TO_STRING: [(Service, &str); 4] = [
    (Service::KAccounts, "accounts"),
    (Service::KEmailAliases, "email-aliases"),
    (Service::KPremium, "premium"),
    (Service::KSync, "sync"),
];

// static_assert(kServiceToString.size() ==
//                   static_cast<std::size_t>(mojom::Service::kMaxValue) + 1,
//               "kServiceToString must contain all mojom::Service enum values!");
const _: () = assert!(
    K_SERVICE_TO_STRING.len() == Service::K_MAX_VALUE as usize + 1,
    "kServiceToString must contain all mojom::Service enum values!"
);

// تأكيد مراجعة مستقلة (ACCT-17): تأكيد الحجم أعلاه وحده
// لا يثبت الاكتمال (مفتاح مكرر يمر بالحجم نفسه). هذا
// التأكيد وقت الترجمة يثبت أن كل قيمة `Service` موجودة
// في الخريطة مرة واحدة بالضبط، فتطابق الخريطة فروع
// الـ`match` المستنفد في `service_to_string`، ويقابل
// `kServiceToString.at(service)` في الأصل بلا فرع خطأ
// مخترع ولا توسعة إيقاف (بند 20).
const _: () = {
    let mut seen = [false; Service::K_MAX_VALUE as usize + 1];
    let mut i = 0;
    while i < K_SERVICE_TO_STRING.len() {
        let index = K_SERVICE_TO_STRING[i].0 as usize;
        assert!(
            !seen[index],
            "kServiceToString must contain all mojom::Service enum values!"
        );
        seen[index] = true;
        i += 1;
    }
    let mut j = 0;
    while j < seen.len() {
        assert!(
            seen[j],
            "kServiceToString must contain all mojom::Service enum values!"
        );
        j += 1;
    }
};

/// يقابل بحث `kServiceToString.at(service)` في الأصل
/// (`components/brave_account/flows/get_service_token.cc:34`).
/// `match` مستنفد على `Service` المغلق بقيم مداخل
/// [`K_SERVICE_TO_STRING`] نفسها: كل خدمة لها اسم
/// بالبناء، فلا فرع إيقاف ولا خطأ مخترع (بند 20؛ دليله
/// في رأس الملف)، وإضافة معدِّد جديد تكسر الترجمة هنا
/// حتى يُضاف فرعه ومدخله معًا.
pub fn service_to_string(service: Service) -> &'static str {
    match service {
        Service::KAccounts => "accounts",
        Service::KEmailAliases => "email-aliases",
        Service::KPremium => "premium",
        Service::KSync => "sync",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على المداخل الأربعة
    /// بترتيب الكتابة وقيمها.
    #[test]
    fn service_to_string_entries_in_order() {
        assert_eq!(
            K_SERVICE_TO_STRING,
            [
                (Service::KAccounts, "accounts"),
                (Service::KEmailAliases, "email-aliases"),
                (Service::KPremium, "premium"),
                (Service::KSync, "sync"),
            ]
        );
        assert_eq!(service_to_string(Service::KAccounts), "accounts");
        assert_eq!(service_to_string(Service::KEmailAliases), "email-aliases");
        assert_eq!(service_to_string(Service::KPremium), "premium");
        assert_eq!(service_to_string(Service::KSync), "sync");
    }

    /// ACCT-17: كل قيمة `Service` موجودة في الخريطة مرة
    /// واحدة بالضبط (يثبته أيضًا تأكيد وقت الترجمة)، فلا
    /// مفتاح مكرر ولا قيمة غائبة تخالف فروع الـ`match`
    /// المستنفد في `service_to_string` (بند 20).
    #[test]
    fn service_to_string_covers_each_service_exactly_once() {
        for service in [
            Service::KAccounts,
            Service::KEmailAliases,
            Service::KPremium,
            Service::KSync,
        ] {
            assert_eq!(
                K_SERVICE_TO_STRING
                    .iter()
                    .filter(|(key, _)| *key == service)
                    .count(),
                1,
                "{service:?}"
            );
        }
    }
}
