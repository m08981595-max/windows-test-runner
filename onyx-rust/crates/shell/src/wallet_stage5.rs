//! مرحلة 5 — محفظة EVM أساسية: إنشاء/استيراد وعرض وتوقيع.
//!
//! الدراسة (بند 23): محفظة Brave في
//! `components/brave_wallet` (769 ملفًا) وواجهتها (1318):
//! keyring بـBIP39/HD وشبكات كثيرة وRPC وtx managers،
//! وتشفير كلمة مرور PBKDF2 ‏310k + AES-256-GCM
//! (`password_encryptor.h`). نواة مرحلة 5 عندنا بأقل:
//! حساب EVM واحد، مفتاح خاص مشفر بخزنة `vault` بنفس
//! أرقام الاشتقاق، عنوان EIP-55، عرض رصيد من رد
//! eth_getBalance، وتوقيع رسالة EIP-191 ومعاملة legacy
//! ‏EIP-155 — وكل توقيع بتأكيد صريح يعرض ما يُوقَّع.
//!
//! حدود أمان صريحة (مراجعة ذاتية موثقة في
//! `docs/CORE-STAGE4-5-AR.md`): حساب secp256k1 هنا
//! بتنفيذنا غير ثابت الزمن، بلا BIP39/HD بعد، بلا
//! شبكات/RPC حقيقي في الاختبارات، ولا مفاتيح حقيقية
//! ولا أموال في هذه المرحلة — أساسية للتجربة لا بديل
//! محفظة كاملة، ولا تُستعمل بأموال حقيقية قبل مراجعة
//! أمنية مستقلة واستبدال الحساب بمكتبة مدققة.

use std::path::Path;

use crate::vault::{
    decrypt_with_password_for, encrypt_with_password_for, from_hex, random_bytes, read_sealed_file,
    to_hex, write_sealed_atomic, VaultError, PURPOSE_EVM_WALLET,
};
use hmac::{Hmac, KeyInit, Mac};
use onyx_rust_wallet::shell_bridge::{parse_fixed_hex, rpc_balance_wei_u128, tx_hex_fields_valid};
use sha2::{Digest, Sha256};

// ---------- Keccak-256 (تنفيذنا، متجهات معروفة في الاختبارات) ----------

const KECCAK_RC: [u64; 24] = [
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
const KECCAK_RHO: [u32; 25] = [
    0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45, 15, 21, 8, 18, 2, 61, 56, 14,
];
const KECCAK_PI: [usize; 25] = [
    0, 10, 20, 5, 15, 16, 1, 11, 21, 6, 7, 17, 2, 12, 22, 23, 8, 18, 3, 13, 14, 24, 9, 19, 4,
];

pub fn keccak256(data: &[u8]) -> [u8; 32] {
    let rate = 136usize;
    let mut state = [0u64; 25];
    let mut padded = data.to_vec();
    // pad10*1: عند طول ≡135 (mod 136) يندمج 0x01 و0x80
    // في بايت أخير واحد 0x81، لا كتلة إضافية (S45-07).
    padded.push(0x01);
    while !padded.len().is_multiple_of(rate) {
        padded.push(0);
    }
    *padded.last_mut().unwrap() |= 0x80;
    for block in padded.chunks_exact(rate) {
        for (i, lane) in block.as_chunks::<8>().0.iter().enumerate() {
            state[i] ^= u64::from_le_bytes(*lane);
        }
        for rc in KECCAK_RC {
            let mut c = [0u64; 5];
            for x in 0..5 {
                c[x] = state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20];
            }
            let mut d = [0u64; 5];
            for x in 0..5 {
                d[x] = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
            }
            for x in 0..5 {
                for y in 0..5 {
                    state[x + 5 * y] ^= d[x];
                }
            }
            let mut b = [0u64; 25];
            for i in 0..25 {
                b[KECCAK_PI[i]] = state[i].rotate_left(KECCAK_RHO[i]);
            }
            for x in 0..5 {
                for y in 0..5 {
                    state[x + 5 * y] =
                        b[x + 5 * y] ^ (!b[(x + 1) % 5 + 5 * y] & b[(x + 2) % 5 + 5 * y]);
                }
            }
            state[0] ^= rc;
        }
    }
    let mut out = [0u8; 32];
    for i in 0..4 {
        out[i * 8..i * 8 + 8].copy_from_slice(&state[i].to_le_bytes());
    }
    out
}

// ---------- أعداد 256 بت وحساب secp256k1 ----------

type U256 = [u64; 4]; // little-endian limbs

const P: U256 = [
    0xfffffffefffffc2f,
    0xffffffffffffffff,
    0xffffffffffffffff,
    0xffffffffffffffff,
];
const N: U256 = [
    0xbfd25e8cd0364141,
    0xbaaedce6af48a03b,
    0xfffffffffffffffe,
    0xffffffffffffffff,
];
const GX: U256 = [
    0x59f2815b16f81798,
    0x029bfcdb2dce28d9,
    0x55a06295ce870b07,
    0x79be667ef9dcbbac,
];
const GY: U256 = [
    0x9c47d08ffb10d4b8,
    0xfd17b448a6855419,
    0x5da4fbfc0e1108a8,
    0x483ada7726a3c465,
];

fn cmp(a: &U256, b: &U256) -> core::cmp::Ordering {
    for i in (0..4).rev() {
        match a[i].cmp(&b[i]) {
            core::cmp::Ordering::Equal => continue,
            o => return o,
        }
    }
    core::cmp::Ordering::Equal
}
fn is_zero(a: &U256) -> bool {
    a.iter().all(|x| *x == 0)
}
fn add_raw(a: &U256, b: &U256) -> (U256, bool) {
    let mut out = [0u64; 4];
    let mut carry = 0u128;
    for i in 0..4 {
        let s = a[i] as u128 + b[i] as u128 + carry;
        out[i] = s as u64;
        carry = s >> 64;
    }
    (out, carry != 0)
}
fn sub_raw(a: &U256, b: &U256) -> U256 {
    let mut out = [0u64; 4];
    let mut borrow = 0i128;
    for i in 0..4 {
        let d = a[i] as i128 - b[i] as i128 - borrow;
        if d < 0 {
            out[i] = (d + (1i128 << 64)) as u64;
            borrow = 1;
        } else {
            out[i] = d as u64;
            borrow = 0;
        }
    }
    out
}
fn addmod(a: &U256, b: &U256, m: &U256) -> U256 {
    let (s, carry) = add_raw(a, b);
    if carry || cmp(&s, m) != core::cmp::Ordering::Less {
        sub_raw(&s, m)
    } else {
        s
    }
}
fn submod(a: &U256, b: &U256, m: &U256) -> U256 {
    if cmp(a, b) == core::cmp::Ordering::Less {
        let (s, _) = add_raw(a, m);
        sub_raw(&s, b)
    } else {
        sub_raw(a, b)
    }
}
/// ضرب معياري بالجمع المضاعف: بسيط وصحيح، غير ثابت
/// الزمن (عيب أمني موثق؛ لا أموال حقيقية بهذه المرحلة).
fn mulmod(a: &U256, b: &U256, m: &U256) -> U256 {
    let mut result = [0u64; 4];
    let mut cur = *a;
    for i in 0..256 {
        if (b[i / 64] >> (i % 64)) & 1 == 1 {
            result = addmod(&result, &cur, m);
        }
        cur = addmod(&cur, &cur, m);
    }
    result
}
fn powmod(base: &U256, exp: &U256, m: &U256) -> U256 {
    let mut result = [1u64, 0, 0, 0];
    let mut cur = *base;
    for i in 0..256 {
        if (exp[i / 64] >> (i % 64)) & 1 == 1 {
            result = mulmod(&result, &cur, m);
        }
        cur = mulmod(&cur, &cur, m);
    }
    result
}
fn invmod(a: &U256, m: &U256) -> U256 {
    // m أولي (p وn)؛ الأس m-2.
    let exp = sub_raw(m, &[2, 0, 0, 0]);
    powmod(a, &exp, m)
}
fn to_be(a: &U256) -> [u8; 32] {
    let mut out = [0u8; 32];
    for i in 0..4 {
        out[(3 - i) * 8..(4 - i) * 8].copy_from_slice(&a[i].to_be_bytes());
    }
    out
}
fn from_be(bytes: &[u8]) -> U256 {
    let mut out = [0u64; 4];
    let mut padded = [0u8; 32];
    let start = 32usize.saturating_sub(bytes.len());
    padded[start..].copy_from_slice(&bytes[bytes.len().saturating_sub(32)..]);
    for i in 0..4 {
        out[i] = u64::from_be_bytes(padded[(3 - i) * 8..(4 - i) * 8].try_into().unwrap());
    }
    out
}

#[derive(Clone, Copy)]
struct Jac {
    x: U256,
    y: U256,
    z: U256,
}
const INFINITY: Jac = Jac {
    x: [0; 4],
    y: [1, 0, 0, 0],
    z: [0; 4],
};

fn jac_double(p: &Jac) -> Jac {
    if is_zero(&p.z) || is_zero(&p.y) {
        return INFINITY;
    }
    let y2 = mulmod(&p.y, &p.y, &P);
    let s = mulmod(&[4, 0, 0, 0], &mulmod(&p.x, &y2, &P), &P);
    let m = mulmod(&[3, 0, 0, 0], &mulmod(&p.x, &p.x, &P), &P);
    let x3 = submod(&mulmod(&m, &m, &P), &addmod(&s, &s, &P), &P);
    let y4 = mulmod(&y2, &y2, &P);
    let y3 = submod(
        &mulmod(&m, &submod(&s, &x3, &P), &P),
        &mulmod(&[8, 0, 0, 0], &y4, &P),
        &P,
    );
    let z3 = mulmod(&[2, 0, 0, 0], &mulmod(&p.y, &p.z, &P), &P);
    Jac {
        x: x3,
        y: y3,
        z: z3,
    }
}

fn jac_add_affine(p: &Jac, qx: &U256, qy: &U256) -> Jac {
    if is_zero(&p.z) {
        return Jac {
            x: *qx,
            y: *qy,
            z: [1, 0, 0, 0],
        };
    }
    let z2 = mulmod(&p.z, &p.z, &P);
    let u2 = mulmod(qx, &z2, &P);
    let s2 = mulmod(qy, &mulmod(&p.z, &z2, &P), &P);
    if cmp(&u2, &p.x) == core::cmp::Ordering::Equal {
        if cmp(&s2, &p.y) != core::cmp::Ordering::Equal {
            return INFINITY;
        }
        return jac_double(p);
    }
    let h = submod(&u2, &p.x, &P);
    let r = submod(&s2, &p.y, &P);
    let h2 = mulmod(&h, &h, &P);
    let h3 = mulmod(&h, &h2, &P);
    let x3 = submod(
        &submod(&mulmod(&r, &r, &P), &h3, &P),
        &mulmod(&[2, 0, 0, 0], &mulmod(&p.x, &h2, &P), &P),
        &P,
    );
    let y3 = submod(
        &mulmod(&r, &submod(&mulmod(&p.x, &h2, &P), &x3, &P), &P),
        &mulmod(&p.y, &h3, &P),
        &P,
    );
    let z3 = mulmod(&p.z, &h, &P);
    Jac {
        x: x3,
        y: y3,
        z: z3,
    }
}

fn scalar_mul_g(k: &U256) -> (U256, U256) {
    let mut result = INFINITY;
    for i in (0..256).rev() {
        result = jac_double(&result);
        if (k[i / 64] >> (i % 64)) & 1 == 1 {
            result = jac_add_affine(&result, &GX, &GY);
        }
    }
    let zinv = invmod(&result.z, &P);
    let zinv2 = mulmod(&zinv, &zinv, &P);
    let zinv3 = mulmod(&zinv2, &zinv, &P);
    (mulmod(&result.x, &zinv2, &P), mulmod(&result.y, &zinv3, &P))
}

// ---------- محفظة ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalletError {
    BadPrivateKey,
    Vault(VaultError),
    /// التوقيع بلا تأكيد صريح مرفوض دائمًا.
    ConfirmationRequired,
    /// معاملة غير صالحة الشكل: لا توقيع صامت أبدًا.
    BadTransaction,
    /// محفظة مقفلة: لا توقيع ولا ختم ولا عنوان (REV4-04).
    Locked,
}

/// بلا `Clone` وبلا `Debug` (REV4-04/07): نسخ المفتاح
/// أو طباعته خطأً يجب أن يكونا مستحيلين بنيويًا، وقفل
/// نسخة لا يترك نسخًا حية. الإسقاط يصفّر المفتاح.
pub struct EvmWallet {
    private_key: [u8; 32],
    locked: bool,
}

impl Drop for EvmWallet {
    fn drop(&mut self) {
        self.private_key.fill(0);
        std::hint::black_box(&self.private_key);
    }
}

impl EvmWallet {
    pub fn create() -> Result<Self, WalletError> {
        loop {
            let bytes = random_bytes(32).map_err(WalletError::Vault)?;
            let key: [u8; 32] = bytes.try_into().unwrap();
            if Self::is_valid_key(&key) {
                return Ok(EvmWallet {
                    private_key: key,
                    locked: false,
                });
            }
        }
    }
    fn is_valid_key(key: &[u8; 32]) -> bool {
        let v = from_be(key);
        !is_zero(&v) && cmp(&v, &N) == core::cmp::Ordering::Less
    }
    pub fn import_hex(hex: &str) -> Result<Self, WalletError> {
        // فك hex ثابت الطول من جسر wallet؛ فحص المنحنى
        // (صفر/≥ رتبة المجموعة) يبقى هنا كما هو.
        let key: [u8; 32] = parse_fixed_hex::<32>(hex).ok_or(WalletError::BadPrivateKey)?;
        if !Self::is_valid_key(&key) {
            return Err(WalletError::BadPrivateKey);
        }
        Ok(EvmWallet {
            private_key: key,
            locked: false,
        })
    }
    pub fn is_locked(&self) -> bool {
        self.locked
    }
    fn ensure_unlocked(&self) -> Result<(), WalletError> {
        if self.locked {
            Err(WalletError::Locked)
        } else {
            Ok(())
        }
    }
    pub fn address_bytes(&self) -> Result<[u8; 20], WalletError> {
        self.ensure_unlocked()?;
        let (x, y) = scalar_mul_g(&from_be(&self.private_key));
        let mut pubkey = [0u8; 64];
        pubkey[..32].copy_from_slice(&to_be(&x));
        pubkey[32..].copy_from_slice(&to_be(&y));
        let hash = keccak256(&pubkey);
        Ok(hash[12..].try_into().unwrap())
    }
    /// عنوان EIP-55 بأحرف مختلطة للتحقق من الأخطاء.
    pub fn address(&self) -> Result<String, WalletError> {
        let addr = to_hex(&self.address_bytes()?);
        let hash = to_hex(&keccak256(addr.as_bytes()));
        let mut out = String::from("0x");
        for (i, c) in addr.chars().enumerate() {
            if c.is_ascii_alphabetic() && u8::from_str_radix(&hash[i..i + 1], 16).unwrap_or(0) >= 8
            {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
        }
        Ok(out)
    }
    /// حفظ مشفرًا بكلمة مرور؛ لا مفتاح صريح على القرص.
    /// بعد القفل يرفض: ختم المفتاح الصفري فوق الخزنة
    /// كان سيدمر المفتاح الحقيقي (REV4-04).
    pub fn seal(&self, password: &str) -> Result<String, WalletError> {
        self.ensure_unlocked()?;
        // V2 بـAAD غرض المحفظة (REVSEC-06): حزمة خزنة
        // كلمات مرور بنفس كلمة المرور لا تُفتح محفظةً.
        encrypt_with_password_for(PURPOSE_EVM_WALLET, password, &self.private_key)
            .map_err(WalletError::Vault)
    }
    /// ختم وكتابة ذرية آمنة 0600 بلا اتباع روابط
    /// مزروعة (REVSEC-03) في خطوة واحدة.
    pub fn seal_to_file(&self, password: &str, path: &Path) -> Result<(), WalletError> {
        let sealed = self.seal(password)?;
        write_sealed_atomic(path, sealed.as_bytes()).map_err(|_| WalletError::Vault(VaultError::Io))
    }
    pub fn unseal(password: &str, sealed: &str) -> Result<Self, WalletError> {
        // V1 القديمة تُقبل للترحيل فقط؛ على المستدعي
        // إعادة الختم V2 عند أول فتح ناجح إن لزم
        // (`vault::sealed_needs_upgrade`).
        let bytes = decrypt_with_password_for(PURPOSE_EVM_WALLET, password, sealed)
            .map_err(WalletError::Vault)?;
        let key: [u8; 32] = bytes.try_into().map_err(|_| WalletError::BadPrivateKey)?;
        if !Self::is_valid_key(&key) {
            return Err(WalletError::BadPrivateKey);
        }
        Ok(EvmWallet {
            private_key: key,
            locked: false,
        })
    }
    /// فتح من ملف بلا اتباع رابط مزروع.
    pub fn unseal_from_file(password: &str, path: &Path) -> Result<Self, WalletError> {
        let sealed = read_sealed_file(path).map_err(|_| WalletError::Vault(VaultError::Io))?;
        Self::unseal(password, sealed.trim())
    }
    /// قفل حقيقي لا تجميلي (REV4-04): تصفير المفتاح
    /// وحالة مقفلة ترفض التوقيع والختم والعنوان.
    /// لا فك قفل على النسخة نفسها؛ الفتح بإعادة فك
    /// الخزنة بكلمة المرور (`unseal`) فقط.
    pub fn lock(&mut self) {
        self.private_key.fill(0);
        std::hint::black_box(&self.private_key);
        self.locked = true;
    }

    fn sign_hash(&self, hash: &[u8; 32]) -> (U256, U256, u8) {
        let d = from_be(&self.private_key);
        let z = from_be(hash);
        // RFC 6979 بـHMAC-SHA256 (k حتمي، لا عشوائية توقيع).
        let mut v = [1u8; 32];
        let mut k_mac = [0u8; 32];
        let z_reduced = if cmp(&z, &N) == core::cmp::Ordering::Less {
            z
        } else {
            sub_raw(&z, &N)
        };
        for round in 0..2 {
            let mut mac = Hmac::<Sha256>::new_from_slice(&k_mac).unwrap();
            mac.update(&v);
            mac.update(&[round]);
            mac.update(&self.private_key);
            mac.update(&to_be(&z_reduced));
            k_mac = mac.finalize().into_bytes().into();
            let mut mac = Hmac::<Sha256>::new_from_slice(&k_mac).unwrap();
            mac.update(&v);
            v = mac.finalize().into_bytes().into();
        }
        loop {
            let mut mac = Hmac::<Sha256>::new_from_slice(&k_mac).unwrap();
            mac.update(&v);
            v = mac.finalize().into_bytes().into();
            let k = from_be(&v);
            if !is_zero(&k) && cmp(&k, &N) == core::cmp::Ordering::Less {
                let (rx, ry) = scalar_mul_g(&k);
                let r = if cmp(&rx, &N) == core::cmp::Ordering::Less {
                    rx
                } else {
                    sub_raw(&rx, &N)
                };
                if !is_zero(&r) {
                    let s = mulmod(
                        &invmod(&k, &N),
                        &addmod(&z_reduced, &mulmod(&r, &d, &N), &N),
                        &N,
                    );
                    if !is_zero(&s) {
                        let mut recid = (ry[0] & 1) as u8;
                        if cmp(&rx, &N) != core::cmp::Ordering::Less {
                            recid |= 2;
                        }
                        // low-s كما EIP-2.
                        let half_n = [
                            0xdfe92f46681b20a0,
                            0x5d576e7357a4501d,
                            0xfffffffffffffffe,
                            0x7fffffffffffffff,
                        ];
                        let (s, recid) = if cmp(&s, &half_n) == core::cmp::Ordering::Greater {
                            (sub_raw(&N, &s), recid ^ 1)
                        } else {
                            (s, recid)
                        };
                        return (r, s, recid);
                    }
                }
            }
            let mut mac = Hmac::<Sha256>::new_from_slice(&k_mac).unwrap();
            mac.update(&v);
            mac.update(&[0]);
            k_mac = mac.finalize().into_bytes().into();
            let mut mac = Hmac::<Sha256>::new_from_slice(&k_mac).unwrap();
            mac.update(&v);
            v = mac.finalize().into_bytes().into();
        }
    }

    /// ملخص ما سيُوقَّع لعرضه قبل التأكيد الصريح.
    pub fn message_signing_summary(&self, message: &str) -> Result<String, WalletError> {
        Ok(format!(
            "توقيع رسالة من العنوان {}\nالرسالة: {}",
            self.address()?,
            message
        ))
    }

    /// توقيع EIP-191؛ `confirmed` يجب أن تأتي من فعل
    /// مستخدم صريح بعد رؤية الملخص، وإلا رفض.
    pub fn sign_message(&self, message: &str, confirmed: bool) -> Result<String, WalletError> {
        self.sign_message_bytes(message.as_bytes(), confirmed)
    }

    /// TEAM12: توقيع EIP-191 على بايتات خام كما يصل
    /// `personal_sign` من dapp بعد فك hex عند المضيف
    /// (Brave `SignMessage`: بايتات الرسالة نفسها،
    /// والطول بالبايت لا بالأحرف). تأكيد صريح شرط.
    pub fn sign_message_bytes(
        &self,
        message: &[u8],
        confirmed: bool,
    ) -> Result<String, WalletError> {
        self.ensure_unlocked()?;
        if !confirmed {
            return Err(WalletError::ConfirmationRequired);
        }
        let prefix = format!("\x19Ethereum Signed Message:\n{}", message.len());
        let mut data = prefix.into_bytes();
        data.extend_from_slice(message);
        let hash = keccak256(&data);
        self.sign_digest(&hash, true)
    }

    /// TEAM12: توقيع بصمة 32 بايت جاهزة (EIP-712
    /// `eth_signTypedData_v4` وحده اليوم) بتأكيد صريح
    /// بعد عرض ملخص البيانات عند المضيف؛ لا يُستدعى
    /// لبصمة يختارها موقع بلا سياق (`eth_sign` ممنوع
    /// عند سطح المزوّد، فلا يصل هنا أصلًا).
    pub fn sign_digest(&self, digest: &[u8; 32], confirmed: bool) -> Result<String, WalletError> {
        self.ensure_unlocked()?;
        if !confirmed {
            return Err(WalletError::ConfirmationRequired);
        }
        let (r, s, recid) = self.sign_hash(digest);
        Ok(format!(
            "0x{}{}{:02x}",
            to_hex(&to_be(&r)),
            to_hex(&to_be(&s)),
            27 + recid
        ))
    }

    /// توقيع معاملة legacy ‏EIP-155 بتأكيد صريح؛ يعيد
    /// المعاملة الموقعة hex جاهزة للإرسال (الإرسال نفسه
    /// يحتاج RPC — خارج هذه الشريحة، لا أموال حقيقية).
    pub fn sign_legacy_tx(&self, tx: &LegacyTx, confirmed: bool) -> Result<String, WalletError> {
        self.ensure_unlocked()?;
        if !confirmed {
            return Err(WalletError::ConfirmationRequired);
        }
        tx.validate()?;
        let unsigned = rlp_encode_tx(tx, Some(tx.chain_id), Some(0), Some(0));
        let hash = keccak256(&unsigned);
        let (r, s, recid) = self.sign_hash(&hash);
        let v = tx.chain_id * 2 + 35 + recid as u64;
        let signed = rlp_encode_tx_full(tx, v, &to_be(&r), &to_be(&s));
        Ok(format!("0x{}", to_hex(&signed)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyTx {
    pub nonce: u64,
    pub gas_price_wei: u128,
    pub gas_limit: u64,
    pub to: String,
    pub value_wei: u128,
    pub data_hex: String,
    pub chain_id: u64,
}
impl LegacyTx {
    /// تحقق صارم قبل أي توقيع (S45-07): عنوان 20 بايت
    /// hex صالح (إنشاء العقد بعنوان فارغ غير مدعوم هنا
    /// صراحة)، بيانات hex زوجية صالحة أو فارغة، chain_id
    /// موجب ولا يفيض v، وغاز موجب.
    pub fn validate(&self) -> Result<(), WalletError> {
        // الجزء hex (عنوان 20 بايتًا وبيانات زوجية أو
        // فارغة) من جسر wallet؛ chain_id/الغاز هنا.
        if !tx_hex_fields_valid(&self.to, &self.data_hex) {
            return Err(WalletError::BadTransaction);
        }
        if self.chain_id == 0 || self.chain_id > (u64::MAX - 36) / 2 || self.gas_limit == 0 {
            return Err(WalletError::BadTransaction);
        }
        Ok(())
    }
    pub fn summary(&self, from: &str) -> String {
        format!(
            "إرسال {} wei من {} إلى {} (شبكة {}، غاز {} بسعر {} wei)",
            self.value_wei, from, self.to, self.chain_id, self.gas_limit, self.gas_price_wei
        )
    }
}

fn rlp_bytes(data: &[u8]) -> Vec<u8> {
    if data.len() == 1 && data[0] < 0x80 {
        return data.to_vec();
    }
    if data.len() <= 55 {
        let mut out = vec![0x80 + data.len() as u8];
        out.extend_from_slice(data);
        out
    } else {
        let len = data.len().to_be_bytes();
        let len = &len[len.iter().position(|b| *b != 0).unwrap_or(7)..];
        let mut out = vec![0xb7 + len.len() as u8];
        out.extend_from_slice(len);
        out.extend_from_slice(data);
        out
    }
}
fn rlp_uint_be(bytes: &[u8]) -> Vec<u8> {
    let trimmed: &[u8] = {
        let mut i = 0;
        while i < bytes.len() && bytes[i] == 0 {
            i += 1;
        }
        &bytes[i..]
    };
    rlp_bytes(trimmed)
}
fn rlp_list(items: &[Vec<u8>]) -> Vec<u8> {
    let payload: Vec<u8> = items.iter().flat_map(|i| i.iter().copied()).collect();
    if payload.len() <= 55 {
        let mut out = vec![0xc0 + payload.len() as u8];
        out.extend_from_slice(&payload);
        out
    } else {
        let len = payload.len().to_be_bytes();
        let len = &len[len.iter().position(|b| *b != 0).unwrap_or(7)..];
        let mut out = vec![0xf7 + len.len() as u8];
        out.extend_from_slice(len);
        out.extend_from_slice(&payload);
        out
    }
}
fn rlp_encode_tx_full(tx: &LegacyTx, v: u64, r: &[u8; 32], s: &[u8; 32]) -> Vec<u8> {
    rlp_list(&[
        rlp_uint_be(&tx.nonce.to_be_bytes()),
        rlp_uint_be(&tx.gas_price_wei.to_be_bytes()),
        rlp_uint_be(&tx.gas_limit.to_be_bytes()),
        rlp_bytes(&from_hex(&tx.to).unwrap_or_default()),
        rlp_uint_be(&tx.value_wei.to_be_bytes()),
        rlp_bytes(&from_hex(&tx.data_hex).unwrap_or_default()),
        rlp_uint_be(&v.to_be_bytes()),
        rlp_uint_be(r),
        rlp_uint_be(s),
    ])
}
fn rlp_encode_tx(tx: &LegacyTx, v: Option<u64>, r: Option<u64>, s: Option<u64>) -> Vec<u8> {
    let mut items = vec![
        rlp_uint_be(&tx.nonce.to_be_bytes()),
        rlp_uint_be(&tx.gas_price_wei.to_be_bytes()),
        rlp_uint_be(&tx.gas_limit.to_be_bytes()),
        rlp_bytes(&from_hex(&tx.to).unwrap_or_default()),
        rlp_uint_be(&tx.value_wei.to_be_bytes()),
        rlp_bytes(&from_hex(&tx.data_hex).unwrap_or_default()),
    ];
    if let (Some(v), Some(r), Some(s)) = (v, r, s) {
        items.push(rlp_uint_be(&v.to_be_bytes()));
        items.push(rlp_uint_be(&r.to_be_bytes()));
        items.push(rlp_uint_be(&s.to_be_bytes()));
    }
    rlp_list(&items)
}

/// رصيد من رد eth_getBalance ‏(hex wei) إلى نص ETH عشري.
pub fn balance_eth_from_rpc_hex(hex_wei: &str) -> Option<String> {
    // قلب hex wei من جسر wallet: فارغ/`0x` رفض لا صفر
    // مؤكد (REV4-21)، فردي يُحشى، وفوق u128 رفض صريح.
    // تحويل wei لنص ETH العشري عرضٌ يبقى هنا.
    let wei = rpc_balance_wei_u128(hex_wei)?;
    let whole = wei / 1_000_000_000_000_000_000;
    let frac = wei % 1_000_000_000_000_000_000;
    if frac == 0 {
        Some(format!("{whole}"))
    } else {
        let frac_s = format!("{frac:018}");
        Some(format!("{whole}.{}", frac_s.trim_end_matches('0')))
    }
}

/// بصمة SHA-256 hex (لأدلة/معرفات، لا أسرار).
pub fn sha256_hex(data: &[u8]) -> String {
    to_hex(&Sha256::digest(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keccak_known_vectors() {
        assert_eq!(
            to_hex(&keccak256(b"")),
            "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470"
        );
        assert_eq!(
            to_hex(&keccak256(b"abc")),
            "4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45"
        );
    }

    #[test]
    fn address_known_vector_privkey_one() {
        // مفتاح اختبار معروف علنًا (1) — لا مال حقيقي.
        let w = EvmWallet::import_hex(
            "0000000000000000000000000000000000000000000000000000000000000001",
        )
        .unwrap();
        assert_eq!(
            w.address().unwrap(),
            "0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf"
        );
        assert!(EvmWallet::import_hex("00").is_err());
        assert!(EvmWallet::import_hex(&"ff".repeat(32)).is_err());
    }

    #[test]
    fn keccak_padding_edge_vectors_independent() {
        // متجهات من مرجع مستقل (OpenSSL keccak-256 عبر
        // Node) لحافة الحشو S45-07: 134/135/136/271/272.
        for (n, expected) in [
            (
                134usize,
                "e5de5653994e2fa6729d329b65b5f332dee942a7ea54515e173824c232a4ff91",
            ),
            (
                135,
                "34367dc248bbd832f4e3e69dfaac2f92638bd0bbd18f2912ba4ef454919cf446",
            ),
            (
                136,
                "a6c4d403279fe3e0af03729caada8374b5ca54d8065329a3ebcaeb4b60aa386e",
            ),
            (
                271,
                "132f47effd6c8b1b299efa53fe68aece77ec8ae4eb2e294f668eec94f76001e1",
            ),
            (
                272,
                "cf7fcd4f705ee749930d19ca84561a9bf62516bd90a471545fa2f49fdc7e63c8",
            ),
        ] {
            assert_eq!(to_hex(&keccak256(&vec![b'a'; n])), expected, "len {n}");
        }
    }

    #[test]
    fn sign_legacy_tx_rejects_invalid() {
        let w = EvmWallet::import_hex(
            "0000000000000000000000000000000000000000000000000000000000000001",
        )
        .unwrap();
        let good = LegacyTx {
            nonce: 0,
            gas_price_wei: 1,
            gas_limit: 21000,
            to: "0x3535353535353535353535353535353535353535".into(),
            value_wei: 0,
            data_hex: String::new(),
            chain_id: 1,
        };
        assert!(w.sign_legacy_tx(&good, true).is_ok());
        for bad in [
            LegacyTx {
                to: "not-hex".into(),
                ..good.clone()
            },
            LegacyTx {
                to: "0x3535".into(),
                ..good.clone()
            },
            LegacyTx {
                to: String::new(),
                ..good.clone()
            },
            LegacyTx {
                data_hex: "zz".into(),
                ..good.clone()
            },
            LegacyTx {
                data_hex: "abc".into(),
                ..good.clone()
            },
            LegacyTx {
                chain_id: u64::MAX,
                ..good.clone()
            },
            LegacyTx {
                chain_id: 0,
                ..good.clone()
            },
            LegacyTx {
                gas_limit: 0,
                ..good.clone()
            },
        ] {
            assert_eq!(
                w.sign_legacy_tx(&bad, true).err(),
                Some(WalletError::BadTransaction)
            );
        }
    }

    #[test]
    fn sign_message_requires_confirmation_and_is_deterministic() {
        let w = EvmWallet::import_hex(
            "0000000000000000000000000000000000000000000000000000000000000001",
        )
        .unwrap();
        assert_eq!(
            w.sign_message("hello", false),
            Err(WalletError::ConfirmationRequired)
        );
        let sig1 = w.sign_message("hello", true).unwrap();
        let sig2 = w.sign_message("hello", true).unwrap();
        assert_eq!(sig1, sig2); // RFC 6979
        assert_eq!(sig1.len(), 132);
        assert!(sig1.ends_with("1b") || sig1.ends_with("1c"));
    }

    #[test]
    fn sign_legacy_tx_eip155_shape() {
        let w = EvmWallet::import_hex(
            "4646464646464646464646464646464646464646464646464646464646464646",
        )
        .unwrap();
        // مثال EIP-155 الرسمي: العنوان معروف.
        assert_eq!(
            w.address().unwrap(),
            "0x9d8A62f656a8d1615C1294fd71e9CFb3E4855A4F"
        );
        let tx = LegacyTx {
            nonce: 9,
            gas_price_wei: 20_000_000_000,
            gas_limit: 21_000,
            to: "0x3535353535353535353535353535353535353535".into(),
            value_wei: 1_000_000_000_000_000_000,
            data_hex: "".into(),
            chain_id: 1,
        };
        assert_eq!(
            w.sign_legacy_tx(&tx, false),
            Err(WalletError::ConfirmationRequired)
        );
        let signed = w.sign_legacy_tx(&tx, true).unwrap();
        // الناتج الرسمي في EIP-155 لهذه المعاملة والمفتاح.
        assert_eq!(
            signed,
            "0xf86c098504a817c800825208943535353535353535353535353535353535353535880de0b6b3a76400008025a028ef61340bd939bc2195fe537567866003e1a15d3c71ff63e1590620aa636276a067cbe9d8997f761aecb703304b3800ccf555c9f3dc64214b297fb1966a3b6d83"
        );
    }

    #[test]
    fn keystore_seal_unseal_and_balance() {
        let w = EvmWallet::create().unwrap();
        let sealed = w.seal("wallet-pass").unwrap();
        assert!(!sealed.contains(&to_hex(&w.private_key)));
        let opened = EvmWallet::unseal("wallet-pass", &sealed).unwrap();
        assert_eq!(opened.address(), w.address());
        assert!(EvmWallet::unseal("wrong", &sealed).is_err());
        assert_eq!(
            balance_eth_from_rpc_hex("0xde0b6b3a7640000").as_deref(),
            Some("1")
        );
        assert_eq!(
            balance_eth_from_rpc_hex("0x14d1120d7b160000").as_deref(),
            Some("1.5")
        );
        assert_eq!(balance_eth_from_rpc_hex("0x0").as_deref(), Some("0"));
    }

    #[test]
    fn lock_is_real_everything_refuses() {
        // REV4-04: بعد lock لا توقيع بمفتاح صفري ولا ختم
        // يدمر الخزنة ولا عنوان مخترع.
        let mut w = EvmWallet::import_hex(
            "0000000000000000000000000000000000000000000000000000000000000001",
        )
        .unwrap();
        assert!(!w.is_locked());
        assert!(w.address().is_ok());
        w.lock();
        assert!(w.is_locked());
        assert_eq!(w.address(), Err(WalletError::Locked));
        assert_eq!(w.address_bytes(), Err(WalletError::Locked));
        assert_eq!(w.seal("wallet-pass").err(), Some(WalletError::Locked));
        assert_eq!(w.sign_message("hello", true), Err(WalletError::Locked));
        assert_eq!(w.message_signing_summary("hello"), Err(WalletError::Locked));
        let tx = LegacyTx {
            nonce: 0,
            gas_price_wei: 1,
            gas_limit: 21000,
            to: "0x3535353535353535353535353535353535353535".into(),
            value_wei: 0,
            data_hex: String::new(),
            chain_id: 1,
        };
        assert_eq!(w.sign_legacy_tx(&tx, true), Err(WalletError::Locked));
        // قفل مكرر آمن ولا يعيد فتحًا.
        w.lock();
        assert_eq!(w.address(), Err(WalletError::Locked));
    }

    #[test]
    fn bridge_hex_import_tx_and_balance() {
        // C6-INT-WALLET: استيراد/معاملة/رصيد عبر جسر
        // wallet بدل فك hex المحلي، بدلالات مطابقة.
        let key = format!("0x{}1", "0".repeat(63));
        assert!(EvmWallet::import_hex(&key).is_ok());
        assert!(EvmWallet::import_hex(&"11".repeat(31)).is_err());
        let mut tx = LegacyTx {
            nonce: 0,
            gas_price_wei: 1,
            gas_limit: 21_000,
            to: format!("0x{}", "22".repeat(20)),
            value_wei: 0,
            data_hex: "deadbeef".into(),
            chain_id: 1,
        };
        assert!(tx.validate().is_ok());
        tx.data_hex = "abc".into();
        assert!(tx.validate().is_err());
        tx.data_hex = String::new();
        tx.to = "22".repeat(19);
        assert!(tx.validate().is_err());
        // رصيد فردي الخانات يُحشى كما كان، والفارغ رفض.
        assert_eq!(
            balance_eth_from_rpc_hex("0xf").as_deref(),
            Some("0.000000000000000015")
        );
        assert_eq!(balance_eth_from_rpc_hex(""), None);
        assert_eq!(balance_eth_from_rpc_hex("0x"), None);
    }

    #[test]
    fn non_ascii_hex_rejected_everywhere_not_panic() {
        // REV4-01 في مستدعي المحفظة: استيراد/معاملة/رصيد.
        assert_eq!(
            EvmWallet::import_hex("€a").err(),
            Some(WalletError::BadPrivateKey)
        );
        assert_eq!(
            EvmWallet::import_hex(&"€a".repeat(16)).err(),
            Some(WalletError::BadPrivateKey)
        );
        let tx = LegacyTx {
            nonce: 0,
            gas_price_wei: 1,
            gas_limit: 21000,
            to: "€a".repeat(10),
            value_wei: 0,
            data_hex: "€a".into(),
            chain_id: 1,
        };
        assert_eq!(tx.validate(), Err(WalletError::BadTransaction));
        assert_eq!(balance_eth_from_rpc_hex("0x€a"), None);
        assert_eq!(balance_eth_from_rpc_hex(""), None);
        assert_eq!(balance_eth_from_rpc_hex("0x"), None);
    }

    #[test]
    fn aad_purpose_swap_vault_wallet_rejected_and_legacy_migrates() {
        // REVSEC-06: حزمة غرض الخزنة بنفس كلمة المرور
        // وبنص طوله 32 بايتًا صالح الشكل كمفتاح لا تُفتح
        // محفظةً (AAD)، والعكس. دورات اختبار 1000.
        use crate::vault::{
            encrypt_legacy_v1_for_test, encrypt_with_password_for_iters, sealed_needs_upgrade,
            PURPOSE_PASSWORD_VAULT,
        };
        let key = [7u8; 32];
        let vault_sealed =
            encrypt_with_password_for_iters(PURPOSE_PASSWORD_VAULT, "wallet-pass", &key, 1000)
                .unwrap();
        assert_eq!(
            EvmWallet::unseal("wallet-pass", &vault_sealed).err(),
            Some(WalletError::Vault(VaultError::WrongPasswordOrCorrupt))
        );
        let wallet_sealed =
            encrypt_with_password_for_iters(PURPOSE_EVM_WALLET, "wallet-pass", &key, 1000).unwrap();
        assert!(wallet_sealed.starts_with("ONYX-VAULT-2 "));
        assert!(EvmWallet::unseal("wallet-pass", &wallet_sealed).is_ok());
        assert_eq!(
            crate::vault::decrypt_with_password_for(
                PURPOSE_PASSWORD_VAULT,
                "wallet-pass",
                &wallet_sealed
            ),
            Err(VaultError::WrongPasswordOrCorrupt)
        );
        // ملف محفظة V1 قديم يُفتح للترحيل ويُعلَّم للترقية،
        // وملف بدورات قليلة مرفوض صيغةً ولو سليم التشفير.
        let legacy = encrypt_legacy_v1_for_test("wallet-pass", &key, 1000).unwrap();
        assert!(sealed_needs_upgrade(&legacy));
        assert!(EvmWallet::unseal("wallet-pass", &legacy).is_ok());
        let weak =
            encrypt_with_password_for_iters(PURPOSE_EVM_WALLET, "wallet-pass", &key, 1).unwrap();
        assert_eq!(
            EvmWallet::unseal("wallet-pass", &weak).err(),
            Some(WalletError::Vault(VaultError::BadFormat))
        );
    }

    #[test]
    fn unseal_from_file_refuses_symlink_dest() {
        // REVSEC-03 جهة القراءة: wallet.vault رابط نحو
        // ضحية لا يُقرأ ولا يُمس؛ ملف حقيقي يُفتح.
        use crate::vault::encrypt_with_password_for_iters;
        let dir = std::env::temp_dir().join(format!(
            "onyx-wallet-test-{}-{}",
            std::process::id(),
            to_hex(&random_bytes(6).unwrap())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let key = [7u8; 32];
        let sealed =
            encrypt_with_password_for_iters(PURPOSE_EVM_WALLET, "wallet-pass", &key, 1000).unwrap();
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, &sealed).unwrap();
        let link = dir.join("wallet.vault");
        #[cfg(unix)]
        let link_created = std::os::unix::fs::symlink(&victim, &link).is_ok();
        #[cfg(windows)]
        let link_created = std::os::windows::fs::symlink_file(&victim, &link).is_ok();
        // Windows بلا صلاحية symlink: يُتخطى قسم الرابط فقط،
        // وفحص الملف الحقيقي أدناه يعمل دائمًا؛ Unix صارم.
        assert!(link_created || cfg!(windows), "symlink creation failed");
        if link_created {
            assert_eq!(
                EvmWallet::unseal_from_file("wallet-pass", &link).err(),
                Some(WalletError::Vault(VaultError::Io))
            );
        }
        let real = dir.join("real.vault");
        write_sealed_atomic(&real, sealed.as_bytes()).unwrap();
        assert!(EvmWallet::unseal_from_file("wallet-pass", &real).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
