//! بدائيات سلامة للمقابلات المحلية: SHA-256 وHMAC-SHA256
//! وتشفير متماثل بمجرى HMAC مع وسم (encrypt-then-MAC).
//!
//! حدود صريحة: هذه بدائيات قياسية منفذة بـstd فقط لتشغيل
//! المقابل المحلي المختبر (لا تبعية خارجية متاحة بلا تعديل
//! Cargo الحالي). توقيع HMAC متماثل: يصلح لسلامة قناة بين
//! طرفين يملكان المفتاح، ولا يصلح وحده توقيع إصدار عامًا
//! (ذلك يحتاج توقيعًا غير متماثل عند قيام قناة التحديث).
//! العشوائية لا تُخترع هنا: كل دالة تحتاج سرًا تأخذ بايتات
//! إنتروبيا من المنادي (CSPRNG المضيف).

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend(block.iter().map(|b| b ^ 0x36));
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(96);
    outer.extend(block.iter().map(|b| b ^ 0x5c));
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

/// اشتقاق مفتاح بسياق مسمّى (فصل نطاقات بين الخدمات).
pub fn derive_key(master: &[u8], context: &str) -> [u8; 32] {
    hmac_sha256(master, context.as_bytes())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let val = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    s.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| Some(val(p[0])? * 16 + val(p[1])?))
        .collect()
}

/// مقارنة ثابتة الزمن لوسوم/توكنات.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// تشفير طرف-لطرف للمقابل المحلي: مجرى HMAC بعدّاد + وسم
/// HMAC على (nonce || ciphertext). فك التشفير يتحقق من
/// الوسم قبل أي إخراج. `nonce` إنتروبيا من المنادي، لا
/// يُعاد استعماله مع نفس المفتاح.
pub fn seal(key: &[u8], nonce: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    let enc_key = derive_key(key, "onyx-services/seal/enc");
    let mac_key = derive_key(key, "onyx-services/seal/mac");
    let mut out = Vec::with_capacity(16 + plaintext.len() + 32);
    out.extend_from_slice(nonce);
    for (counter, chunk) in plaintext.chunks(32).enumerate() {
        let counter = counter as u64;
        let mut material = nonce.to_vec();
        material.extend_from_slice(&counter.to_be_bytes());
        let stream = hmac_sha256(&enc_key, &material);
        out.extend(chunk.iter().zip(stream.iter()).map(|(p, s)| p ^ s));
    }
    let tag = hmac_sha256(&mac_key, &out);
    out.extend_from_slice(&tag);
    out
}

pub fn open(key: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < 48 {
        return None;
    }
    let (body, tag) = sealed.split_at(sealed.len() - 32);
    let mac_key = derive_key(key, "onyx-services/seal/mac");
    if !ct_eq(&hmac_sha256(&mac_key, body), tag) {
        return None;
    }
    let nonce = &body[..16];
    let ciphertext = &body[16..];
    let enc_key = derive_key(key, "onyx-services/seal/enc");
    let mut out = Vec::with_capacity(ciphertext.len());
    for (counter, chunk) in ciphertext.chunks(32).enumerate() {
        let counter = counter as u64;
        let mut material = nonce.to_vec();
        material.extend_from_slice(&counter.to_be_bytes());
        let stream = hmac_sha256(&enc_key, &material);
        out.extend(chunk.iter().zip(stream.iter()).map(|(p, s)| p ^ s));
    }
    Some(out)
}

/// تجزئة كلمة سر محلية مملّحة مكررة. حدّ صريح: المقابل
/// الإنتاجي للحساب يحتاج OPAQUE كما دراسة SVC-STUDY2،
/// وهذه ليست بديلًا عنه؛ تمنع فقط حفظ النص الصريح في
/// المقابل المحلي المختبر.
pub fn password_hash(salt: &[u8], password: &str) -> [u8; 32] {
    let mut state = hmac_sha256(salt, password.as_bytes());
    for _ in 0..10_000 {
        state = hmac_sha256(salt, &state);
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // حدّ حشو 56 بايتًا (كتلتان).
        let long = [b'a'; 1000];
        assert_eq!(
            hex(&sha256(&long)),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }

    #[test]
    fn hmac_rfc4231_case1() {
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn seal_roundtrip_and_tamper_rejected() {
        let key = [7u8; 32];
        let sealed = seal(&key, &[1u8; 16], b"hello onyx sync entity");
        assert!(!sealed.windows(5).any(|w| w == b"hello"));
        assert_eq!(
            open(&key, &sealed).unwrap(),
            b"hello onyx sync entity".to_vec()
        );
        let mut bad = sealed.clone();
        bad[20] ^= 1;
        assert!(open(&key, &bad).is_none());
        assert!(open(&[8u8; 32], &sealed).is_none());
    }
}
