//! VPN — مقابلنا الخاص: لوحة اتصال واختيار منطقة وحالة
//! بنفس استعمال الأصل، باعتماد اشتراك من حسابنا ومناطق
//! من تهيئتنا. هنا آلة حالة وبروتوكول اعتماد محليان
//! مختبران؛ نفق فعلي وخوادم مناطق وخدمة نظام Windows
//! بنية تشغيل وقرار كلفة/بلدان لاحق لا ادعاء هنا.
//! قرارات التفعيل/WireGuard من كريت vpn الحالي.

use crate::bounded_text;
use crate::crypto::{ct_eq, derive_key, framed_material, hex, hmac_sha256};

pub const MAX_REGIONS: usize = 256;
/// أدنى إنتروبيا جهاز لاعتماد اتصال.
pub const MIN_DEVICE_ENTROPY_BYTES: usize = 32;
pub const CREDENTIAL_TTL_SECS: i64 = 30 * 24 * 3600;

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
    /// إنتروبيا جهاز أقصر من الحد: اعتماد متوقع مرفوض.
    WeakEntropy,
    /// اعتماد منتهٍ أو لمنطقة أخرى أو بصمة لا تطابق.
    BadCredential,
}

/// اعتماد اتصال محدود: مفاتيح الجهاز تولد عنده ولا
/// تغادره؛ الخادم يرى المفتاح العام فقط. حدّ صريح:
/// اشتقاق المفتاح العام هنا بصمة للمقابل المحلي، والنفق
/// الحقيقي يحتاج WireGuard فعليًا عند المضيف.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCredential {
    pub public_key_hex: String,
    pub expires_at: i64,
    /// المنطقة التي صدر لها الاعتماد؛ لا يصلح لغيرها.
    pub region_id: String,
}

pub struct VpnService {
    regions: Vec<Region>,
    pub state: VpnState,
    pub kill_switch: bool,
    pub dns_protection: bool,
    /// إعدادات بافتراضات تسجيل الأصل
    /// (`components/brave_vpn/common/brave_vpn_utils.cc`):
    /// `kBraveVPNWireguardEnabled` ‏false،
    /// `kBraveVPNWireguardAllowLanTraffic` ‏true،
    /// `kBraveVPNSmartProxyRoutingEnabled` ‏true،
    /// `kBraveVPNOnDemandEnabled` ‏false (macOS في الأصل)،
    /// `kBraveVPNShowButton` ‏true.
    pub wireguard_enabled: bool,
    pub allow_lan_traffic: bool,
    pub smart_proxy_routing: bool,
    pub on_demand: bool,
    pub show_button: bool,
    /// هل المستخدم قصد الاتصال (متصل/يحاول)؟ kill-switch
    /// يحجب عند سقوط نفق مقصود، لا بعد قطع متعمد.
    intended_connected: bool,
    connected_region: Option<String>,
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
            wireguard_enabled: false,
            allow_lan_traffic: true,
            smart_proxy_routing: true,
            on_demand: false,
            show_button: true,
            intended_connected: false,
            connected_region: None,
        }
    }

    /// مناطق خدمتنا من التهيئة فقط؛ لا مناطق مخترعة.
    pub fn configure_regions(&mut self, regions: Vec<Region>) {
        let mut seen = std::collections::BTreeSet::new();
        self.regions = regions
            .into_iter()
            .filter(|r| {
                bounded_text(&r.id, 64, false)
                    && !r.id.trim().is_empty()
                    && bounded_text(&r.name, 128, false)
                    && bounded_text(&r.country, 64, false)
                    && seen.insert(r.id.clone())
            })
            .take(MAX_REGIONS)
            .collect();
        // منطقة متصلة حُذفت من التهيئة: لا حالة «متصل»
        // لمنطقة لم تعد موجودة.
        if let Some(current) = &self.connected_region {
            if !self.regions.iter().any(|r| &r.id == current) {
                self.connected_region = None;
                self.intended_connected = false;
                self.state = VpnState::Disconnected;
            }
        }
    }
    pub fn connected_region(&self) -> Option<&str> {
        self.connected_region.as_deref()
    }
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// تفعيل الميزة بقرار كريت vpn المترجم لمنصة البناء.
    pub fn feature_enabled(policy_managed: bool, policy_value: bool) -> bool {
        Self::feature_enabled_full(policy_managed, policy_managed, policy_value)
    }

    /// الصورة الكاملة: وجود pref السياسة وإدارتها وقيمتها
    /// مدخلات منفصلة كما كريت vpn (المختصرة أعلاه تفترض
    /// وجودها عند إدارتها فقط).
    pub fn feature_enabled_full(
        policy_pref_exists: bool,
        policy_is_managed: bool,
        policy_value: bool,
    ) -> bool {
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
            policy_pref_exists,
            policy_is_managed,
            policy_value,
        )
    }

    pub fn issue_credential(
        &self,
        device_entropy: &[u8],
        entitled: bool,
        region_id: &str,
        now: i64,
    ) -> Result<DeviceCredential, VpnError> {
        if !entitled {
            return Err(VpnError::NotEntitled);
        }
        if device_entropy.len() < MIN_DEVICE_ENTROPY_BYTES {
            return Err(VpnError::WeakEntropy);
        }
        if self.regions.is_empty() {
            return Err(VpnError::NoRegionsConfigured);
        }
        if !self.regions.iter().any(|r| r.id == region_id) {
            return Err(VpnError::UnknownRegion);
        }
        let expires_at = now
            .checked_add(CREDENTIAL_TTL_SECS)
            .ok_or(VpnError::BadCredential)?;
        Ok(DeviceCredential {
            public_key_hex: hex(&derive_key(
                device_entropy,
                &format!("onyx-vpn/device-public/{region_id}"),
            )),
            expires_at,
            region_id: region_id.into(),
        })
    }

    /// تحقق اعتماد عند الاتصال: منطقة مطابقة وانتهاء
    /// مستقبلي وبصمة مفتاح عام بالشكل المتوقع. (التحقق
    /// التشفيري الكامل WireGuard عند المضيف/الخادم.)
    pub fn verify_credential(
        &self,
        cred: &DeviceCredential,
        region_id: &str,
        now: i64,
    ) -> Result<(), VpnError> {
        if cred.region_id != region_id || now >= cred.expires_at {
            return Err(VpnError::BadCredential);
        }
        let key = crate::crypto::unhex(&cred.public_key_hex).ok_or(VpnError::BadCredential)?;
        if key.len() != 32 || key.iter().all(|b| *b == 0) {
            return Err(VpnError::BadCredential);
        }
        Ok(())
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
            self.state = VpnState::Error("unknown-region");
            return Err(VpnError::UnknownRegion);
        }
        self.intended_connected = true;
        self.state = VpnState::Connecting;
        self.state = VpnState::Connected;
        self.connected_region = Some(region_id.into());
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.state = VpnState::Disconnecting;
        self.state = VpnState::Disconnected;
        self.intended_connected = false;
        self.connected_region = None;
    }

    /// سقوط نفق غير متعمد: الحالة خطأ والقصد باقٍ،
    /// فيعمل kill-switch حتى قطع متعمد أو إعادة اتصال.
    pub fn tunnel_dropped(&mut self) {
        if self.intended_connected {
            self.state = VpnState::Error("tunnel-dropped");
        }
    }

    /// قرار تسرب عند سقوط النفق: kill-switch يمنع الترافيك
    /// بدل تسريبه، وحماية DNS تمنع حلًا خارج النفق.
    pub fn traffic_allowed(&self, tunnel_up: bool) -> bool {
        // بلا قصد اتصال (قطع متعمد/لم يتصل) الترافيك
        // العادي مسموح؛ الحجب لسقوط نفق مقصود فقط.
        tunnel_up || !self.intended_connected || !self.kill_switch
    }
    pub fn dns_allowed_outside_tunnel(&self) -> bool {
        !self.intended_connected || !self.dns_protection
    }

    /// حركة الشبكة المحلية عند سقوط نفق مقصود:
    /// `kBraveVPNWireguardAllowLanTraffic` (افتراضيه true
    /// في الأصل) يسمح بها رغم kill-switch؛ إطفاؤه يجعلها
    /// كأي ترافيك آخر محجوب.
    pub fn lan_traffic_allowed(&self, tunnel_up: bool) -> bool {
        self.allow_lan_traffic || self.traffic_allowed(tunnel_up)
    }

    /// بصمة اعتماد للسجل بلا مفتاح خاص.
    pub fn credential_fingerprint(cred: &DeviceCredential) -> String {
        // مادة مفصولة تشمل المنطقة والانتهاء: بصمة اعتماد
        // لا تصلح لاعتماد آخر بمنطقة/أجل مختلفين.
        let material = framed_material(
            "onyx-vpn/credential-fingerprint",
            &[
                cred.public_key_hex.as_bytes(),
                cred.region_id.as_bytes(),
                &cred.expires_at.to_be_bytes(),
            ],
        );
        hex(&hmac_sha256(b"onyx-vpn", &material)[..8])
    }
    /// مقارنة بصمات ثابتة الزمن عند حد السجل/الخادم.
    pub fn fingerprint_matches(cred: &DeviceCredential, fingerprint_hex: &str) -> bool {
        ct_eq(
            Self::credential_fingerprint(cred).as_bytes(),
            fingerprint_hex.as_bytes(),
        )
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
        // قبل أي اتصال مقصود: ترافيك عادي مسموح.
        assert!(vpn.traffic_allowed(false));
        vpn.connect("eu", true, false).unwrap();
        assert_eq!(vpn.state, VpnState::Connected);
        assert_eq!(vpn.connected_region(), Some("eu"));
        assert!(!vpn.traffic_allowed(false));
        assert!(!vpn.dns_allowed_outside_tunnel());
        vpn.tunnel_dropped();
        assert!(!vpn.traffic_allowed(false));
        vpn.disconnect();
        assert_eq!(vpn.state, VpnState::Disconnected);
        // قطع متعمد يرفع الحجب.
        assert!(vpn.traffic_allowed(false));
        assert_eq!(
            vpn.issue_credential(b"e", false, "eu", 0),
            Err(VpnError::NotEntitled)
        );
        // إنتروبيا قصيرة كانت تصدر اعتمادًا متوقعًا.
        assert_eq!(
            vpn.issue_credential(b"e", true, "eu", 0),
            Err(VpnError::WeakEntropy)
        );
        let cred = vpn.issue_credential(&[7u8; 32], true, "eu", 0).unwrap();
        assert!(vpn.verify_credential(&cred, "eu", 100).is_ok());
        assert_eq!(
            vpn.verify_credential(&cred, "us", 100),
            Err(VpnError::BadCredential)
        );
        assert_eq!(
            vpn.verify_credential(&cred, "eu", cred.expires_at),
            Err(VpnError::BadCredential)
        );
        assert!(VpnService::fingerprint_matches(
            &cred,
            &VpnService::credential_fingerprint(&cred)
        ));
    }

    #[test]
    fn team11_registration_defaults_match_reference() {
        // brave_vpn_utils.cc: wireguard/on-demand false،
        // allow-lan/smart-proxy/show-button true.
        let mut v = VpnService::new();
        assert!(!v.wireguard_enabled && !v.on_demand);
        assert!(v.allow_lan_traffic && v.smart_proxy_routing && v.show_button);
        // سقوط نفق مقصود: LAN مسموحة بافتراضي الأصل،
        // ومحجوبة عند إطفاء الإعداد مع kill-switch.
        v.intended_connected = true;
        assert!(!v.traffic_allowed(false) && v.lan_traffic_allowed(false));
        v.allow_lan_traffic = false;
        assert!(!v.lan_traffic_allowed(false));
    }
}
