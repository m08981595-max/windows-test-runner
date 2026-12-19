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
    /// مسار ثنائي/بروفايل فاسد الشكل (فارغ/تحكم/نسبي).
    BadPath,
    /// منفذ SOCKS مخصص مميز/صفر الشكل.
    BadProxyPort,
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

    /// تحقق سطر جسر بقواعد كريت tor المترجمة نفسها
    /// (`IsValidBridgeLine`): حروف ASCII آمنة فقط،
    /// `[transport] host[:port] [fingerprint] [k=v ...]`.
    /// الصورة السابقة كانت تقبل أي كلمتين (`obfs4 evil`)
    /// وحروف تحكم غير الأسطر.
    pub fn valid_bridge_line(line: &str) -> bool {
        if line.is_empty()
            || line.len() > onyx_rust_tor::tor_utils::MAX_BRIDGE_LINE_LENGTH
            || !line
                .bytes()
                .all(|b| (b == b' ' || b.is_ascii_graphic()) && b != b'"' && b != b'\\')
        {
            return false;
        }
        fn identifier(token: &str) -> bool {
            !token.is_empty()
                && token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        }
        fn host_port(token: &str) -> bool {
            // [IPv6]:port أو host:port أو host وحده.
            let (host, port) = if let Some(after) = token.strip_prefix('[') {
                match after.split_once(']') {
                    Some((inside, tail)) => {
                        if inside.parse::<std::net::Ipv6Addr>().is_err() {
                            return false;
                        }
                        (inside, tail.strip_prefix(':'))
                    }
                    None => return false,
                }
            } else if let Some((h, p)) = token.rsplit_once(':') {
                if h.contains(':') {
                    return false;
                }
                (h, Some(p))
            } else {
                (token, None)
            };
            if let Some(port) = port {
                match port.parse::<u32>() {
                    Ok(v) if (1..=65535).contains(&v) => {}
                    _ => return false,
                }
            }
            if host.parse::<std::net::IpAddr>().is_ok() {
                return true;
            }
            // اسم مضيف: وسوم صالحة وفيه نقطة (جسر بلا نطاق
            // كامل لا معنى له) ولا IP رقمي فاسد.
            host.contains('.')
                && !host.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                && host.split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && !label.starts_with('-')
                        && !label.ends_with('-')
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
        }
        let mut tokens = line.split(' ').filter(|t| !t.is_empty());
        let Some(mut token) = tokens.next() else {
            return false;
        };
        if !token.contains([':', '.']) {
            if !identifier(token) {
                return false;
            }
            let Some(next) = tokens.next() else {
                return false;
            };
            token = next;
        }
        if !host_port(token) {
            return false;
        }
        let mut rest = tokens;
        if let Some(first) = rest.next() {
            let transport_arg = |t: &str| match t.split_once('=') {
                Some((key, value)) => identifier(key) && !value.is_empty(),
                None => false,
            };
            let is_fingerprint = first.len() == 40 && first.bytes().all(|b| b.is_ascii_hexdigit());
            if is_fingerprint {
                return rest.all(transport_arg);
            }
            return transport_arg(first) && rest.all(transport_arg);
        }
        true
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
        // مسار ثنائي مطلق الشكل بلا تحكم: نسبي عارٍ يعني
        // بحث PATH قابل للاختطاف عند المضيف.
        let path_ok = |path: &str| {
            !path.trim().is_empty()
                && path.len() <= 4096
                && !path.chars().any(|c| c.is_control())
                && (path.starts_with('/')
                    || path.starts_with("\\\\")
                    || (path.len() > 2
                        && path.as_bytes()[1] == b':'
                        && matches!(path.as_bytes()[2], b'/' | b'\\')))
        };
        if !path_ok(&binary) || !path_ok(profile_dir) {
            return Err(TorError::BadPath);
        }
        if bridges.len() > onyx_rust_tor::tor_utils::MAX_BRIDGE_LINES {
            return Err(TorError::TooManyBridges);
        }
        if bridges.iter().any(|b| !Self::valid_bridge_line(b)) {
            return Err(TorError::BadBridgeLine);
        }
        let mut deduped: Vec<String> = Vec::new();
        for bridge in bridges {
            if !deduped.contains(bridge) {
                deduped.push(bridge.clone());
            }
        }
        let bridges = &deduped[..];
        let port = if self.custom_proxy_port != 0 {
            // منفذ مميز (<1024) مرفوض ولو ضُبط الحقل مباشرة.
            if self.custom_proxy_port < 1024 {
                return Err(TorError::BadProxyPort);
            }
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
            "--ClientOnly".into(),
            "1".into(),
            "--SafeLogging".into(),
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
        let host = host.trim().trim_start_matches('[').trim_end_matches(']');
        if host.eq_ignore_ascii_case("localhost") || host.eq_ignore_ascii_case("localhost.") {
            return true;
        }
        host.parse::<std::net::IpAddr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false)
    }

    /// تحقق عنوان .onion v3 كاملًا: 56 حرف base32 تفكّ
    /// إلى مفتاح 32 + مجموع 2 + إصدار 3، والمجموع
    /// SHA3-256(".onion checksum"||key||version)[..2].
    /// الشكلي وحده كان يقبل `aaaa….onion` بمجموع فاسد.
    /// نطاق فرعي (`www.<56>.onion`) مقبول كما المتصفحات.
    pub fn valid_onion_v3(host: &str) -> bool {
        let host = host.trim().to_ascii_lowercase();
        let Some(name) = host.strip_suffix(".onion") else {
            return false;
        };
        let label = name.rsplit('.').next().unwrap_or("");
        if label.len() != 56 {
            return false;
        }
        // فك base32 (RFC 4648 بلا حشو، أبجدية a-z2-7).
        let mut decoded = Vec::with_capacity(35);
        let mut buffer: u32 = 0;
        let mut bits = 0u32;
        for b in label.bytes() {
            let value = match b {
                b'a'..=b'z' => u32::from(b - b'a'),
                b'2'..=b'7' => u32::from(b - b'2') + 26,
                _ => return false,
            };
            buffer = (buffer << 5) | value;
            bits += 5;
            if bits >= 8 {
                bits -= 8;
                decoded.push((buffer >> bits) as u8);
            }
        }
        if decoded.len() != 35 || decoded[34] != 3 {
            return false;
        }
        let mut material = b".onion checksum".to_vec();
        material.extend_from_slice(&decoded[..32]);
        material.push(3);
        let checksum = crate::crypto::sha3_256(&material);
        checksum[..2] == decoded[32..34]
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
            .launch_plan(
                "/tmp/tor-profile",
                &["obfs4 192.0.2.1:443 0123456789ABCDEF0123456789ABCDEF01234567".into()],
            )
            .unwrap();
        assert_eq!(plan.socks_port, 9050);
        assert!(plan.args.iter().any(|a| a == "127.0.0.1:9050"));
        assert_eq!(
            tor.launch_plan("/tmp/p", &["bad; rm -rf".into()]),
            Err(TorError::BadBridgeLine)
        );
        assert!(TorService::proxy_allowed("127.0.0.1"));
        assert!(!TorService::proxy_allowed("203.0.113.1"));
        // عنوان v3 حقيقي المجموع (مفتاح صفري محسوب)،
        // والشكلي وحده بمجموع فاسد مرفوض الآن.
        assert!(!TorService::valid_onion_v3(&format!(
            "{}.onion",
            "a".repeat(56)
        )));
        assert!(!TorService::valid_onion_v3("short.onion"));
    }
    #[test]
    fn onion_checksum_bridge_rules_and_paths() {
        // مفتاح عام صفري بمجموع v3 محسوب صحيحًا.
        let onion = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaam2dqd.onion";
        assert!(TorService::valid_onion_v3(onion));
        assert!(TorService::valid_onion_v3(&format!("www.{onion}")));
        // قلب حرف أخير يكسر المجموع/الإصدار.
        assert!(!TorService::valid_onion_v3(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaam2dqe.onion"
        ));
        // جسور: شكل كامل فقط.
        assert!(TorService::valid_bridge_line(
            "obfs4 192.0.2.1:443 0123456789ABCDEF0123456789ABCDEF01234567 cert=abc iat-mode=0"
        ));
        assert!(TorService::valid_bridge_line("192.0.2.1:9001"));
        for bad in [
            "obfs4 evil",
            "obfs4 999.1.1.1:443",
            "obfs4 192.0.2.1:0",
            "obfs4 192.0.2.1:443 notafingerprint",
            "obfs4 192.0.2.1:443 cert=",
            "-oProxyCommand=evil 192.0.2.1:443",
        ] {
            assert!(!TorService::valid_bridge_line(bad), "{bad}");
        }
        // مسارات نسبية ومنفذ مميز مرفوضة.
        let mut tor = TorService::new();
        tor.binary_path = Some("tor".into());
        assert_eq!(tor.launch_plan("/tmp/p", &[]), Err(TorError::BadPath));
        tor.binary_path = Some("/opt/onyx/tor".into());
        assert_eq!(
            tor.launch_plan("relative/profile", &[]),
            Err(TorError::BadPath)
        );
        tor.custom_proxy_port = 80;
        assert_eq!(tor.launch_plan("/tmp/p", &[]), Err(TorError::BadProxyPort));
        tor.custom_proxy_port = 0;
        let plan = tor.launch_plan("/tmp/p", &[]).unwrap();
        assert!(plan.args.iter().any(|a| a == "--ClientOnly"));
        assert!(TorService::proxy_allowed("127.0.0.2"));
        assert!(TorService::proxy_allowed("[::1]"));
        assert!(!TorService::proxy_allowed("0.0.0.0"));
    }
}
