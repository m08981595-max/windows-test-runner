// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Open tab passages مكوّن history_embeddings — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/content/open_tab_passages.h`
//! - `components/history_embeddings/content/open_tab_passages.cc`
//! - اختباره `content/open_tab_passages_unittest.cc`
//!
//! المترجم حرفيًا قرارات الوحدة النقية: `TakePassages` بحديها
//! وتخطي الفارغ، و`DispatchPassages` بإعادة الترتيب ونقل
//! الأخير، وتجميع المؤشرات بمعرف URL في `OnUrlIdsResolved`
//! وفروع فراغها وCHECK تطابق العدد، وقرار `GetPassagesForUrls`
//! عند فراغ URLs. حدود ربط Chromium (عيب HEMB-02):
//! HistoryService::QueryUrlIds غير المتزامن، وWeakPtr الخدمة
//! وإبطاله عند الإغلاق، وBarrierCallback ومهام التسلسل و
//! CancelableTaskTracker؛ رد النداء دائمًا يعمل في الأصل
//! ولو بقوائم فارغة، وهو عقد القرارات هنا.

use std::collections::BTreeMap;

use crate::chromium_types::{truncate_utf8_to_byte_size, UrlId};
use crate::vector_database::UrlData;

/// `TabPassagesCallback`: يستقبل قائمة مقاطع لكل URL مطلوب
/// بترتيب تمرير URLs؛ URL بلا محتوى مفهرس قائمته فارغة
/// فالنتيجة دائمًا بحجم المدخل. حد رد نداء بلا مهام Chromium.
pub trait TabPassagesCallback {
    fn run(&mut self, passages: Vec<Vec<String>>);
}

impl<F: FnMut(Vec<Vec<String>>)> TabPassagesCallback for F {
    fn run(&mut self, passages: Vec<Vec<String>>) {
        self(passages);
    }
}

/// `IndexedPassages`: مقاطع URL موسومة بكل موضع يشغله في
/// قائمة URLs المنادي، لتعود نتائج الحاجز المرتبة بالإكمال
/// إلى ترتيبها. أكثر من موضع يعني تبويبات عدة على الصفحة
/// نفسها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexedPassages {
    pub indices: Vec<usize>,
    pub passages: Vec<String>,
}

/// `TakePassages(max_passages_per_url, max_passage_bytes,
/// url_data)`: أخذ حتى الحد لكل URL، كل مقطع مقطوع لحد
/// البايتات بحدود UTF-8، وتخطي ما صار فارغًا بعد القطع دون
/// استهلاك الحد، بترتيب فروع الأصل.
pub fn take_passages(
    max_passages_per_url: usize,
    max_passage_bytes: usize,
    url_data: Option<&UrlData>,
) -> Vec<String> {
    let mut passages: Vec<String> = Vec::new();
    let Some(url_data) = url_data else {
        return passages;
    };
    for passage in &url_data.passages.passages {
        if passages.len() >= max_passages_per_url {
            break;
        }
        let truncated = truncate_utf8_to_byte_size(passage, max_passage_bytes);
        if truncated.is_empty() {
            continue;
        }
        passages.push(truncated.to_string());
    }
    passages
}

/// `DispatchPassages(url_count, callback, results)`: وضع كل
/// قائمة في مواضعها؛ تبويبات عدة قد تشارك URL لكن الأخير
/// يأخذ المقاطع نقلًا لا نسخًا وهو الحالة الوحيدة لأغلب
/// الطلبات. يرجع القوائم بترتيب المدخل بدل نداء رد النداء
/// حد الربط.
pub fn dispatch_passages(url_count: usize, results: Vec<IndexedPassages>) -> Vec<Vec<String>> {
    let mut passages_by_url: Vec<Vec<String>> = vec![Vec::new(); url_count];
    for mut result in results {
        let indices_len = result.indices.len();
        for (i, index) in result.indices.iter().copied().enumerate() {
            // موضع خارج النطاق سلوك غير محدد في الأصل
            // (وصول متجه مباشر)؛ هنا تخطٍّ بلا إنهاء صرف،
            // وget_mut يلغي الفهرسة القابلة للانهيار.
            if let Some(slot) = passages_by_url.get_mut(index) {
                *slot = if i + 1 == indices_len {
                    std::mem::take(&mut result.passages)
                } else {
                    result.passages.clone()
                };
            }
        }
    }
    passages_by_url
}

/// قرار `OnUrlIdsResolved` بعد حل المعرفات.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UrlIdsResolvedDecision {
    /// لا نتيجة History (إغلاق/إلغاء) أو أغلقت خدمة
    /// التضمينات أثناء بحث URL، أو كل المعرفات مجهولة: قوائم
    /// فارغة بعدد URLs ورد النداء يعمل دائمًا.
    EmptyLists,
    /// قراءة واحدة لكل معرف URL مميز بمؤشراته؛ تبويبات عدة
    /// على الصفحة نفسها شائعة وكل قراءة تفك تشفير blob على
    /// تسلسل تخزين التضمينات فتستحق التكرارات الطي قبل
    /// التفرع. ترتيب `base::flat_map` تصاعدي بالمعرف.
    ReadByUrlId(Vec<(UrlId, Vec<usize>)>),
}

/// `OnUrlIdsResolved` قراريًا: `url_ids` لا شيء أو خدمة غير
/// حية يرجع قوائم فارغة؛ وإلا CHECK_EQ تطابق العدد، تجميع
/// مؤشرات كل معرف غير صفري (URL لم يره السجل قط فلا مقاطع
/// له)، فراغ التجميع قوائم فارغة، وإلا قراءات مجمعة.
pub fn on_url_ids_resolved_decision(
    url_count: usize,
    service_alive: bool,
    url_ids: Option<&[UrlId]>,
) -> UrlIdsResolvedDecision {
    // لم يرجع HistoryService نتيجة (إغلاق/إلغاء مثلًا) أو
    // أغلقت خدمة التضمينات أثناء بحث URL قيد التنفيذ.
    let Some(url_ids) = url_ids else {
        return UrlIdsResolvedDecision::EmptyLists;
    };
    if !service_alive {
        return UrlIdsResolvedDecision::EmptyLists;
    }
    // CHECK_EQ(url_count, url_ids->size()) في الأصل: عقد
    // QueryUrlIds نتيجة لكل URL.
    assert_eq!(url_count, url_ids.len());

    let mut indices_by_url_id: BTreeMap<UrlId, Vec<usize>> = BTreeMap::new();
    for (i, url_id) in url_ids.iter().enumerate() {
        // لم يرَ السجل هذا URL قط فلا مقاطع له أيضًا.
        if *url_id != 0 {
            indices_by_url_id.entry(*url_id).or_default().push(i);
        }
    }
    if indices_by_url_id.is_empty() {
        return UrlIdsResolvedDecision::EmptyLists;
    }

    UrlIdsResolvedDecision::ReadByUrlId(indices_by_url_id.into_iter().collect())
}

/// قوائم فارغة بعدد URLs كما فروع رد النداء في الأصل.
pub fn empty_passage_lists(url_count: usize) -> Vec<Vec<String>> {
    vec![Vec::new(); url_count]
}

/// قرار `GetPassagesForUrls` عند المدخل: URLs فارغة تنشر رد
/// نداء بقائمة فارغة غير متزامنًا في الأصل حتى يرى المنادون
/// عقدًا واحدًا في كل مسار؛ وإلا استعلام معرفات. يرجع صوابًا
/// إن وجب الاستعلام. النشر غير المتزامن حد ربط.
pub fn get_passages_for_urls_needs_lookup(url_count: usize) -> bool {
    url_count != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chromium_types::Time;

    /// ثوابت اختبار الأصل.
    const MAX_PASSAGES_PER_URL: usize = 2;
    const MAX_PASSAGE_BYTES: usize = 16;

    fn url_data(passages: &[&str]) -> UrlData {
        let mut data = UrlData::new(1, 1, Time::default());
        for passage in passages {
            data.passages.add_passages(passage.to_string());
        }
        data
    }

    /// محاكاة تدفق الأصل قراريًا لاختباراته: حل معرفات، قراءة
    /// مجمعة من خريطة بيانات، إرسال بترتيب المدخل. خدمة
    /// وسجل حقيقيان حدا ربط في الأصل.
    fn get_passages(
        url_ids: &[UrlId],
        data_by_url_id: &BTreeMap<UrlId, UrlData>,
    ) -> Vec<Vec<String>> {
        if !get_passages_for_urls_needs_lookup(url_ids.len()) {
            return Vec::new();
        }
        match on_url_ids_resolved_decision(url_ids.len(), true, Some(url_ids)) {
            UrlIdsResolvedDecision::EmptyLists => empty_passage_lists(url_ids.len()),
            UrlIdsResolvedDecision::ReadByUrlId(reads) => {
                let results = reads
                    .into_iter()
                    .map(|(url_id, indices)| IndexedPassages {
                        indices,
                        passages: take_passages(
                            MAX_PASSAGES_PER_URL,
                            MAX_PASSAGE_BYTES,
                            data_by_url_id.get(&url_id),
                        ),
                    })
                    .collect();
                dispatch_passages(url_ids.len(), results)
            }
        }
    }

    /// انعكاس NoUrls قراريًا: لا بحث ونتيجة فارغة؛ عدم
    /// جاهزية رد النداء غير المتزامن حد ربط.
    #[test]
    fn no_urls() {
        assert!(!get_passages_for_urls_needs_lookup(0));
        assert!(get_passages(&[], &BTreeMap::new()).is_empty());
    }

    /// انعكاس PassagesForKnownUrls.
    #[test]
    fn passages_for_known_urls() {
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&["hello"]));
        data.insert(2, url_data(&["hello"]));
        assert_eq!(
            get_passages(&[1, 2], &data),
            vec![vec!["hello".to_string()], vec!["hello".to_string()]]
        );
    }

    /// انعكاس UnknownUrlKeepsItsSlot: المجهول معرفه صفر فلا
    /// يقرأ أبدًا لكنه يشغل موضعه.
    #[test]
    fn unknown_url_keeps_its_slot() {
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&["hello"]));
        assert_eq!(
            get_passages(&[0, 1], &data),
            vec![Vec::<String>::new(), vec!["hello".to_string()]]
        );
    }

    /// انعكاس AllUrlsUnknownToHistory.
    #[test]
    fn all_urls_unknown_to_history() {
        assert_eq!(
            get_passages(&[0, 0], &BTreeMap::new()),
            vec![Vec::<String>::new(), Vec::<String>::new()]
        );
    }

    /// انعكاس NoIndexedData: في السجل بلا مفهرس.
    #[test]
    fn no_indexed_data() {
        assert_eq!(
            get_passages(&[1], &BTreeMap::new()),
            vec![Vec::<String>::new()]
        );
    }

    /// انعكاس CapsAndTruncatesPassages.
    #[test]
    fn caps_and_truncates_passages() {
        let kept = "a".repeat(MAX_PASSAGE_BYTES);
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&[&format!("{kept}cut"), "second", "third"]));
        assert_eq!(
            get_passages(&[1], &data),
            vec![vec![kept, "second".to_string()]]
        );
    }

    /// انعكاس CapAppliesPerUrl.
    #[test]
    fn cap_applies_per_url() {
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&["one", "two", "three"]));
        data.insert(2, url_data(&["four", "five", "six"]));
        assert_eq!(
            get_passages(&[1, 2], &data),
            vec![
                vec!["one".to_string(), "two".to_string()],
                vec!["four".to_string(), "five".to_string()]
            ]
        );
    }

    /// انعكاس EmptyPassagesSkippedWithoutConsumingCap.
    #[test]
    fn empty_passages_skipped_without_consuming_cap() {
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&["", "first", "second"]));
        assert_eq!(
            get_passages(&[1], &data),
            vec![vec!["first".to_string(), "second".to_string()]]
        );
    }

    /// انعكاس TruncationPreservesUtf8Boundaries.
    #[test]
    fn truncation_preserves_utf8_boundaries() {
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&["日本語日本語"]));
        assert_eq!(
            get_passages(&[1], &data),
            vec![vec!["日本語日本".to_string()]]
        );
    }

    /// انعكاس DuplicateUrlsEachGetPassages: قراءة واحدة
    /// مجمعة وكل تبويب يحصل على المقاطع.
    #[test]
    fn duplicate_urls_each_get_passages() {
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&["hello"]));
        assert_eq!(
            get_passages(&[1, 1, 1], &data),
            vec![
                vec!["hello".to_string()],
                vec!["hello".to_string()],
                vec!["hello".to_string()]
            ]
        );
        // التجميع نفسه قراءة واحدة بثلاثة مؤشرات.
        assert_eq!(
            on_url_ids_resolved_decision(3, true, Some(&[1, 1, 1])),
            UrlIdsResolvedDecision::ReadByUrlId(vec![(1, vec![0, 1, 2])])
        );
    }

    /// انعكاس ResultsAlignToInputOrder.
    #[test]
    fn results_align_to_input_order() {
        let mut data = BTreeMap::new();
        data.insert(1, url_data(&["first"]));
        data.insert(2, url_data(&["second"]));
        data.insert(3, url_data(&["third"]));
        assert_eq!(
            get_passages(&[3, 1, 2], &data),
            vec![
                vec!["third".to_string()],
                vec!["first".to_string()],
                vec!["second".to_string()]
            ]
        );
    }

    /// انعكاس HistoryUnavailable و
    /// ServiceShutDownDuringUrlLookup قراريًا: لا نتيجة أو
    /// خدمة ميتة قوائم فارغة ورد النداء يعمل.
    #[test]
    fn history_unavailable_and_service_shutdown() {
        assert_eq!(
            on_url_ids_resolved_decision(1, true, None),
            UrlIdsResolvedDecision::EmptyLists
        );
        assert_eq!(
            on_url_ids_resolved_decision(1, false, Some(&[1])),
            UrlIdsResolvedDecision::EmptyLists
        );
        assert_eq!(empty_passage_lists(1), vec![Vec::<String>::new()]);
    }

    /// CHECK_EQ عدد URLs والمعرفات المحلولة.
    #[test]
    #[should_panic]
    fn on_url_ids_resolved_checks_count() {
        on_url_ids_resolved_decision(2, true, Some(&[1]));
    }
}
