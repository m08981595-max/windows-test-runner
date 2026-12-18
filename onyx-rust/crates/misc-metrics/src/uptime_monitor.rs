// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! واجهة مراقب زمن التشغيل — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/uptime_monitor.h` بترتيب
//! الأصل. `base::WeakPtr` حدّ ربط يقابله مرجع ضعيف
//! عند التنفيذ؛ التنفيذ الفعلي خارج هذا المكوّن
//! (عيب MISC-07). وفق SPEC-AR.md بنود 13–20؛
//! لا NOTREACHED/CHECK/DCHECK في هذا الملف.

use crate::bounds::TimeDelta;
use std::rc::Weak;

/// Interface for uptime monitoring functionality.
/// يقابل `UptimeMonitor`.
pub trait UptimeMonitor {
    /// Returns the total browser usage time for the
    /// current week.
    fn get_used_time_in_week(&self) -> TimeDelta;

    /// Returns a weak pointer to this instance.
    fn get_weak_ptr(&self) -> Weak<dyn UptimeMonitor>;

    /// Returns true if browser is currently considered to
    /// be in use.
    fn is_in_use(&self) -> bool;
}
