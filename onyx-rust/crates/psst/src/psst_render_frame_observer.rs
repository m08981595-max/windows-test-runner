/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مراقب إطار عرض PSST — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/renderer/psst_render_frame_observer.h`
//! - `components/psst/renderer/psst_render_frame_observer.cc`
//!
//! المترجم هنا قرار `DidCreateScriptContext` وحقله؛ ربط
//! `content::RenderFrameObserver` وV8 حدود Chromium (عيب
//! PSST-09)، و`OnDestruct` في الأصل `delete this` يقابله إسقاط
//! Rust. لا اختبارات أصلية ولا إيقاف فوري في هذا الملف: غياب
//! الإطار أو اختلاف العالم عودة عادية كما الأصل.

use crate::psst_js_handler::{install, InstallDecision};

/// `class PsstRenderFrameObserver : public
/// content::RenderFrameObserver` — تعليق الأصل: يثبت واجهة
/// تسجيل سكربتات PSST في العالم المعزول الذي يعمل فيه سكربتا
/// المستخدم والسياسة، ولا مكان آخر.
pub struct PsstRenderFrameObserver {
    isolated_world_id: i32,
}

impl PsstRenderFrameObserver {
    /// المنشئ: `RenderFrameObserver(render_frame)` حدّي و
    /// `isolated_world_id_(isolated_world_id)`.
    pub fn new(isolated_world_id: i32) -> Self {
        Self { isolated_world_id }
    }

    /// `DidCreateScriptContext(context, world_id)` بفرع الأصل:
    /// تعليقه أن الإطارات الفرعية لا تُرشّح، فسكربت السياسة قد
    /// يتنقل داخل إطارات ويعمل فيها وسجلاتها منسوبة لكل إطار.
    /// مداخل السياق الحدّية تمرر إلى `PsstJSHandler::Install`.
    pub fn did_create_script_context(
        &self,
        render_frame_present: bool,
        world_id: i32,
        context_is_empty: bool,
        native_object_already_defined: bool,
        define_property_succeeds: bool,
    ) -> Option<InstallDecision> {
        if !render_frame_present || self.isolated_world_id != world_id {
            return None;
        }
        Some(install(
            render_frame_present,
            context_is_empty,
            native_object_already_defined,
            define_property_succeeds,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ فرع العالم المعزول كما الأصل.
    #[test]
    fn did_create_script_context_branches() {
        let observer = PsstRenderFrameObserver::new(7);
        assert_eq!(
            observer.did_create_script_context(false, 7, false, false, true),
            None
        );
        assert_eq!(
            observer.did_create_script_context(true, 8, false, false, true),
            None
        );
        assert_eq!(
            observer.did_create_script_context(true, 7, false, false, true),
            Some(InstallDecision::InstallAndRunBootstrap)
        );
    }
}
