// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_expiration_key.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! بند 19: `DCHECK(!domain_.empty())` يقابله
//! `debug_assert!`؛ لا CHECK/NOTREACHED في الملف.

use crate::bounds::{string_to_int64, Time, TimeDelta};

/// يقابل `ParseExpirationTime` في الأصل: فشل التحليل
/// يعيد `base::Time()` الفارغ.
fn parse_expiration_time(key_str: &str) -> Time {
    match string_to_int64(key_str) {
        Some(expiration_time) => {
            Time::from_delta_since_windows_epoch(TimeDelta::microseconds(expiration_time))
        }
        None => Time::default(),
    }
}

/// يقابل `ExpirationTimeToStr`.
fn expiration_time_to_str(expiration_time: Time) -> String {
    expiration_time
        .to_delta_since_windows_epoch()
        .in_microseconds()
        .to_string()
}

/// Stores permission expiration key (an expiration time
/// or a bound domain).
/// يقابل `permissions::PermissionExpirationKey`.
/// الترتيب والمساواة بـ`tie(time, domain)` كما الأصل:
/// مفاتيح الوقت قبل مفاتيح النطاق لأن وقتها `Max`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PermissionExpirationKey {
    time: Time,
    domain: String,
}

impl PermissionExpirationKey {
    pub fn from_time(time: Time) -> Self {
        PermissionExpirationKey {
            time,
            domain: String::new(),
        }
    }

    pub fn from_domain(domain: &str) -> Self {
        // DCHECK(!domain_.empty()) في الأصل.
        debug_assert!(!domain.is_empty());
        PermissionExpirationKey {
            time: Time::max(),
            domain: domain.to_string(),
        }
    }

    /// يقابل `FromString`: نص عدد صحيح غير صفري مفتاح
    /// وقت، وما عداه مفتاح نطاق (حتى `"0"`).
    pub fn from_string(key_str: &str) -> Self {
        let expiration_time = parse_expiration_time(key_str);
        if !expiration_time.is_null() {
            PermissionExpirationKey::from_time(expiration_time)
        } else {
            PermissionExpirationKey::from_domain(key_str)
        }
    }

    #[allow(clippy::inherent_to_string)]
    pub fn to_string(&self) -> String {
        if self.is_time_key() {
            expiration_time_to_str(self.time)
        } else {
            self.domain.clone()
        }
    }

    pub fn is_time_key(&self) -> bool {
        self.domain.is_empty()
    }

    pub fn time(&self) -> Time {
        self.time
    }

    pub fn domain(&self) -> &str {
        &self.domain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_key_round_trip() {
        let time = Time::from_delta_since_windows_epoch(TimeDelta::seconds(1_700_000_000));
        let key = PermissionExpirationKey::from_time(time);
        assert!(key.is_time_key());
        assert_eq!(key.to_string(), "1700000000000000");
        assert_eq!(PermissionExpirationKey::from_string(&key.to_string()), key);
    }

    #[test]
    fn domain_key_round_trip_and_ordering() {
        let domain = PermissionExpirationKey::from_domain("example.com");
        assert!(!domain.is_time_key());
        assert_eq!(domain.time(), Time::max());
        assert_eq!(domain.to_string(), "example.com");
        assert_eq!(PermissionExpirationKey::from_string("example.com"), domain);
        // مفاتيح الوقت قبل النطاق، والنطاقات أبجديًا.
        let time = PermissionExpirationKey::from_time(Time::max());
        assert!(time < domain);
        assert!(
            PermissionExpirationKey::from_domain("a.com")
                < PermissionExpirationKey::from_domain("b.com")
        );
    }

    #[test]
    fn zero_and_garbage_are_domain_keys() {
        // "0" يحلَّل صفرًا فيكون وقتًا فارغًا فيقع للنطاق.
        assert!(!PermissionExpirationKey::from_string("0").is_time_key());
        assert!(!PermissionExpirationKey::from_string("12x").is_time_key());
        assert!(PermissionExpirationKey::from_string("-5").is_time_key());
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn empty_domain_debug_asserts() {
        // DCHECK في الأصل: إيقاف في debug فقط (بند 19).
        let _ = PermissionExpirationKey::from_domain("");
    }
}
