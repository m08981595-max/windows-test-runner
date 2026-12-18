// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لـ`components/brave_drm/brave_drm.mojom` من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وهدف `mojom("brave_drm")` في
//! `components/brave_drm/BUILD.gn` (`generate_blink = true`
//! وتصدير Blink بـ`CORE_EXPORT`). وحدة mojom الأصلية
//! `brave_drm.mojom` وتعليقها «Receives notifications about
//! DRM presence».
//!
//! نقل mojo وربط Blink والعارض (من يرسل الإشعار حين يطلب
//! الموقع `requestMediaKeySystemAccess`) عند حد الربط
//! بـChromium؛ هنا الواجهة باسمها الأصلي فقط (MEDIA-04).

/// يقابل واجهة mojom `BraveDRM` في `brave_drm.mojom`:
/// تتلقى إشعارات حضور DRM من العارض.
pub trait BraveDrm {
    /// يقابل `OnWidevineKeySystemAccessRequest()` في
    /// `brave_drm.mojom`: بلا وسائط وبلا رد، كما الأصل.
    /// تنفيذها في الأصل `BraveDrmTabHelper::
    /// OnWidevineKeySystemAccessRequest` (انظر
    /// [`crate::brave_drm_tab_helper`])، ولا تُستدعى إلا
    /// أثناء إرسال رسالة BraveDRM لأنها تحلّ الإطار المرسل
    /// من مجموعة المستقبِلات.
    fn on_widevine_key_system_access_request(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Counting {
        calls: usize,
    }

    impl BraveDrm for Counting {
        fn on_widevine_key_system_access_request(&mut self) {
            self.calls += 1;
        }
    }

    #[test]
    fn interface_has_the_single_notification() {
        let mut receiver = Counting::default();
        receiver.on_widevine_key_system_access_request();
        assert_eq!(receiver.calls, 1);
    }
}
