// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ملاحظات مكوّن email_aliases — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/email_aliases/email_aliases_notes.h`
//! - `components/email_aliases/email_aliases_notes.cc`
//! - `components/email_aliases/email_aliases_notes_unittest.cc`
//!   (اختباراته الثلاثة منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! `PrefService`/`PrefRegistrySimple`/`ScopedDictPrefUpdate` حدود
//! Chromium في [`crate::bounds`] (EALIAS-03). لا إيقاف فوري في
//! هذا الملف: غياب الملاحظة/القاموس حالة عادية ترجع `None` كما
//! الأصل.

use crate::bounds::{DictValue, PrefRegistrySimple, PrefService, PrefValue, SYNCABLE_PREF};
use crate::email_aliases_api::AliasListEntry;
use crate::pref_names;

/// `class EmailAliasesNotes`: `pref_service_` و`primary_email_`.
pub struct EmailAliasesNotes<'a, P: PrefService> {
    pref_service: &'a mut P,
    primary_email: String,
}

impl<'a, P: PrefService> EmailAliasesNotes<'a, P> {
    /// `EmailAliasesNotes(pref_service, primary_email)`.
    pub fn new(pref_service: &'a mut P, primary_email: &str) -> Self {
        Self {
            pref_service,
            primary_email: primary_email.to_string(),
        }
    }

    /// `RegisterProfilePrefs(registry)`:
    /// `RegisterDictionaryPref(prefs::kEmailAliasesNotes,
    /// SYNCABLE_PREF)`.
    pub fn register_profile_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_dictionary_pref(pref_names::EMAIL_ALIASES_NOTES, SYNCABLE_PREF);
    }

    /// `GetTotalCount(pref_service)` — انظر [`get_total_count`].
    pub fn get_total_count(pref_service: &P) -> usize {
        get_total_count(pref_service)
    }

    /// `GetNote(alias)`: `None` إن غاب قاموس البريد الأساسي أو
    /// غابت الملاحظة، كما الأصل.
    pub fn get_note(&self, alias: &str) -> Option<String> {
        let pref = self.pref_service.get_dict(pref_names::EMAIL_ALIASES_NOTES);
        let aliases = pref.find_dict(&self.primary_email)?;
        aliases.find_string(alias).cloned()
    }

    /// `UpdateNote(alias, note)` بفرعي الأصل: ملاحظة فارغة تحذف
    /// المفتاح إن وجد القاموس، وغير الفارغة تضمن القاموس وتضبطها.
    pub fn update_note(&mut self, alias: &str, note: &str) {
        let primary_email = self.primary_email.clone();
        let mut update = self
            .pref_service
            .scoped_dict_pref_update(pref_names::EMAIL_ALIASES_NOTES);
        let aliases = update.get_mut();
        if note.is_empty() {
            if let Some(notes) = aliases.find_dict_mut(&primary_email) {
                notes.remove(alias);
            }
        } else {
            aliases.ensure_dict(&primary_email);
            if let Some(notes) = aliases.find_dict_mut(&primary_email) {
                notes.set(alias, PrefValue::String(note.to_string()));
            }
        }
    }

    /// `RemoveNote(alias)`: `UpdateNote(alias, {})`.
    pub fn remove_note(&mut self, alias: &str) {
        self.update_note(alias, "");
    }

    /// `RemoveNotesForDeletedAliases(active_aliases)` بترتيب
    /// الأصل: ملاحظات الأسماء النشطة (`status == "active"`) فقط
    /// تبقى، وإن خلت النتيجة حذف مفتاح البريد الأساسي كله وإلا
    /// استبدل بقاموس الناجين. تعليق الأصل: Set only notes for
    /// active aliases.
    pub fn remove_notes_for_deleted_aliases(&mut self, active_aliases: &[AliasListEntry]) {
        let mut notes = DictValue::new();
        for alias in active_aliases {
            if alias.status != "active" {
                continue;
            }
            if let Some(note) = self.get_note(&alias.alias) {
                notes.set(alias.alias.clone(), PrefValue::String(note));
            }
        }
        let primary_email = self.primary_email.clone();
        let mut update = self
            .pref_service
            .scoped_dict_pref_update(pref_names::EMAIL_ALIASES_NOTES);
        if notes.empty() {
            update.remove(&primary_email);
        } else {
            update.set(primary_email, PrefValue::Dict(notes));
        }
    }
}

/// `EmailAliasesNotes::GetTotalCount(pref_service)`: مجموع أحجام
/// قواميس كل بريد أساسي، وغير القاموسي يساهم بصفر، كما
/// `std::reduce` الأصل.
pub fn get_total_count(pref_service: &dyn PrefService) -> usize {
    let pref = pref_service.get_dict(pref_names::EMAIL_ALIASES_NOTES);
    pref.iter().fold(0usize, |acc, (_, entry)| {
        acc + if entry.is_dict() {
            entry.get_dict().map(|dict| dict.size()).unwrap_or(0)
        } else {
            0
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::TestingPrefServiceSimple;

    /// نظير `EmailAliasesNotesTest` في الأصل: يسجل prefs الملاحظات
    /// في المنشئ.
    struct EmailAliasesNotesTest {
        prefs: TestingPrefServiceSimple,
    }

    impl EmailAliasesNotesTest {
        fn new() -> Self {
            let mut prefs = TestingPrefServiceSimple::new();
            EmailAliasesNotes::<TestingPrefServiceSimple>::register_profile_prefs(prefs.registry());
            Self { prefs }
        }

        fn create_notes(&self, notes: &[(&str, &str)]) -> DictValue {
            let mut value = DictValue::new();
            for (alias, note) in notes {
                value.set(*alias, PrefValue::String(note.to_string()));
            }
            value
        }

        fn create_aliases(&self, aliases: &[&str]) -> Vec<AliasListEntry> {
            aliases
                .iter()
                .map(|alias| AliasListEntry {
                    alias: alias.to_string(),
                    status: "active".to_string(),
                    ..Default::default()
                })
                .collect()
        }
    }

    /// `TEST_F(EmailAliasesNotesTest, InitAndRemoveInactive)` بنفس
    /// البيانات والترتيب.
    #[test]
    fn init_and_remove_inactive() {
        let mut test = EmailAliasesNotesTest::new();
        let mut notes = DictValue::new();
        for primary in ["a@prima.ry", "b@prima.ry", "c@prima.ry"] {
            notes.set(
                primary,
                PrefValue::Dict(test.create_notes(&[
                    ("alias1", "note1"),
                    ("alias2", "note2"),
                    ("alias3", "note3"),
                ])),
            );
        }
        test.prefs.set_dict(pref_names::EMAIL_ALIASES_NOTES, notes);

        {
            let mut email_aliases_notes = EmailAliasesNotes::new(&mut test.prefs, "a@prima.ry");
            // No active aliases for `a@primay.ry`
            email_aliases_notes.remove_notes_for_deleted_aliases(&[]);
            assert_eq!(email_aliases_notes.get_note("alias1"), None);
        }
        assert_eq!(
            test.prefs.get_dict(pref_names::EMAIL_ALIASES_NOTES).size(),
            2
        );

        {
            let aliases = test.create_aliases(&["alias1", "alias3"]);
            let mut email_aliases_notes = EmailAliasesNotes::new(&mut test.prefs, "b@prima.ry");
            email_aliases_notes.remove_notes_for_deleted_aliases(&aliases);
            assert_eq!(
                email_aliases_notes.get_note("alias1").as_deref(),
                Some("note1")
            );
            assert_eq!(email_aliases_notes.get_note("alias2"), None);
            assert_eq!(
                email_aliases_notes.get_note("alias3").as_deref(),
                Some("note3")
            );
        }
        let pref = test.prefs.get_dict(pref_names::EMAIL_ALIASES_NOTES);
        assert_eq!(pref.size(), 2);
        assert_eq!(
            pref.find_dict("b@prima.ry").map(|dict| dict.size()),
            Some(2)
        );

        {
            let aliases = test.create_aliases(&["alias1", "alias2", "alias3"]);
            let mut email_aliases_notes = EmailAliasesNotes::new(&mut test.prefs, "c@prima.ry");
            email_aliases_notes.remove_notes_for_deleted_aliases(&aliases);
            assert_eq!(
                email_aliases_notes.get_note("alias1").as_deref(),
                Some("note1")
            );
            assert_eq!(
                email_aliases_notes.get_note("alias2").as_deref(),
                Some("note2")
            );
            assert_eq!(
                email_aliases_notes.get_note("alias3").as_deref(),
                Some("note3")
            );
        }
        let pref = test.prefs.get_dict(pref_names::EMAIL_ALIASES_NOTES);
        assert_eq!(pref.size(), 2);
        assert_eq!(
            pref.find_dict("c@prima.ry").map(|dict| dict.size()),
            Some(3)
        );
    }

    /// `TEST_F(EmailAliasesNotesTest, Update)`.
    #[test]
    fn update() {
        let mut test = EmailAliasesNotesTest::new();
        let mut notes = DictValue::new();
        notes.set(
            "a@prima.ry",
            PrefValue::Dict(test.create_notes(&[
                ("alias1", "note1"),
                ("alias2", "note2"),
                ("alias3", "note3"),
            ])),
        );
        test.prefs.set_dict(pref_names::EMAIL_ALIASES_NOTES, notes);

        let mut email_aliases_notes = EmailAliasesNotes::new(&mut test.prefs, "a@prima.ry");
        email_aliases_notes.update_note("alias1", "updated1");
        email_aliases_notes.update_note("alias2", "updated2");
        email_aliases_notes.update_note("alias3", "updated3");
        email_aliases_notes.update_note("alias4", "updated4");

        assert_eq!(
            email_aliases_notes.get_note("alias1").as_deref(),
            Some("updated1")
        );
        assert_eq!(
            email_aliases_notes.get_note("alias2").as_deref(),
            Some("updated2")
        );
        assert_eq!(
            email_aliases_notes.get_note("alias3").as_deref(),
            Some("updated3")
        );
        assert_eq!(
            email_aliases_notes.get_note("alias4").as_deref(),
            Some("updated4")
        );
    }

    /// `TEST_F(EmailAliasesNotesTest, Remove)`.
    #[test]
    fn remove() {
        let mut test = EmailAliasesNotesTest::new();
        let mut notes = DictValue::new();
        notes.set(
            "a@prima.ry",
            PrefValue::Dict(test.create_notes(&[
                ("alias1", "note1"),
                ("alias2", "note2"),
                ("alias3", "note3"),
            ])),
        );
        test.prefs.set_dict(pref_names::EMAIL_ALIASES_NOTES, notes);

        let mut email_aliases_notes = EmailAliasesNotes::new(&mut test.prefs, "a@prima.ry");
        email_aliases_notes.remove_note("alias1");
        assert_eq!(email_aliases_notes.get_note("alias1"), None);
        email_aliases_notes.remove_note("alias2");
        assert_eq!(email_aliases_notes.get_note("alias2"), None);
        email_aliases_notes.remove_note("alias3");
        assert_eq!(email_aliases_notes.get_note("alias3"), None);
    }

    /// من عندنا: `GetTotalCount` بلا اختبار أصلي مباشر (يُختبر عبر
    /// مقاييس الملاحظات)؛ غير القاموسي يساهم بصفر كما الأصل.
    #[test]
    fn get_total_count_sums_dicts_only() {
        let mut test = EmailAliasesNotesTest::new();
        let mut notes = DictValue::new();
        notes.set(
            "a@prima.ry",
            PrefValue::Dict(test.create_notes(&[("alias1", "note1"), ("alias2", "note2")])),
        );
        notes.set("b@prima.ry", PrefValue::String("not-a-dict".to_string()));
        test.prefs.set_dict(pref_names::EMAIL_ALIASES_NOTES, notes);
        assert_eq!(
            EmailAliasesNotes::<TestingPrefServiceSimple>::get_total_count(&test.prefs),
            2
        );
    }
}
