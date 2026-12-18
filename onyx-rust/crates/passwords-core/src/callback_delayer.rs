// Copyright 2018 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تأخير رد النداء في إعدادات كلمات مرور Android —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/password_manager/android/java/src/org/chromium/chrome/browser/password_manager/settings/CallbackDelayer.java`
//! - `browser/password_manager/android/java/src/org/chromium/chrome/browser/password_manager/settings/TimedCallbackDelayer.java`
//!
//! الواجهة وتنفيذها المؤقّت بترتيب الأصل حرفيًا: التأخير
//! ثابت بالمللي ثانية ويُسلَّم إلى `Handler.postDelayed`.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على التفويض والتأكيد كما هما، ببديل حد.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `android.os.Handler` وبناؤه بلا وسيط وجدولة Android:
//!   حد [`Handler`] بالعملية المستدعاة فقط (PWD-16).
//! - `assert delayMillis >= 0` في Java يعمل فقط بتفعيل
//!   التأكيدات؛ يقابله `debug_assert!` هنا، واختباره
//!   `should_panic` في debug فقط كما سلوك التأكيد.

/// حد `android.os.Handler` بقدر ما يستدعيه هذا الملف.
pub trait Handler {
    /// يقابل `mHandler.postDelayed(callback, delayMillis)`.
    fn post_delayed(&self, callback: Box<dyn FnOnce()>, delay_millis: i64);
}

// An interface for delaying running of callbacks.
/// يقابل واجهة `CallbackDelayer`.
pub trait CallbackDelayer {
    // Run a callback after a delay specific to a particular implementation. The callback is always
    // run asynchronously.
    //
    // @param callback The callback to be run.
    /// يقابل `delay(callback)`.
    fn delay(&self, callback: Box<dyn FnOnce()>);
}

// An implementation of CallbackDelayer which runs callbacks after a fixed time delay.
/// يقابل `TimedCallbackDelayer` النهائية في الأصل.
pub struct TimedCallbackDelayer {
    // The Handler used to delay the callbacks.
    handler: Box<dyn Handler>,
    // How long to delay callbacks, in milliseconds.
    delay_millis: i64,
}

impl TimedCallbackDelayer {
    // Constructs a delayer which posts callbacks with a fixed time delay.
    //
    // @param delayMillis The common delay of the callbacks, in milliseconds.
    /// يقابل المنشئ `(delayMillis)`؛ الـ`Handler` يصل من
    /// حد الربط لأن بناءه في Android.
    pub fn new(handler: Box<dyn Handler>, delay_millis: i64) -> Self {
        debug_assert!(delay_millis >= 0);
        TimedCallbackDelayer {
            handler,
            delay_millis,
        }
    }
}

impl CallbackDelayer for TimedCallbackDelayer {
    fn delay(&self, callback: Box<dyn FnOnce()>) {
        self.handler.post_delayed(callback, self.delay_millis);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    type PostedCallback = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

    struct FakeHandler {
        posted_delay_millis: Rc<Cell<Option<i64>>>,
        posted_callback: PostedCallback,
    }

    impl Handler for FakeHandler {
        fn post_delayed(&self, callback: Box<dyn FnOnce()>, delay_millis: i64) {
            self.posted_delay_millis.set(Some(delay_millis));
            *self.posted_callback.borrow_mut() = Some(callback);
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على أن `delay` يسلّم رد
    /// النداء والتأخير الثابت إلى الـ`Handler` كما هما.
    #[test]
    fn delay_posts_callback_with_fixed_delay() {
        let posted_delay_millis = Rc::new(Cell::new(None));
        let posted_callback = Rc::new(RefCell::new(None));
        let delayer = TimedCallbackDelayer::new(
            Box::new(FakeHandler {
                posted_delay_millis: Rc::clone(&posted_delay_millis),
                posted_callback: Rc::clone(&posted_callback),
            }),
            250,
        );
        let ran = Rc::new(Cell::new(false));
        let ran_clone = Rc::clone(&ran);
        delayer.delay(Box::new(move || ran_clone.set(true)));
        assert_eq!(posted_delay_millis.get(), Some(250));
        assert!(!ran.get());
        let callback = posted_callback.borrow_mut().take().expect("posted");
        callback();
        assert!(ran.get());
    }

    /// تأكيد Java `assert delayMillis >= 0` يقابله
    /// `debug_assert!`: إيقاف فوري في debug فقط.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn negative_delay_debug_asserts() {
        let handler = FakeHandler {
            posted_delay_millis: Rc::new(Cell::new(None)),
            posted_callback: Rc::new(RefCell::new(None)),
        };
        let _ = TimedCallbackDelayer::new(Box::new(handler), -1);
    }
}
