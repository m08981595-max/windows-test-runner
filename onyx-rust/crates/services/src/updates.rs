//! Updates — مقابلنا الخاص: قناة إصدار ومكونات موقعة
//! بمفاتيحنا، تحقق بصمة قبل التثبيت، تثبيت ذري ورجوع.
//! هنا منطق بيان/تحقق/تثبيت محلي مختبر؛ استضافة التوزيع
//! ومفتاح توقيع عام غير متماثل قرار تشغيل لاحق — توقيع
//! HMAC هنا سلامة قناة محلية لا توقيع إصدار عام، ويُقال
//! ذلك صراحة. طلب التحديث مقلّل البيانات كما درس الأصل.

use crate::crypto::{ct_eq, hex, hmac_sha256, sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub component: String,
    pub version: String,
    pub channel: Channel,
    pub size: u64,
    pub sha256_hex: String,
    pub signature_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateError {
    BadSignature,
    HashMismatch,
    SizeMismatch,
    NotNewer,
    WrongChannel,
    UnknownComponent,
}

pub fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |v: &str| -> Vec<u64> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    let (a, b) = (parse(a), parse(b));
    for i in 0..a.len().max(b.len()) {
        match a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0)) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

fn manifest_material(m: &Manifest) -> Vec<u8> {
    format!(
        "{}|{}|{:?}|{}|{}",
        m.component, m.version, m.channel, m.size, m.sha256_hex
    )
    .into_bytes()
}

/// توقيع بيان بمفتاح قناتنا (محلي/قناة موثوقة).
pub fn sign_manifest(key: &[u8], mut manifest: Manifest) -> Manifest {
    manifest.signature_hex = hex(&hmac_sha256(key, &manifest_material(&manifest)));
    manifest
}

pub fn verify_manifest(key: &[u8], manifest: &Manifest) -> Result<(), UpdateError> {
    let expected = hex(&hmac_sha256(key, &manifest_material(manifest)));
    if ct_eq(expected.as_bytes(), manifest.signature_hex.as_bytes()) {
        Ok(())
    } else {
        Err(UpdateError::BadSignature)
    }
}

/// طلب تحديث مقلّل: مكوّن وإصدار وقناة فقط، لا معرّف جهاز.
pub fn update_request_body(component: &str, current_version: &str, channel: Channel) -> Vec<u8> {
    format!(
        "{{\"component\":\"{}\",\"version\":\"{}\",\"channel\":\"{}\"}}",
        crate::json_escape(component),
        crate::json_escape(current_version),
        match channel {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    )
    .into_bytes()
}

/// مخزن مكونات محلي بتثبيت ذري ورجوع للإصدار السابق.
#[derive(Default)]
pub struct ComponentStore {
    current: BTreeMap<String, (String, Vec<u8>)>,
    previous: BTreeMap<String, (String, Vec<u8>)>,
}

impl ComponentStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn install(
        &mut self,
        key: &[u8],
        manifest: &Manifest,
        payload: &[u8],
        channel: Channel,
    ) -> Result<(), UpdateError> {
        if manifest.channel != channel {
            return Err(UpdateError::WrongChannel);
        }
        verify_manifest(key, manifest)?;
        if payload.len() as u64 != manifest.size {
            return Err(UpdateError::SizeMismatch);
        }
        if hex(&sha256(payload)) != manifest.sha256_hex {
            return Err(UpdateError::HashMismatch);
        }
        if let Some((current_version, _)) = self.current.get(&manifest.component) {
            if version_cmp(&manifest.version, current_version) != std::cmp::Ordering::Greater {
                return Err(UpdateError::NotNewer);
            }
            let old = self.current.remove(&manifest.component).unwrap();
            self.previous.insert(manifest.component.clone(), old);
        }
        self.current.insert(
            manifest.component.clone(),
            (manifest.version.clone(), payload.to_vec()),
        );
        Ok(())
    }

    pub fn version(&self, component: &str) -> Option<&str> {
        self.current.get(component).map(|(v, _)| v.as_str())
    }

    pub fn rollback(&mut self, component: &str) -> Result<(), UpdateError> {
        let prev = self
            .previous
            .remove(component)
            .ok_or(UpdateError::UnknownComponent)?;
        self.current.insert(component.into(), prev);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(key: &[u8], version: &str, payload: &[u8]) -> Manifest {
        sign_manifest(
            key,
            Manifest {
                component: "tor-client".into(),
                version: version.into(),
                channel: Channel::Stable,
                size: payload.len() as u64,
                sha256_hex: hex(&sha256(payload)),
                signature_hex: String::new(),
            },
        )
    }

    #[test]
    fn install_verify_rollback_and_reject_tamper() {
        let key = b"our-channel-key";
        let mut store = ComponentStore::new();
        store
            .install(key, &manifest(key, "1.0.0", b"v1"), b"v1", Channel::Stable)
            .unwrap();
        store
            .install(key, &manifest(key, "1.1.0", b"v2"), b"v2", Channel::Stable)
            .unwrap();
        assert_eq!(store.version("tor-client"), Some("1.1.0"));
        // ملف مفسد يُرفض ولا يكسر الحالي.
        assert_eq!(
            store.install(key, &manifest(key, "1.2.0", b"v3"), b"XX", Channel::Stable),
            Err(UpdateError::HashMismatch)
        );
        assert_eq!(store.version("tor-client"), Some("1.1.0"));
        // توقيع غلط يُرفض.
        let mut bad = manifest(key, "1.2.0", b"v3");
        bad.signature_hex = "00".repeat(32);
        assert_eq!(
            store.install(key, &bad, b"v3", Channel::Stable),
            Err(UpdateError::BadSignature)
        );
        store.rollback("tor-client").unwrap();
        assert_eq!(store.version("tor-client"), Some("1.0.0"));
        assert!(
            !String::from_utf8(update_request_body("x", "1", Channel::Stable))
                .unwrap()
                .contains("device")
        );
    }
}
