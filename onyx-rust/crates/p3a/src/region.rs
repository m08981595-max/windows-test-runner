/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! معرّفات المنطقة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/p3a/region.h`
//! - `components/p3a/region.cc` (جدول الدول كاملًا
//!   بترتيب كتابة السورس، وجدولا النصوص بترتيبهما)
//! - انعكاس `components/p3a/region_unittest.cc` بحالته
//!   الواحدة وفحوصها السبعة بنفس البيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::MakeFixedFlatMap` (Chromium
//!   `base/containers/fixed_flat_map.h`، ليست في اللقطة)
//!   يرتب داخليًا؛ الجداول هنا محفوظة بترتيب كتابة
//!   السورس للمراجعة ملفًا بملف والبحث عضوية فقط، فلا
//!   يتأثر السلوك بترتيب التخزين الداخلي في الأصل.

/// يقابل `struct RegionIdentifiers` بحقليه وترتيبهما.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionIdentifiers {
    /// يقابل `region`.
    pub region: &'static str,
    /// يقابل `sub_region`.
    pub sub_region: &'static str,
}

const K_OTHER_IDENTIFIER: &str = "other";

/// يقابل `enum class Region` في النطاق المجهول بقيمه
/// وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
enum Region {
    KAsia,
    KEurope,
    KAfrica,
    KOceania,
    KAmericas,
}

/// يقابل `enum class Subregion` في النطاق المجهول بقيمه
/// وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
enum Subregion {
    KSouthernAsia,
    KNorthernEurope,
    KSouthernEurope,
    KNorthernAfrica,
    KSubSaharanAfrica,
    KLatinAmericaAndTheCaribbean,
    KWesternAsia,
    KWesternEurope,
    KEasternEurope,
    KNorthernAmerica,
    KSoutheasternAsia,
    KEasternAsia,
    KOceania,
    KCentralAsia,
}

/// يقابل `kCountryRegions` كاملًا بترتيب كتابة السورس.
const K_COUNTRY_REGIONS: &[(&str, Region, Subregion)] = &[
    ("AD", Region::KEurope, Subregion::KSouthernEurope),
    ("AE", Region::KAsia, Subregion::KWesternAsia),
    ("AF", Region::KAsia, Subregion::KSouthernAsia),
    (
        "AG",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "AI",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("AL", Region::KEurope, Subregion::KSouthernEurope),
    ("AM", Region::KAsia, Subregion::KWesternAsia),
    ("AO", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "AR",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("AS", Region::KOceania, Subregion::KOceania),
    ("AT", Region::KEurope, Subregion::KWesternEurope),
    ("AU", Region::KOceania, Subregion::KOceania),
    (
        "AW",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("AX", Region::KEurope, Subregion::KNorthernEurope),
    ("AZ", Region::KAsia, Subregion::KWesternAsia),
    ("BA", Region::KEurope, Subregion::KSouthernEurope),
    (
        "BB",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("BD", Region::KAsia, Subregion::KSouthernAsia),
    ("BE", Region::KEurope, Subregion::KWesternEurope),
    ("BF", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("BG", Region::KEurope, Subregion::KEasternEurope),
    ("BH", Region::KAsia, Subregion::KWesternAsia),
    ("BI", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("BJ", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "BL",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("BM", Region::KAmericas, Subregion::KNorthernAmerica),
    ("BN", Region::KAsia, Subregion::KSoutheasternAsia),
    (
        "BO",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "BQ",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "BR",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "BS",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("BT", Region::KAsia, Subregion::KSouthernAsia),
    (
        "BV",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("BW", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("BY", Region::KEurope, Subregion::KEasternEurope),
    (
        "BZ",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("CA", Region::KAmericas, Subregion::KNorthernAmerica),
    ("CC", Region::KOceania, Subregion::KOceania),
    ("CD", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("CF", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("CG", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("CH", Region::KEurope, Subregion::KWesternEurope),
    ("CI", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("CK", Region::KOceania, Subregion::KOceania),
    (
        "CL",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("CM", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("CN", Region::KAsia, Subregion::KEasternAsia),
    (
        "CO",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "CR",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "CU",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("CV", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "CW",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("CX", Region::KOceania, Subregion::KOceania),
    ("CY", Region::KAsia, Subregion::KWesternAsia),
    ("CZ", Region::KEurope, Subregion::KEasternEurope),
    ("DE", Region::KEurope, Subregion::KWesternEurope),
    ("DJ", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("DK", Region::KEurope, Subregion::KNorthernEurope),
    (
        "DM",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "DO",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("DZ", Region::KAfrica, Subregion::KNorthernAfrica),
    (
        "EC",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("EE", Region::KEurope, Subregion::KNorthernEurope),
    ("EG", Region::KAfrica, Subregion::KNorthernAfrica),
    ("EH", Region::KAfrica, Subregion::KNorthernAfrica),
    ("ER", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("ES", Region::KEurope, Subregion::KSouthernEurope),
    ("ET", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("FI", Region::KEurope, Subregion::KNorthernEurope),
    ("FJ", Region::KOceania, Subregion::KOceania),
    (
        "FK",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("FM", Region::KOceania, Subregion::KOceania),
    ("FO", Region::KEurope, Subregion::KNorthernEurope),
    ("FR", Region::KEurope, Subregion::KWesternEurope),
    ("GA", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("GB", Region::KEurope, Subregion::KNorthernEurope),
    (
        "GD",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("GE", Region::KAsia, Subregion::KWesternAsia),
    (
        "GF",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("GG", Region::KEurope, Subregion::KNorthernEurope),
    ("GH", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("GI", Region::KEurope, Subregion::KSouthernEurope),
    ("GL", Region::KAmericas, Subregion::KNorthernAmerica),
    ("GM", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("GN", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "GP",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("GQ", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("GR", Region::KEurope, Subregion::KSouthernEurope),
    (
        "GS",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "GT",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("GU", Region::KOceania, Subregion::KOceania),
    ("GW", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "GY",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("HK", Region::KAsia, Subregion::KEasternAsia),
    ("HM", Region::KOceania, Subregion::KOceania),
    (
        "HN",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("HR", Region::KEurope, Subregion::KSouthernEurope),
    (
        "HT",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("HU", Region::KEurope, Subregion::KEasternEurope),
    ("ID", Region::KAsia, Subregion::KSoutheasternAsia),
    ("IE", Region::KEurope, Subregion::KNorthernEurope),
    ("IL", Region::KAsia, Subregion::KWesternAsia),
    ("IM", Region::KEurope, Subregion::KNorthernEurope),
    ("IN", Region::KAsia, Subregion::KSouthernAsia),
    ("IO", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("IQ", Region::KAsia, Subregion::KWesternAsia),
    ("IR", Region::KAsia, Subregion::KSouthernAsia),
    ("IS", Region::KEurope, Subregion::KNorthernEurope),
    ("IT", Region::KEurope, Subregion::KSouthernEurope),
    ("JE", Region::KEurope, Subregion::KNorthernEurope),
    (
        "JM",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("JO", Region::KAsia, Subregion::KWesternAsia),
    ("JP", Region::KAsia, Subregion::KEasternAsia),
    ("KE", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("KG", Region::KAsia, Subregion::KCentralAsia),
    ("KH", Region::KAsia, Subregion::KSoutheasternAsia),
    ("KI", Region::KOceania, Subregion::KOceania),
    ("KM", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "KN",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("KP", Region::KAsia, Subregion::KEasternAsia),
    ("KR", Region::KAsia, Subregion::KEasternAsia),
    ("KW", Region::KAsia, Subregion::KWesternAsia),
    (
        "KY",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("KZ", Region::KAsia, Subregion::KCentralAsia),
    ("LA", Region::KAsia, Subregion::KSoutheasternAsia),
    ("LB", Region::KAsia, Subregion::KWesternAsia),
    (
        "LC",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("LI", Region::KEurope, Subregion::KWesternEurope),
    ("LK", Region::KAsia, Subregion::KSouthernAsia),
    ("LR", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("LS", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("LT", Region::KEurope, Subregion::KNorthernEurope),
    ("LU", Region::KEurope, Subregion::KWesternEurope),
    ("LV", Region::KEurope, Subregion::KNorthernEurope),
    ("LY", Region::KAfrica, Subregion::KNorthernAfrica),
    ("MA", Region::KAfrica, Subregion::KNorthernAfrica),
    ("MC", Region::KEurope, Subregion::KWesternEurope),
    ("MD", Region::KEurope, Subregion::KEasternEurope),
    ("ME", Region::KEurope, Subregion::KSouthernEurope),
    (
        "MF",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("MG", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("MH", Region::KOceania, Subregion::KOceania),
    ("MK", Region::KEurope, Subregion::KSouthernEurope),
    ("ML", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("MM", Region::KAsia, Subregion::KSoutheasternAsia),
    ("MN", Region::KAsia, Subregion::KEasternAsia),
    ("MO", Region::KAsia, Subregion::KEasternAsia),
    ("MP", Region::KOceania, Subregion::KOceania),
    (
        "MQ",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("MR", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "MS",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("MT", Region::KEurope, Subregion::KSouthernEurope),
    ("MU", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("MV", Region::KAsia, Subregion::KSouthernAsia),
    ("MW", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "MX",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("MY", Region::KAsia, Subregion::KSoutheasternAsia),
    ("MZ", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("NA", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("NC", Region::KOceania, Subregion::KOceania),
    ("NE", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("NF", Region::KOceania, Subregion::KOceania),
    ("NG", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "NI",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("NL", Region::KEurope, Subregion::KWesternEurope),
    ("NO", Region::KEurope, Subregion::KNorthernEurope),
    ("NP", Region::KAsia, Subregion::KSouthernAsia),
    ("NR", Region::KOceania, Subregion::KOceania),
    ("NU", Region::KOceania, Subregion::KOceania),
    ("NZ", Region::KOceania, Subregion::KOceania),
    ("OM", Region::KAsia, Subregion::KWesternAsia),
    (
        "PA",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "PE",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("PF", Region::KOceania, Subregion::KOceania),
    ("PG", Region::KOceania, Subregion::KOceania),
    ("PH", Region::KAsia, Subregion::KSoutheasternAsia),
    ("PK", Region::KAsia, Subregion::KSouthernAsia),
    ("PL", Region::KEurope, Subregion::KEasternEurope),
    ("PM", Region::KAmericas, Subregion::KNorthernAmerica),
    ("PN", Region::KOceania, Subregion::KOceania),
    (
        "PR",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("PS", Region::KAsia, Subregion::KWesternAsia),
    ("PT", Region::KEurope, Subregion::KSouthernEurope),
    ("PW", Region::KOceania, Subregion::KOceania),
    (
        "PY",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("QA", Region::KAsia, Subregion::KWesternAsia),
    ("RE", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("RO", Region::KEurope, Subregion::KEasternEurope),
    ("RS", Region::KEurope, Subregion::KSouthernEurope),
    ("RU", Region::KEurope, Subregion::KEasternEurope),
    ("RW", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("SA", Region::KAsia, Subregion::KWesternAsia),
    ("SB", Region::KOceania, Subregion::KOceania),
    ("SC", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("SD", Region::KAfrica, Subregion::KNorthernAfrica),
    ("SE", Region::KEurope, Subregion::KNorthernEurope),
    ("SG", Region::KAsia, Subregion::KSoutheasternAsia),
    ("SH", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("SI", Region::KEurope, Subregion::KSouthernEurope),
    ("SJ", Region::KEurope, Subregion::KNorthernEurope),
    ("SK", Region::KEurope, Subregion::KEasternEurope),
    ("SL", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("SM", Region::KEurope, Subregion::KSouthernEurope),
    ("SN", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("SO", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "SR",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("SS", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("ST", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "SV",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "SX",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("SY", Region::KAsia, Subregion::KWesternAsia),
    ("SZ", Region::KAfrica, Subregion::KSubSaharanAfrica),
    (
        "TC",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("TD", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("TF", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("TG", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("TH", Region::KAsia, Subregion::KSoutheasternAsia),
    ("TJ", Region::KAsia, Subregion::KCentralAsia),
    ("TK", Region::KOceania, Subregion::KOceania),
    ("TL", Region::KAsia, Subregion::KSoutheasternAsia),
    ("TM", Region::KAsia, Subregion::KCentralAsia),
    ("TN", Region::KAfrica, Subregion::KNorthernAfrica),
    ("TO", Region::KOceania, Subregion::KOceania),
    ("TR", Region::KAsia, Subregion::KWesternAsia),
    (
        "TT",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("TV", Region::KOceania, Subregion::KOceania),
    ("TW", Region::KAsia, Subregion::KEasternAsia),
    ("TZ", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("UA", Region::KEurope, Subregion::KEasternEurope),
    ("UG", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("UM", Region::KOceania, Subregion::KOceania),
    ("US", Region::KAmericas, Subregion::KNorthernAmerica),
    (
        "UY",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("UZ", Region::KAsia, Subregion::KCentralAsia),
    ("VA", Region::KEurope, Subregion::KSouthernEurope),
    (
        "VC",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "VE",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "VG",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    (
        "VI",
        Region::KAmericas,
        Subregion::KLatinAmericaAndTheCaribbean,
    ),
    ("VN", Region::KAsia, Subregion::KSoutheasternAsia),
    ("VU", Region::KOceania, Subregion::KOceania),
    ("WF", Region::KOceania, Subregion::KOceania),
    ("WS", Region::KOceania, Subregion::KOceania),
    ("YE", Region::KAsia, Subregion::KWesternAsia),
    ("YT", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("ZA", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("ZM", Region::KAfrica, Subregion::KSubSaharanAfrica),
    ("ZW", Region::KAfrica, Subregion::KSubSaharanAfrica),
];

/// يقابل `kRegionToString` بترتيب كتابة السورس.
const K_REGION_TO_STRING: &[(Region, &str)] = &[
    (Region::KAsia, "asia"),
    (Region::KEurope, "europe"),
    (Region::KAfrica, "africa"),
    (Region::KOceania, "oceania"),
    (Region::KAmericas, "americas"),
];

/// يقابل `kSubregionToString` بترتيب كتابة السورس.
const K_SUBREGION_TO_STRING: &[(Subregion, &str)] = &[
    (Subregion::KSouthernAsia, "southern-asia"),
    (Subregion::KNorthernEurope, "northern-europe"),
    (Subregion::KSouthernEurope, "southern-europe"),
    (Subregion::KNorthernAfrica, "northern-africa"),
    (Subregion::KSubSaharanAfrica, "subsaharan-africa"),
    (
        Subregion::KLatinAmericaAndTheCaribbean,
        "latin-america-caribbean",
    ),
    (Subregion::KWesternAsia, "western-asia"),
    (Subregion::KWesternEurope, "western-europe"),
    (Subregion::KEasternEurope, "eastern-europe"),
    (Subregion::KNorthernAmerica, "northern-america"),
    (Subregion::KSoutheasternAsia, "southeastern-asia"),
    (Subregion::KEasternAsia, "eastern-asia"),
    (Subregion::KOceania, "oceania"),
    (Subregion::KCentralAsia, "central-asia"),
];

/// يقابل `GetRegionIdentifiers(country_code)` بفروعه
/// بترتيب الأصل: رمز غير موجود يعيد `other`/`other`،
/// وغياب نص المنطقة أو المنطقة الفرعية من جدوله يعيد
/// `other` لذلك الحقل وحده (فرعان لا يبلغان بجداول
/// الأصل الكاملة، محفوظان كما هما).
pub fn get_region_identifiers(country_code: &str) -> RegionIdentifiers {
    let region_data = K_COUNTRY_REGIONS
        .iter()
        .find(|(code, _, _)| *code == country_code);

    let Some((_, region, subregion)) = region_data else {
        return RegionIdentifiers {
            region: K_OTHER_IDENTIFIER,
            sub_region: K_OTHER_IDENTIFIER,
        };
    };

    let region_str = K_REGION_TO_STRING
        .iter()
        .find(|(key, _)| key == region)
        .map_or(K_OTHER_IDENTIFIER, |(_, value)| *value);
    let subregion_str = K_SUBREGION_TO_STRING
        .iter()
        .find(|(key, _)| key == subregion)
        .map_or(K_OTHER_IDENTIFIER, |(_, value)| *value);

    RegionIdentifiers {
        region: region_str,
        sub_region: subregion_str,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس TEST(P3ARegionTest, GetRegionIdentifiers).
    #[test]
    fn get_region_identifiers_original_test() {
        // Test valid country codes
        {
            let result = get_region_identifiers("US");
            assert_eq!(result.region, "americas");
            assert_eq!(result.sub_region, "northern-america");
        }

        {
            let result = get_region_identifiers("IN");
            assert_eq!(result.region, "asia");
            assert_eq!(result.sub_region, "southern-asia");
        }

        {
            let result = get_region_identifiers("FR");
            assert_eq!(result.region, "europe");
            assert_eq!(result.sub_region, "western-europe");
        }

        {
            let result = get_region_identifiers("AU");
            assert_eq!(result.region, "oceania");
            assert_eq!(result.sub_region, "oceania");
        }

        {
            let result = get_region_identifiers("ZA");
            assert_eq!(result.region, "africa");
            assert_eq!(result.sub_region, "subsaharan-africa");
        }

        // Test invalid country code
        {
            let result = get_region_identifiers("XX");
            assert_eq!(result.region, "other");
            assert_eq!(result.sub_region, "other");
        }

        // Test empty country code
        {
            let result = get_region_identifiers("");
            assert_eq!(result.region, "other");
            assert_eq!(result.sub_region, "other");
        }
    }

    #[test]
    fn country_table_size_and_uniqueness() {
        // من عندنا: حجم الجدول كما في الأصل ولا تكرار رمز.
        assert_eq!(K_COUNTRY_REGIONS.len(), 248);
        for (index, (code, _, _)) in K_COUNTRY_REGIONS.iter().enumerate() {
            assert!(
                !K_COUNTRY_REGIONS[..index]
                    .iter()
                    .any(|(other, _, _)| other == code),
                "duplicate country code {code}"
            );
        }
    }
}
