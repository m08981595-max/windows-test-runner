//! Tor — مقابلنا: نافذة خاصة ببروفايل معزول وعميل Tor
//! محلي وجسور و.onion، بلا خادم خاص بنا أساسًا (شبكة
//! Tor عامة). هنا خطة إطلاق وتحقق محليان مختبران؛
//! تشغيل العملية وحزم العميل عند المضيف/محدّث مكوناتنا.
//! منفذ البروكسي وحدود الجسور من كريت tor الحالي.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorLaunchPlan {
    pub binary_path: String,
    pub args: Vec<String>,
    pub socks_port: u16,
    pub profile_dir: String,
    pub bridges: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TorError {
    BinaryNotConfigured,
    BadBridgeLine,
    TooManyBridges,
    NonLocalProxy,
}

pub struct TorService {
    pub binary_path: Option<String>,
    pub custom_proxy_port: u16,
}

impl Default for TorService {
    fn default() -> Self {
        Self::new()
    }
}

impl TorService {
    pub fn new() -> Self {
        Self {
            binary_path: None,
            custom_proxy_port: 0,
        }
    }

    /// منفذ بروكسي مخصص بقرار كريت tor المترجم.
    pub fn set_custom_proxy_port(&mut self, stored: i32) {
        self.custom_proxy_port = onyx_rust_tor::tor_utils::get_custom_proxy_port(stored);
    }

    /// تحقق سطر جسر ضد حقن أوامر التحكم: طول وحدود
    /// الكريت الحالي، وبلا أسطر/فواصل أوامر.
    pub fn valid_bridge_line(line: &str) -> bool {
        !line.is_empty()
            && line.len() <= onyx_rust_tor::tor_utils::MAX_BRIDGE_LINE_LENGTH
            && !line.contains(['\n', '\r', ';', '"', '\''])
            && line.split_whitespace().count() >= 2
    }

    /// خطة إطلاق ببروفايل معزول وSOCKS محلي فقط؛ لا
    /// عملية تُطلق هنا.
    pub fn launch_plan(
        &self,
        profile_dir: &str,
        bridges: &[String],
    ) -> Result<TorLaunchPlan, TorError> {
        let binary = self
            .binary_path
            .clone()
            .ok_or(TorError::BinaryNotConfigured)?;
        if bridges.len() > onyx_rust_tor::tor_utils::MAX_BRIDGE_LINES {
            return Err(TorError::TooManyBridges);
        }
        if bridges.iter().any(|b| !Self::valid_bridge_line(b)) {
            return Err(TorError::BadBridgeLine);
        }
        let port = if self.custom_proxy_port != 0 {
            self.custom_proxy_port
        } else {
            9050
        };
        let mut args = vec![
            "--SocksPort".into(),
            format!("127.0.0.1:{port}"),
            "--DataDirectory".into(),
            profile_dir.into(),
            "--SafeSocks".into(),
            "1".into(),
        ];
        if !bridges.is_empty() {
            args.push("--UseBridges".into());
            args.push("1".into());
            for bridge in bridges {
                args.push("--Bridge".into());
                args.push(bridge.clone());
            }
        }
        Ok(TorLaunchPlan {
            binary_path: binary,
            args,
            socks_port: port,
            profile_dir: profile_dir.into(),
            bridges: bridges.to_vec(),
        })
    }

    /// بروكسي Tor يجب أن يكون محليًا؛ غير المحلي غير
    /// المشفر مرفوض.
    pub fn proxy_allowed(host: &str) -> bool {
        matches!(host, "127.0.0.1" | "localhost" | "::1")
    }

    /// تحقق عنوان .onion v3 الشكلي (56 حرف base32).
    pub fn valid_onion_v3(host: &str) -> bool {
        let Some(name) = host.strip_suffix(".onion") else {
            return false;
        };
        name.len() == 56
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
    }

    /// إغلاق النافذة: خطة مسح البروفايل المعزول وقتل
    /// العملية عند المضيف.
    pub fn teardown_plan(plan: &TorLaunchPlan) -> Vec<String> {
        vec![
            "terminate-tor-process".into(),
            format!("wipe-profile:{}", plan.profile_dir),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_plan_bridges_onion_and_proxy() {
        let mut tor = TorService::new();
        assert_eq!(
            tor.launch_plan("/tmp/tor-profile", &[]),
            Err(TorError::BinaryNotConfigured)
        );
        tor.binary_path = Some("/opt/onyx/tor".into());
        let plan = tor
            .launch_plan("/tmp/tor-profile", &["obfs4 192.0.2.1:443 ABCDEF".into()])
            .unwrap();
        assert_eq!(plan.socks_port, 9050);
        assert!(plan.args.iter().any(|a| a == "127.0.0.1:9050"));
        assert_eq!(
            tor.launch_plan("/tmp/p", &["bad; rm -rf".into()]),
            Err(TorError::BadBridgeLine)
        );
        assert!(TorService::proxy_allowed("127.0.0.1"));
        assert!(!TorService::proxy_allowed("203.0.113.1"));
        let onion = format!("{}.onion", "a".repeat(56));
        assert!(TorService::valid_onion_v3(&onion));
        assert!(!TorService::valid_onion_v3("short.onion"));
    }
}
