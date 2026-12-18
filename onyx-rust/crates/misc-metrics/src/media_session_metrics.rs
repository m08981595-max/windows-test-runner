// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! واجهة مقاييس جلسة الوسائط — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/media_session_metrics.h`
//! بترتيب الأصل. التنفيذ الفعلي خارج هذا المكوّن
//! (عيب MISC-07). وفق SPEC-AR.md بنود 13–20؛
//! لا NOTREACHED/CHECK/DCHECK في هذا الملف.

use crate::bounds::TimeDelta;
use std::cell::RefCell;
use std::rc::Rc;

/// يقابل `MediaSessionMetrics::Observer`.
pub trait MediaSessionMetricsObserver {
    /// Called only while media is actively playing, once
    /// per tick, with the duration of the tick interval
    /// that just elapsed.
    fn on_media_playback_tick(&mut self, tick_duration: TimeDelta);
}

/// Observes media session activity to track the
/// percentage of active browsing time during which media
/// was playing. Reports metrics on a weekly basis.
/// يقابل `MediaSessionMetrics`.
pub trait MediaSessionMetrics {
    fn add_observer(&mut self, observer: Rc<RefCell<dyn MediaSessionMetricsObserver>>);
    fn remove_observer(&mut self, observer: &Rc<RefCell<dyn MediaSessionMetricsObserver>>);
}
