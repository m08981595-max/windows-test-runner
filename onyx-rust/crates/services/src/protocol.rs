//! بروتوكول سلكي موحّد لخدماتنا الخمس عشرة (TEAM8):
//! مغلف إصدار 1 موقّع HMAC بمفتاح قناة مشتق، مربوط
//! بالخدمة ونوع الرسالة ومعرّف الطلب ونافذة زمنية، مع
//! حارس إعادة تشغيل. هذا بروتوكولنا نحن؛ لا شكل ولا
//! وجهة من Brave. المفتاح يأتي من المنادي (جلسة/حساب/
//! سلسلة) ولا يُخترع هنا، والتوقيع متماثل: يثبت سلامة
//! القناة بين طرفيها ولا يصلح توقيعًا عامًا منشورًا.
//!
//! التخطيط: `ONYX` | إصدار u8 | خدمة u8 | نوع u16 |
//! معرّف طلب 16 بايتًا | إصدار زمني i64 | انتهاء i64 |
//! طول حمولة u32 | حمولة | وسم 32 بايتًا. كل الأعداد
//! big-endian. أي بايت زائد أو ناقص يُرفض.

use crate::crypto::{ct_eq, derive_key, framed_material, hmac_sha256};
use crate::{ServiceId, MAX_BODY_BYTES};
use std::collections::BTreeMap;

pub const PROTOCOL_VERSION: u8 = 1;
/// أقصى نافذة صلاحية لرسالة واحدة (10 دقائق).
pub const MAX_WINDOW_SECS: i64 = 600;
/// سماح انحراف ساعة للإصدار المستقبلي.
pub const CLOCK_SKEW_SECS: i64 = 60;
/// أدنى طول مفتاح قناة مقبول؛ مفتاح أقصر (أو فارغ) كان
/// يمرّ صامتًا فيجعل الوسم قابلًا للتخمين عمليًا.
pub const MIN_CHANNEL_KEY_BYTES: usize = 16;
const HEADER_LEN: usize = 4 + 1 + 1 + 2 + 16 + 8 + 8 + 4;
const TAG_LEN: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub service: ServiceId,
    /// نوع رسالة داخل الخدمة (تعريفها عند الخدمة نفسها).
    pub kind: u16,
    pub request_id: [u8; 16],
    pub issued_at: i64,
    pub expires_at: i64,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolError {
    Malformed,
    UnsupportedVersion,
    UnknownService,
    WrongService,
    PayloadTooLarge,
    BadTag,
    Expired,
    NotYetValid,
    WindowTooLong,
    Replay,
    ReplayCacheFull,
    /// مفتاح قناة أقصر من [`MIN_CHANNEL_KEY_BYTES`].
    WeakKey,
}

fn tag_key(key: &[u8]) -> [u8; 32] {
    derive_key(key, "onyx-services/protocol/v1/tag")
}

impl Envelope {
    /// ترميز وتوقيع. حمولة فوق الحد أو نافذة فاسدة تُرفض
    /// قبل أي إرسال.
    pub fn encode(&self, key: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        if key.len() < MIN_CHANNEL_KEY_BYTES {
            return Err(ProtocolError::WeakKey);
        }
        if self.payload.len() > MAX_BODY_BYTES {
            return Err(ProtocolError::PayloadTooLarge);
        }
        // طرح مدقق: نافذة بأطراف i64 قصوى لا تفيض (ذعر
        // debug/التفاف release) بل تُرفض كنافذة طويلة.
        if self
            .expires_at
            .checked_sub(self.issued_at)
            .is_none_or(|window| window <= 0 || window > MAX_WINDOW_SECS)
        {
            return Err(ProtocolError::WindowTooLong);
        }
        let mut out = Vec::with_capacity(HEADER_LEN + self.payload.len() + TAG_LEN);
        out.extend_from_slice(b"ONYX");
        out.push(PROTOCOL_VERSION);
        out.push(self.service.code());
        out.extend_from_slice(&self.kind.to_be_bytes());
        out.extend_from_slice(&self.request_id);
        out.extend_from_slice(&self.issued_at.to_be_bytes());
        out.extend_from_slice(&self.expires_at.to_be_bytes());
        out.extend_from_slice(&(self.payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.payload);
        let tag = hmac_sha256(
            &tag_key(key),
            &framed_material("onyx-services/protocol/v1", &[&out]),
        );
        out.extend_from_slice(&tag);
        Ok(out)
    }

    /// فك وتحقق: الشكل ثم الوسم (ثابت الزمن) ثم الخدمة
    /// المتوقعة ثم النافذة. لا حمولة تخرج قبل الوسم.
    pub fn decode(
        key: &[u8],
        bytes: &[u8],
        expected_service: Option<ServiceId>,
        now: i64,
    ) -> Result<Self, ProtocolError> {
        if key.len() < MIN_CHANNEL_KEY_BYTES {
            return Err(ProtocolError::WeakKey);
        }
        if bytes.len() < HEADER_LEN + TAG_LEN {
            return Err(ProtocolError::Malformed);
        }
        if &bytes[..4] != b"ONYX" {
            return Err(ProtocolError::Malformed);
        }
        if bytes[4] != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion);
        }
        let service = ServiceId::from_code(bytes[5]).ok_or(ProtocolError::UnknownService)?;
        let kind = u16::from_be_bytes([bytes[6], bytes[7]]);
        let mut request_id = [0u8; 16];
        request_id.copy_from_slice(&bytes[8..24]);
        let issued_at = i64::from_be_bytes(bytes[24..32].try_into().unwrap());
        let expires_at = i64::from_be_bytes(bytes[32..40].try_into().unwrap());
        let payload_len = u32::from_be_bytes(bytes[40..44].try_into().unwrap()) as usize;
        if payload_len > MAX_BODY_BYTES {
            return Err(ProtocolError::PayloadTooLarge);
        }
        if bytes.len() != HEADER_LEN + payload_len + TAG_LEN {
            return Err(ProtocolError::Malformed);
        }
        let (body, tag) = bytes.split_at(bytes.len() - TAG_LEN);
        let expected = hmac_sha256(
            &tag_key(key),
            &framed_material("onyx-services/protocol/v1", &[body]),
        );
        if !ct_eq(&expected, tag) {
            return Err(ProtocolError::BadTag);
        }
        if let Some(want) = expected_service {
            if want != service {
                return Err(ProtocolError::WrongService);
            }
        }
        if expires_at
            .checked_sub(issued_at)
            .is_none_or(|window| window <= 0 || window > MAX_WINDOW_SECS)
        {
            return Err(ProtocolError::WindowTooLong);
        }
        if issued_at > now.saturating_add(CLOCK_SKEW_SECS) {
            return Err(ProtocolError::NotYetValid);
        }
        if now > expires_at {
            return Err(ProtocolError::Expired);
        }
        Ok(Self {
            service,
            kind,
            request_id,
            issued_at,
            expires_at,
            payload: bytes[HEADER_LEN..HEADER_LEN + payload_len].to_vec(),
        })
    }
}

/// حارس إعادة: معرّف طلب لا يُقبل مرتين داخل نافذته.
/// الذاكرة محدودة؛ الامتلاء يفشل مغلقًا لا يفتح بابًا.
#[derive(Debug)]
pub struct ReplayGuard {
    seen: BTreeMap<(u8, u16, [u8; 16]), i64>,
    capacity: usize,
}

impl Default for ReplayGuard {
    fn default() -> Self {
        Self::new(10_000)
    }
}

impl ReplayGuard {
    pub fn new(capacity: usize) -> Self {
        Self {
            seen: BTreeMap::new(),
            capacity,
        }
    }

    pub fn check_and_record(&mut self, envelope: &Envelope, now: i64) -> Result<(), ProtocolError> {
        if now > envelope.expires_at {
            return Err(ProtocolError::Expired);
        }
        self.seen.retain(|_, expiry| *expiry >= now);
        let key = (envelope.service.code(), envelope.kind, envelope.request_id);
        if self.seen.contains_key(&key) {
            return Err(ProtocolError::Replay);
        }
        if self.seen.len() >= self.capacity {
            return Err(ProtocolError::ReplayCacheFull);
        }
        self.seen.insert(key, envelope.expires_at);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(service: ServiceId) -> Envelope {
        Envelope {
            service,
            kind: 7,
            request_id: [3u8; 16],
            issued_at: 1000,
            expires_at: 1300,
            payload: b"hello".to_vec(),
        }
    }

    #[test]
    fn roundtrip_all_services_and_tamper_rejected() {
        let key = b"channel-key-test";
        for id in ServiceId::ALL {
            let bytes = envelope(id).encode(key).unwrap();
            let decoded = Envelope::decode(key, &bytes, Some(id), 1100).unwrap();
            assert_eq!(decoded, envelope(id));
        }
        let bytes = envelope(ServiceId::Sync).encode(key).unwrap();
        // عبث حمولة/وسم/مفتاح/خدمة متوقعة.
        let mut bad = bytes.clone();
        bad[HEADER_LEN] ^= 1;
        assert_eq!(
            Envelope::decode(key, &bad, None, 1100),
            Err(ProtocolError::BadTag)
        );
        assert_eq!(
            Envelope::decode(b"other-key-long-enough", &bytes, None, 1100),
            Err(ProtocolError::BadTag)
        );
        assert_eq!(
            Envelope::decode(key, &bytes, Some(ServiceId::Talk), 1100),
            Err(ProtocolError::WrongService)
        );
        // زائد/ناقص/إصدار غريب.
        let mut extra = bytes.clone();
        extra.push(0);
        assert_eq!(
            Envelope::decode(key, &extra, None, 1100),
            Err(ProtocolError::Malformed)
        );
        assert_eq!(
            Envelope::decode(key, &bytes[..bytes.len() - 1], None, 1100),
            Err(ProtocolError::Malformed)
        );
        let mut v2 = bytes.clone();
        v2[4] = 2;
        assert_eq!(
            Envelope::decode(key, &v2, None, 1100),
            Err(ProtocolError::UnsupportedVersion)
        );
    }

    #[test]
    fn window_expiry_and_replay_guard() {
        let key = b"channel-key-test";
        let bytes = envelope(ServiceId::Account).encode(key).unwrap();
        assert_eq!(
            Envelope::decode(key, &bytes, None, 1301),
            Err(ProtocolError::Expired)
        );
        assert_eq!(
            Envelope::decode(key, &bytes, None, 900),
            Err(ProtocolError::NotYetValid)
        );
        let mut long = envelope(ServiceId::Account);
        long.expires_at = long.issued_at + MAX_WINDOW_SECS + 1;
        assert_eq!(long.encode(key), Err(ProtocolError::WindowTooLong));
        // أطراف i64 القصوى: رفض صريح لا فيض طرح.
        let mut extreme = envelope(ServiceId::Account);
        extreme.issued_at = i64::MIN;
        extreme.expires_at = i64::MAX;
        assert_eq!(extreme.encode(key), Err(ProtocolError::WindowTooLong));

        let decoded = Envelope::decode(key, &bytes, None, 1100).unwrap();
        let mut guard = ReplayGuard::new(2);
        guard.check_and_record(&decoded, 1100).unwrap();
        assert_eq!(
            guard.check_and_record(&decoded, 1100),
            Err(ProtocolError::Replay)
        );
        // نفس المعرّف لخدمة أخرى ليس إعادة.
        let mut other = decoded.clone();
        other.service = ServiceId::Talk;
        guard.check_and_record(&other, 1100).unwrap();
        // منتهي الصلاحية لا يُسجَّل أصلًا.
        assert_eq!(
            guard.check_and_record(&decoded, 2000),
            Err(ProtocolError::Expired)
        );
        // نفس المعرّف والخدمة بنوع رسالة آخر ليس إعادة،
        // وبعد انتهاء النوافذ القديمة تُنظَّف الذاكرة.
        let mut fresh = decoded.clone();
        fresh.kind = 8;
        fresh.issued_at = 1900;
        fresh.expires_at = 2200;
        guard.check_and_record(&fresh, 2000).unwrap();
        assert_eq!(guard.len(), 1);
        // مفتاح قناة قصير/فارغ مرفوض ترميزًا وفكًا.
        assert_eq!(decoded.encode(b"short"), Err(ProtocolError::WeakKey));
        assert_eq!(
            Envelope::decode(b"", &bytes, None, 1100),
            Err(ProtocolError::WeakKey)
        );
    }
}
