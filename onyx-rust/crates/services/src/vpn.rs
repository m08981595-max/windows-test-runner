//! VPN — مقابلنا الخاص: لوحة اتصال واختيار منطقة وحالة
//! بنفس استعمال الأصل، باعتماد اشتراك من حسابنا ومناطق
//! من تهيئتنا. هنا آلة حالة وبروتوكول اعتماد محليان
//! مختبران؛ نفق فعلي وخوادم مناطق وخدمة نظام Windows
//! بنية تشغيل وقرار كلفة/بلدان لاحق لا ادعاء هنا.
//! قرارات التفعيل/WireGuard من كريت vpn الحالي.

use crate::crypto::{derive_key, hex, hmac_sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub id: String,
    pub name: String,
    pub country: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpnState {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Error(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpnError {
    NotEntitled,
    UnknownRegion,
    NoRegionsConfigured,
    DisabledByPolicy,
}

/// اعتماد اتصال محدود: مفاتيح الجهاز تولد عنده ولا
/// تغادره؛ الخادم يرى المفتاح العام فقط. حدّ صريح:
/// اشتقاق المفتاح العام هنا بصمة للمقابل المحلي، والنفق
/// الحقيقي يحتاج WireGuard فعليًا عند المضيف.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCredential {
    pub public_key_hex: String,
    pub expires_at: i64,
}

pub struct VpnService {
    regions: Vec<Region>,
    pub state: VpnState,
    pub kill_switch: bool,
    pub dns_protection: bool,
}

impl Default for VpnService {
    fn default() -> Self {
        Self::new()
    }
}

impl VpnService {
    pub fn new() -> Self {
        Self {
            regions: Vec::new(),
            state: VpnState::Disconnected,
            kill_switch: true,
            dns_protection: true,
        }
    }

    /// مناطق خدمتنا من التهيئة فقط؛ لا مناطق مخترعة.
    pub fn configure_regions(&mut self, regions: Vec<Region>) {
        self.regions = regions;
    }
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// تفعيل الميزة بقرار كريت vpn المترجم لمنصة البناء.
    pub fn feature_enabled(policy_managed: bool, policy_value: bool) -> bool {
        let platform = if cfg!(target_os = "windows") {
            onyx_rust_vpn::Platform::Windows
        } else if cfg!(target_os = "macos") {
            onyx_rust_vpn::Platform::MacOs
        } else if cfg!(target_os = "linux") {
            onyx_rust_vpn::Platform::Linux
        } else {
            onyx_rust_vpn::Platform::Other
        };
        onyx_rust_vpn::is_enabled(
            platform,
            onyx_rust_vpn::VpnFeatures::defaults(platform),
            policy_managed,
            policy_managed,
            policy_value,
        )
    }

    pub fn issue_credential(
        &self,
        device_entropy: &[u8],
        entitled: bool,
        now: i64,
    ) -> Result<DeviceCredential, VpnError> {
        if !entitled {
            return Err(VpnError::NotEntitled);
        }
        Ok(DeviceCredential {
            public_key_hex: hex(&derive_key(device_entropy, "onyx-vpn/device-public")),
            expires_at: now + 30 * 24 * 3600,
        })
    }

    /// اتصال: استحقاق + منطقة مهيأة + سياسة. النجاح هنا
    /// انتقال حالة للمقابل المحلي؛ النفق عند المضيف.
    pub fn connect(
        &mut self,
        region_id: &str,
        entitled: bool,
        policy_disabled: bool,
    ) -> Result<(), VpnError> {
        if policy_disabled {
            self.state = VpnState::Error("disabled-by-policy");
            return Err(VpnError::DisabledByPolicy);
        }
        if !entitled {
            self.state = VpnState::Error("not-entitled");
            return Err(VpnError::NotEntitled);
        }
        if self.regions.is_empty() {
            self.state = VpnState::Error("no-regions");
            return Err(VpnError::NoRegionsConfigured);
        }
        if !self.regions.iter().any(|r| r.id == region_id) {
            return Err(VpnError::UnknownRegion);
        }
        self.state = VpnState::Connecting;
        self.state = VpnState::Connected;
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.state = VpnState::Disconnecting;
        self.state = VpnState::Disconnected;
    }

    /// قرار تسرب عند سقوط النفق: kill-switch يمنع الترافيك
    /// بدل تسريبه، وحماية DNS تمنع حلًا خارج النفق.
    pub fn traffic_allowed(&self, tunnel_up: bool) -> bool {
        tunnel_up || !self.kill_switch
    }
    pub fn dns_allowed_outside_tunnel(&self) -> bool {
        !self.dns_protection
    }

    /// بصمة اعتماد للسجل بلا مفتاح خاص.
    pub fn credential_fingerprint(cred: &DeviceCredential) -> String {
        hex(&hmac_sha256(b"onyx-vpn", cred.public_key_hex.as_bytes())[..8])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entitlement_regions_state_and_kill_switch() {
        let mut vpn = VpnService::new();
        assert_eq!(
            vpn.connect("eu", true, false),
            Err(VpnError::NoRegionsConfigured)
        );
        vpn.configure_regions(vec![Region {
            id: "eu".into(),
            name: "Europe".into(),
            country: "DE".into(),
        }]);
        assert_eq!(vpn.connect("eu", false, false), Err(VpnError::NotEntitled));
        assert_eq!(vpn.connect("xx", true, false), Err(VpnError::UnknownRegion));
        vpn.connect("eu", true, false).unwrap();
        assert_eq!(vpn.state, VpnState::Connected);
        assert!(!vpn.traffic_allowed(false));
        assert!(!vpn.dns_allowed_outside_tunnel());
        vpn.disconnect();
        assert_eq!(vpn.state, VpnState::Disconnected);
        assert!(vpn.issue_credential(b"e", false, 0).is_err());
        assert!(vpn.issue_credential(b"e", true, 0).is_ok());
    }
}
