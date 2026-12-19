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

/// SHA3-256 قياسي (FIPS 202، Keccak-f[1600] بمعدل
/// 1088 وحشو 0x06..0x80). يحتاجه تحقق مجموع .onion v3
/// في tor.rs؛ متجهاته المعروفة في الاختبارات.
pub fn sha3_256(data: &[u8]) -> [u8; 32] {
    const RC: [u64; 24] = [
        0x0000000000000001,
        0x0000000000008082,
        0x800000000000808a,
        0x8000000080008000,
        0x000000000000808b,
        0x0000000080000001,
        0x8000000080008081,
        0x8000000000008009,
        0x000000000000008a,
        0x0000000000000088,
        0x0000000080008009,
        0x000000008000000a,
        0x000000008000808b,
        0x800000000000008b,
        0x8000000000008089,
        0x8000000000008003,
        0x8000000000008002,
        0x8000000000000080,
        0x000000000000800a,
        0x800000008000000a,
        0x8000000080008081,
        0x8000000000008080,
        0x0000000080000001,
        0x8000000080008008,
    ];
    const RHO: [u32; 25] = [
        0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45, 15, 21, 8, 18, 2, 61, 56,
        14,
    ];
    const PI: [usize; 25] = [
        0, 10, 20, 5, 15, 16, 1, 11, 21, 6, 7, 17, 2, 12, 22, 23, 8, 18, 3, 13, 14, 24, 9, 19, 4,
    ];
    fn permute(state: &mut [u64; 25]) {
        for rc in RC {
            let mut c = [0u64; 5];
            for x in 0..5 {
                c[x] = state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20];
            }
            for x in 0..5 {
                let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
                for y in 0..5 {
                    state[x + 5 * y] ^= d;
                }
            }
            let mut b = [0u64; 25];
            for i in 0..25 {
                b[PI[i]] = state[i].rotate_left(RHO[i]);
            }
            for y in 0..5 {
                for x in 0..5 {
                    state[x + 5 * y] =
                        b[x + 5 * y] ^ ((!b[(x + 1) % 5 + 5 * y]) & b[(x + 2) % 5 + 5 * y]);
                }
            }
            state[0] ^= rc;
        }
    }
    const RATE: usize = 136;
    let mut state = [0u64; 25];
    let (full, rest) = data.as_chunks::<RATE>();
    for chunk in full {
        for (i, lane) in chunk.as_chunks::<8>().0.iter().enumerate() {
            state[i] ^= u64::from_le_bytes(*lane);
        }
        permute(&mut state);
    }
    let mut block = [0u8; RATE];
    block[..rest.len()].copy_from_slice(rest);
    block[rest.len()] = 0x06;
    block[RATE - 1] |= 0x80;
    for (i, lane) in block.as_chunks::<8>().0.iter().enumerate() {
        state[i] ^= u64::from_le_bytes(*lane);
    }
    permute(&mut state);
    let mut out = [0u8; 32];
    for (i, slot) in out.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        slot.copy_from_slice(&state[i].to_le_bytes());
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

/// HKDF-SHA256 قياسي (RFC 5869): استخراج بملح اختياري
/// (غيابه أصفار بطول التجزئة كما النص) ثم توسعة بمعلومات
/// سياق. يرجع `None` لطول صفر أو فوق 255×32.
pub fn hkdf_sha256(ikm: &[u8], salt: Option<&[u8]>, info: &[u8], len: usize) -> Option<Vec<u8>> {
    if len == 0 || len > 255 * 32 {
        return None;
    }
    let zero_salt = [0u8; 32];
    let prk = hmac_sha256(salt.unwrap_or(&zero_salt), ikm);
    let mut out = Vec::with_capacity(len);
    let mut block: Vec<u8> = Vec::new();
    let mut counter = 1u8;
    while out.len() < len {
        let mut material = block.clone();
        material.extend_from_slice(info);
        material.push(counter);
        block = hmac_sha256(&prk, &material).to_vec();
        out.extend_from_slice(&block);
        counter = counter.checked_add(1)?;
    }
    out.truncate(len);
    Some(out)
}

/// PBKDF2-HMAC-SHA256 قياسي (RFC 8018). صفر تكرار أو طول
/// مرفوض؛ عدد التكرارات قرار المنادي بحسب سطحه.
pub fn pbkdf2_hmac_sha256(
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    len: usize,
) -> Option<Vec<u8>> {
    if iterations == 0 || len == 0 || len > 255 * 32 {
        return None;
    }
    let mut out = Vec::with_capacity(len);
    let mut block_index = 1u32;
    while out.len() < len {
        let mut material = salt.to_vec();
        material.extend_from_slice(&block_index.to_be_bytes());
        let mut u = hmac_sha256(password, &material);
        let mut t = u;
        for _ in 1..iterations {
            u = hmac_sha256(password, &u);
            for (slot, v) in t.iter_mut().zip(u.iter()) {
                *slot ^= v;
            }
        }
        out.extend_from_slice(&t);
        block_index = block_index.checked_add(1)?;
    }
    out.truncate(len);
    Some(out)
}

/// مادة موقعة/موسومة بحقول مفصولة بالأطوال: لا تصادم
/// فواصل (`a|b` مقابل `a`+`b`) في أي توقيع خدمي.
pub fn framed_material(domain: &str, fields: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(domain.len() as u64).to_be_bytes());
    out.extend_from_slice(domain.as_bytes());
    for field in fields {
        out.extend_from_slice(&(field.len() as u64).to_be_bytes());
        out.extend_from_slice(field);
    }
    out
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

/// ختم مرتبط ببيانات مصاحبة (AAD): النوع/المعرّف/الإصدار
/// مثلًا. نقل النص المشفر لسياق آخر يفشل فكّه، وهو ما
/// لا يمنعه [`seal`] وحده. الصيغة مفصولة نطاقًا عن
/// القديمة فلا يختلطان.
pub fn seal_aad(key: &[u8], nonce: &[u8; 16], aad: &[u8], plaintext: &[u8]) -> Vec<u8> {
    let enc_key = hmac_sha256(
        key,
        &framed_material("onyx-services/seal-aad/v1/enc", &[aad]),
    );
    let mac_key = hmac_sha256(
        key,
        &framed_material("onyx-services/seal-aad/v1/mac", &[aad]),
    );
    let mut out = Vec::with_capacity(16 + plaintext.len() + 32);
    out.extend_from_slice(nonce);
    for (counter, chunk) in plaintext.chunks(32).enumerate() {
        let mut material = nonce.to_vec();
        material.extend_from_slice(&(counter as u64).to_be_bytes());
        let stream = hmac_sha256(&enc_key, &material);
        out.extend(chunk.iter().zip(stream.iter()).map(|(p, s)| p ^ s));
    }
    let tag = hmac_sha256(
        &mac_key,
        &framed_material("onyx-services/seal-aad/v1/tag", &[aad, &out]),
    );
    out.extend_from_slice(&tag);
    out
}

pub fn open_aad(key: &[u8], aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < 48 {
        return None;
    }
    let (body, tag) = sealed.split_at(sealed.len() - 32);
    let mac_key = hmac_sha256(
        key,
        &framed_material("onyx-services/seal-aad/v1/mac", &[aad]),
    );
    let expected = hmac_sha256(
        &mac_key,
        &framed_material("onyx-services/seal-aad/v1/tag", &[aad, body]),
    );
    if !ct_eq(&expected, tag) {
        return None;
    }
    let nonce = &body[..16];
    let ciphertext = &body[16..];
    let enc_key = hmac_sha256(
        key,
        &framed_material("onyx-services/seal-aad/v1/enc", &[aad]),
    );
    let mut out = Vec::with_capacity(ciphertext.len());
    for (counter, chunk) in ciphertext.chunks(32).enumerate() {
        let mut material = nonce.to_vec();
        material.extend_from_slice(&(counter as u64).to_be_bytes());
        let stream = hmac_sha256(&enc_key, &material);
        out.extend(chunk.iter().zip(stream.iter()).map(|(p, s)| p ^ s));
    }
    Some(out)
}

pub const PASSWORD_HASH_ITERATIONS: u32 = 100_000;

/// تجزئة كلمة سر محلية PBKDF2-HMAC-SHA256 بملح المنادي
/// (16 بايتًا فأكثر عند حد الحساب). حدّ صريح: المقابل
/// الإنتاجي للحساب يحتاج OPAQUE كما دراسة SVC-STUDY2،
/// وهذه ليست بديلًا عنه؛ تمنع فقط حفظ النص الصريح في
/// المقابل المحلي المختبر.
pub fn password_hash(salt: &[u8], password: &str) -> [u8; 32] {
    let derived = pbkdf2_hmac_sha256(password.as_bytes(), salt, PASSWORD_HASH_ITERATIONS, 32)
        .expect("ثوابت PBKDF2 صالحة");
    let mut out = [0u8; 32];
    out.copy_from_slice(&derived);
    out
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

    #[test]
    fn hkdf_rfc5869_case1_and_pbkdf2_vector() {
        // RFC 5869 حالة 1.
        let okm = hkdf_sha256(
            &[0x0b; 22],
            Some(&unhex("000102030405060708090a0b0c").unwrap()),
            &unhex("f0f1f2f3f4f5f6f7f8f9").unwrap(),
            42,
        )
        .unwrap();
        assert_eq!(
            hex(&okm),
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        );
        assert!(hkdf_sha256(b"ikm", None, b"info", 0).is_none());
        // متجه PBKDF2-HMAC-SHA256 المعروف (تكرار واحد).
        assert_eq!(
            hex(&pbkdf2_hmac_sha256(b"password", b"salt", 1, 32).unwrap()),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        assert!(pbkdf2_hmac_sha256(b"p", b"s", 0, 32).is_none());
    }

    #[test]
    fn seal_aad_binds_context_and_framing_separates_fields() {
        let key = [7u8; 32];
        let sealed = seal_aad(&key, &[1u8; 16], b"sync:bookmarks:b1:1", b"payload");
        assert_eq!(
            open_aad(&key, b"sync:bookmarks:b1:1", &sealed).unwrap(),
            b"payload".to_vec()
        );
        // نقل المشفر لمعرّف/نوع آخر يفشل، والقديم لا يفتحه.
        assert!(open_aad(&key, b"sync:bookmarks:b2:1", &sealed).is_none());
        assert!(open_aad(&key, b"sync:history:b1:1", &sealed).is_none());
        assert!(open(&key, &sealed).is_none());
        assert_ne!(
            framed_material("d", &[b"a|b"]),
            framed_material("d", &[b"a", b"b"])
        );
    }
    #[test]
    fn sha3_256_known_vectors() {
        assert_eq!(
            hex(&sha3_256(b"")),
            "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a"
        );
        assert_eq!(
            hex(&sha3_256(b"abc")),
            "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"
        );
        // مدخل أطول من المعدل (136) يعبر كتلتين.
        let long = [b'a'; 200];
        assert_eq!(sha3_256(&long), sha3_256(&long));
        assert_ne!(sha3_256(&long), sha3_256(&long[..199]));
    }
}
