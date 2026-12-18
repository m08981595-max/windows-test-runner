//! خزنة مشفرة محليًا — مرحلة 4 (كلمات مرور) و5 (مفتاح محفظة).
//!
//! الدراسة (بند 23): Brave Wallet يشتق مفتاحًا من كلمة مرور
//! المستخدم بـPBKDF2-HMAC-SHA256 بعدد 310000 دورة، ملح 32
//! بايت، nonce ‏12 بايت، ويشفر بـAES-256-GCM
//! (`components/brave_wallet/browser/password_encryptor.h`:
//! ‏`kPbkdf2Iterations=310000`، `kEncryptorSaltSize=32`،
//! ‏`kEncryptorNonceSize=12`). مدير كلمات مرور Brave يرث
//! Chromium (OSCrypt/DPAPI على ويندوز) — عندنا على CEF/Linux
//! لا DPAPI، فالخزنة بكلمة مرور مستخدم كما محفظة Brave.
//!
//! إعادة بنائنا بأقل: نفس أرقام الاشتقاق والملح والـnonce،
//! والتشفير ChaCha20-Poly1305 (AEAD بنفس فئة الأمان؛
//! AES-GCM غير متوفر في مخزننا المحلي — عيب/اختلاف موثق
//! في `docs/CORE-STAGE4-5-AR.md`، لا ادعاء تطابق صيغة).
//! لا نص صريح أبدًا: الملف على القرص ترويسة + hex مشفر فقط،
//! وكلمة مرور خاطئة تفشل مصادقة AEAD فلا يُفتح شيء.
//!
//! إصلاح C6-FIX-VAULT (REVSEC-03/05/06): الصيغة الجديدة
//! `ONYX-VAULT-2` تربط AAD بالغرض والترويسة كلها
//! (magic+دورات+ملح+nonce) فلا تُبدَّل حزمة خزنة بمحفظة
//! أو Sync ولو بنفس كلمة المرور. ملفات `ONYX-VAULT-1`
//! القديمة تُقرأ للترحيل فقط (بلا AAD كما خُتمت) ويلزم
//! إعادة ختمها عند أول فتح ناجح (`sealed_needs_upgrade`)؛
//! الختم الجديد دائمًا V2. فك أي صيغة بدورات أقل من
//! 310000 مرفوض `BadFormat` قبل الاشتقاق، فملف مزروع أو
//! مخفّض الدورات لا يُفتح ولا يُرقّى صامتًا. الكتابة على
//! القرص عبر `write_sealed_atomic`: مؤقت عشوائي الاسم
//! يُنشأ `O_EXCL` بصلاحيات 0600 منذ الإنشاء، لا يتبع
//! رابطًا مزروعًا، ثم rename ذري وfsync للملف والمجلد.

use std::io::Write;
use std::path::Path;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::Sha256;

use onyx_rust_passwords_core::shell_bridge::fill_origin_matches;
/// أصل الملء وبوابته وأسماء prefَيه من جسر
/// `onyx-rust-passwords-core` بدل مكرر `origin_of`
/// المحلي: دلالات مطابقة (http/https فقط، رفض userinfo،
/// منفذ افتراضي يُحذف)، وبوابة خاصة صريحة (REV4-02)
/// يفعّلها `pages_stage45` بقيم `profile.txt`.
pub use onyx_rust_passwords_core::shell_bridge::{
    autofill_allowed, origin_of, AUTOFILL_PRIVATE_WINDOWS_PREF, PASSWORD_FILL_ENABLED_PREF,
};
/// hex الخزنة/المحفظة من جسر `onyx-rust-wallet` بدل
/// المكرر المحلي (C6-INT-WALLET): بلا بادئة، وغير ASCII
/// رفض `None` لا انهيار (REV4-01). الأسماء القديمة باقية لمستدعي
/// shell الحاليين (`wallet_stage5` وغيره).
pub use onyx_rust_wallet::shell_bridge::{vault_from_hex as from_hex, vault_to_hex as to_hex};

pub const PBKDF2_ITERATIONS: u32 = 310_000;
pub const SALT_SIZE: usize = 32;
pub const NONCE_SIZE: usize = 12;
/// سقف دورات الفك: حد DoS لملف مزروع يطلب اشتقاقًا
/// لا نهائيًا. يُرفع مع `PBKDF2_ITERATIONS` إن رُفعت.
const MAX_DECRYPT_ITERATIONS: u32 = 1_000_000;
/// حد أدنى لدورات الفك (REVSEC-06): الإنتاج 310000 كما
/// الختم، فلا ملف شرعي أقل منه أصلًا. نسخة الاختبار
/// وحدها 1000 حتى لا تستغرق الاختبارات دقائق باشتقاق
/// كامل لكل حالة؛ `cfg(test)` لا يدخل البناء المسلَّم،
/// وحد الإنتاج مثبت بـdoctest على المكتبة الحقيقية.
#[cfg(not(test))]
const MIN_DECRYPT_ITERATIONS: u32 = PBKDF2_ITERATIONS;
#[cfg(test)]
const MIN_DECRYPT_ITERATIONS: u32 = 1_000;
const MAGIC_V1: &str = "ONYX-VAULT-1";
const MAGIC_V2: &str = "ONYX-VAULT-2";
/// أغراض AAD الثابتة في الكود: حزمة غرض لا تُفك لغرض
/// آخر ولو تطابقت كلمة المرور (REVSEC-06/REV4-11).
pub const PURPOSE_PASSWORD_VAULT: &str = "onyx-password-vault";
pub const PURPOSE_EVM_WALLET: &str = "onyx-evm-wallet";
pub const PURPOSE_SYNC_BUNDLE: &str = "onyx-sync-bundle";
const PURPOSE_GENERIC: &str = "onyx-generic";
/// حد حجم ملف مختوم مقروء: خزنة آلاف الإدخالات أصغر
/// بكثير؛ ما فوقه ملف مزروع/فاسد لا يُحمَّل في الذاكرة.
const MAX_SEALED_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultError {
    WrongPasswordOrCorrupt,
    BadFormat,
    RandomUnavailable,
    EmptyPassword,
    WeakPassword,
    /// فشل قراءة/كتابة ملف الخزنة على القرص (لا تفاصيل
    /// مسار/سر في الخطأ نفسه).
    Io,
}

/// عشوائية نظام التشغيل (CSPRNG): ‏`/dev/urandom` على
/// Unix، و`BCryptGenRandom` بعلم
/// `BCRYPT_USE_SYSTEM_PREFERRED_RNG` على Windows — مصدر
/// النظام نفسه الذي يستعمله Chromium/Brave هناك (DPAPI
/// حماية مفاتيح لا مصدر عشوائية، فلا محل له هنا). أي
/// فشل = `RandomUnavailable` مغلقًا، بلا بديل ضعيف
/// (وقت/عداد/‏pid) أبدًا: ملح الختم والـnonce واسم
/// المؤقت في `write_sealed_atomic` كلها تعتمد عليها،
/// وغيابها على Windows كان يُسقط كل كتابة وختم معًا
/// (CI run 50342852328: ‏44 فشلًا من هذا السبب وحده).
pub fn random_bytes(n: usize) -> Result<Vec<u8>, VaultError> {
    let mut buf = vec![0u8; n];
    fill_random(&mut buf)?;
    Ok(buf)
}

#[cfg(unix)]
fn fill_random(buf: &mut [u8]) -> Result<(), VaultError> {
    use std::io::Read;
    let mut f = std::fs::File::open("/dev/urandom").map_err(|_| VaultError::RandomUnavailable)?;
    f.read_exact(buf).map_err(|_| VaultError::RandomUnavailable)
}

/// الاستثناء الوحيد من `deny(unsafe_code)` في هذه
/// الوحدة، وضيق عمدًا: نداء واحد موثق من `bcrypt.dll`
/// (مكتبة نظام Windows، بلا تبعية Cargo جديدة). بمقبض
/// خوارزمية `NULL` يفرض توثيق Microsoft علم
/// `BCRYPT_USE_SYSTEM_PREFERRED_RNG` ويولّد من CSPRNG
/// النظام. الحالة غير الصفرية (NTSTATUS فشل) تُرفض
/// مغلقة ولا تُستعمل بايتات نصف مملوءة.
#[cfg(windows)]
#[allow(unsafe_code)]
fn fill_random(buf: &mut [u8]) -> Result<(), VaultError> {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            h_algorithm: *mut core::ffi::c_void,
            pb_buffer: *mut u8,
            cb_buffer: u32,
            dw_flags: u32,
        ) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
    // cbBuffer من نوع ULONG؛ التقطيع يبقي التحويل آمنًا
    // لأي n مهما كبر، لا لأحجامنا الحالية فقط.
    for chunk in buf.chunks_mut(1 << 20) {
        // SAFETY: المؤشر من شريحة حية قابلة للكتابة
        // بطولها نفسه الممرَّر، والمقبض NULL مع علم
        // CSPRNG النظام كما يشترط التوثيق، ولا احتفاظ
        // بالمؤشر بعد النداء.
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                chunk.as_mut_ptr(),
                chunk.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status != 0 {
            return Err(VaultError::RandomUnavailable);
        }
    }
    Ok(())
}

/// منصة بلا مصدر موثق عندنا: فشل مغلق صريح بدل
/// عشوائية مخترعة.
#[cfg(not(any(unix, windows)))]
fn fill_random(_buf: &mut [u8]) -> Result<(), VaultError> {
    Err(VaultError::RandomUnavailable)
}

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    // HMAC بحالات داخلية/خارجية جاهزة تُنسخ كل دورة
    // (310 ألف دورة كما Brave؛ بلا تخصيص لكل دورة).
    use sha2::Digest;
    let mut key_block = [0u8; 64];
    if password.len() > 64 {
        key_block[..32].copy_from_slice(&Sha256::digest(password));
    } else {
        key_block[..password.len()].copy_from_slice(password);
    }
    let mut ipad = [0u8; 64];
    let mut opad = [0u8; 64];
    for i in 0..64 {
        ipad[i] = key_block[i] ^ 0x36;
        opad[i] = key_block[i] ^ 0x5c;
    }
    let mut inner0 = Sha256::new();
    inner0.update(ipad);
    let mut outer0 = Sha256::new();
    outer0.update(opad);
    let hmac = |msg: &[u8]| -> [u8; 32] {
        let mut inner = inner0.clone();
        inner.update(msg);
        let mut outer = outer0.clone();
        outer.update(inner.finalize());
        outer.finalize().into()
    };
    let mut first = salt.to_vec();
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac(&first);
    let mut out = u;
    for _ in 1..iterations {
        u = hmac(&u);
        for i in 0..32 {
            out[i] ^= u[i];
        }
    }
    // تصفير مادة المفتاح الوسيطة (أفضل جهد: حالات
    // Sha256 الداخلية في inner0/outer0 لا واجهة تصفير
    // لها عندنا، تُسقط فقط).
    key_block.fill(0);
    ipad.fill(0);
    opad.fill(0);
    u.fill(0);
    first.fill(0);
    std::hint::black_box(&key_block);
    out
}

/// غرض AAD صالح: ثابت كود قصير من `[a-z0-9-]` فقط،
/// حتى لا غموض في تركيب AAD ولا غرض يختاره مدخل خارجي.
fn valid_purpose(purpose: &str) -> bool {
    !purpose.is_empty()
        && purpose.len() <= 64
        && purpose
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// AAD صيغة V2: الغرض والترويسة كلها مصادق عليها،
/// فعبث الدورات/الملح/الـnonce أو تبديل الغرض يفشل
/// مصادقة AEAD لا فحص شكل لاحقًا فقط.
fn aad_v2(purpose: &str, iterations: u32, salt: &[u8], nonce: &[u8]) -> Vec<u8> {
    let mut aad =
        Vec::with_capacity(MAGIC_V2.len() + purpose.len() + 4 + salt.len() + nonce.len() + 3);
    aad.extend_from_slice(MAGIC_V2.as_bytes());
    aad.push(0);
    aad.extend_from_slice(purpose.as_bytes());
    aad.push(0);
    aad.extend_from_slice(&iterations.to_be_bytes());
    aad.extend_from_slice(salt);
    aad.extend_from_slice(nonce);
    aad
}

/// تشفير بايتات بكلمة مرور لغرض عام؛ الناتج نص قابل
/// للحفظ في ملف:
/// `ONYX-VAULT-2 <iterations> <salt_hex> <nonce_hex> <ct_hex>`
/// الخزنة والمحفظة وSync تستعمل `encrypt_with_password_for`
/// بغرضها الثابت، لا هذه العامة، حتى لا تُبدَّل الحزم.
pub fn encrypt_with_password(password: &str, plaintext: &[u8]) -> Result<String, VaultError> {
    encrypt_core(PURPOSE_GENERIC, password, plaintext, PBKDF2_ITERATIONS)
}

/// ختم V2 مربوط بغرض ثابت (`PURPOSE_*`): فكه لغرض آخر
/// يفشل ولو بنفس كلمة المرور.
pub fn encrypt_with_password_for(
    purpose: &str,
    password: &str,
    plaintext: &[u8],
) -> Result<String, VaultError> {
    encrypt_core(purpose, password, plaintext, PBKDF2_ITERATIONS)
}

/// نسخة دورات مخصصة للاختبارات فقط (REV4-10): الواجهة
/// الإنتاجية لا تسمح بخفض دورات PBKDF2 عن 310000.
#[cfg(test)]
pub fn encrypt_with_password_iters(
    password: &str,
    plaintext: &[u8],
    iterations: u32,
) -> Result<String, VaultError> {
    encrypt_core(PURPOSE_GENERIC, password, plaintext, iterations)
}

#[cfg(test)]
pub fn encrypt_with_password_for_iters(
    purpose: &str,
    password: &str,
    plaintext: &[u8],
    iterations: u32,
) -> Result<String, VaultError> {
    encrypt_core(purpose, password, plaintext, iterations)
}

/// ختم V1 بلا AAD كما كان، لاختبارات الترحيل فقط:
/// يثبت أن ملفًا قديمًا شرعيًا ما زال يُفتح ثم يُرقّى.
/// لا مستدعي إنتاجي له إطلاقًا.
#[cfg(test)]
pub(crate) fn encrypt_legacy_v1_for_test(
    password: &str,
    plaintext: &[u8],
    iterations: u32,
) -> Result<String, VaultError> {
    if password.is_empty() {
        return Err(VaultError::EmptyPassword);
    }
    let salt = random_bytes(SALT_SIZE)?;
    let nonce = random_bytes(NONCE_SIZE)?;
    let mut key = pbkdf2_hmac_sha256(password.as_bytes(), &salt, iterations);
    let cipher = ChaCha20Poly1305::new(&Key::try_from(key.as_slice()).expect("32-byte key"));
    let ct = cipher.encrypt(
        &Nonce::try_from(nonce.as_slice()).expect("12-byte nonce"),
        plaintext,
    );
    key.fill(0);
    std::hint::black_box(&key);
    let ct = ct.map_err(|_| VaultError::WrongPasswordOrCorrupt)?;
    Ok(format!(
        "{MAGIC_V1} {iterations} {} {} {}",
        to_hex(&salt),
        to_hex(&nonce),
        to_hex(&ct)
    ))
}

fn encrypt_core(
    purpose: &str,
    password: &str,
    plaintext: &[u8],
    iterations: u32,
) -> Result<String, VaultError> {
    if !valid_purpose(purpose) {
        return Err(VaultError::BadFormat);
    }
    if password.is_empty() {
        return Err(VaultError::EmptyPassword);
    }
    if password.chars().count() < 8 {
        return Err(VaultError::WeakPassword);
    }
    let salt = random_bytes(SALT_SIZE)?;
    let nonce = random_bytes(NONCE_SIZE)?;
    let mut key = pbkdf2_hmac_sha256(password.as_bytes(), &salt, iterations);
    let cipher = ChaCha20Poly1305::new(&Key::try_from(key.as_slice()).expect("32-byte key"));
    let aad = aad_v2(purpose, iterations, &salt, &nonce);
    let ct = cipher.encrypt(
        &Nonce::try_from(nonce.as_slice()).expect("12-byte nonce"),
        Payload {
            msg: plaintext,
            aad: &aad,
        },
    );
    key.fill(0);
    std::hint::black_box(&key);
    let ct = ct.map_err(|_| VaultError::WrongPasswordOrCorrupt)?;
    Ok(format!(
        "{MAGIC_V2} {iterations} {} {} {}",
        to_hex(&salt),
        to_hex(&nonce),
        to_hex(&ct)
    ))
}

/// فك حزمة غرض عام. دورات أقل من حد الإنتاج مرفوضة
/// قبل أي اشتقاق ولو كانت الحزمة سليمة التشفير:
///
/// ```
/// use onyx_rust_shell::vault::{decrypt_with_password, VaultError};
/// let weak = format!(
///     "ONYX-VAULT-2 1 {} {} {}",
///     "00".repeat(32),
///     "00".repeat(12),
///     "00".repeat(16)
/// );
/// assert_eq!(
///     decrypt_with_password("master-pass", &weak),
///     Err(VaultError::BadFormat)
/// );
/// ```
pub fn decrypt_with_password(password: &str, sealed: &str) -> Result<Vec<u8>, VaultError> {
    decrypt_core(PURPOSE_GENERIC, password, sealed)
}

/// فك حزمة لغرض ثابت. V2 لا تُفك إلا لغرضها؛ V1
/// القديمة (بلا AAD) تُقبل هنا للترحيل فقط، ويلزم
/// المستدعي إعادة ختمها V2 عند أول فتح ناجح إن قال
/// `sealed_needs_upgrade` نعم، وإلا بقي تبديل الغرض
/// ممكنًا على الملف القديم وحده.
pub fn decrypt_with_password_for(
    purpose: &str,
    password: &str,
    sealed: &str,
) -> Result<Vec<u8>, VaultError> {
    decrypt_core(purpose, password, sealed)
}

fn decrypt_core(purpose: &str, password: &str, sealed: &str) -> Result<Vec<u8>, VaultError> {
    if !valid_purpose(purpose) {
        return Err(VaultError::BadFormat);
    }
    let parts: Vec<&str> = sealed.split_whitespace().collect();
    if parts.len() != 5 || (parts[0] != MAGIC_V1 && parts[0] != MAGIC_V2) {
        return Err(VaultError::BadFormat);
    }
    let iterations: u32 = parts[1].parse().map_err(|_| VaultError::BadFormat)?;
    // REVSEC-06: حد أدنى صارم قبل الاشتقاق؛ ملف بدورات
    // قليلة (مزروع/مخفّض) يُرفض صيغةً لا يُفتح بتحذير.
    if !(MIN_DECRYPT_ITERATIONS..=MAX_DECRYPT_ITERATIONS).contains(&iterations) {
        return Err(VaultError::BadFormat);
    }
    let salt = from_hex(parts[2]).ok_or(VaultError::BadFormat)?;
    let nonce = from_hex(parts[3]).ok_or(VaultError::BadFormat)?;
    let ct = from_hex(parts[4]).ok_or(VaultError::BadFormat)?;
    // وسم Poly1305 وحده 16 بايتًا؛ أقصر من ذلك فاسد شكلًا.
    if salt.len() != SALT_SIZE || nonce.len() != NONCE_SIZE || ct.len() < 16 {
        return Err(VaultError::BadFormat);
    }
    let mut key = pbkdf2_hmac_sha256(password.as_bytes(), &salt, iterations);
    let cipher = ChaCha20Poly1305::new(&Key::try_from(key.as_slice()).expect("32-byte key"));
    let nonce_arr = Nonce::try_from(nonce.as_slice()).expect("12-byte nonce");
    let pt = if parts[0] == MAGIC_V2 {
        let aad = aad_v2(purpose, iterations, &salt, &nonce);
        cipher.decrypt(
            &nonce_arr,
            Payload {
                msg: ct.as_ref(),
                aad: &aad,
            },
        )
    } else {
        // V1 ترحيل فقط: بلا AAD كما خُتمت قديمًا.
        cipher.decrypt(&nonce_arr, ct.as_ref())
    };
    key.fill(0);
    std::hint::black_box(&key);
    pt.map_err(|_| VaultError::WrongPasswordOrCorrupt)
}

/// هل الحزمة ليست بالصيغة الحالية (V2 بدورات الختم
/// الحالية على الأقل)؟ بعد فتح ناجح، `true` تعني:
/// أعد الختم واكتب ذريًا فورًا (ترحيل V1→V2 أو رفع
/// دورات مستقبلي)، ولا تنتظر تعديلًا لاحقًا من المستخدم.
/// حزمة مشوّهة ترجع `true` أيضًا (ليست حالية)، لكنها
/// لن تنجح في الفتح أصلًا فلا ترحيل لها.
pub fn sealed_needs_upgrade(sealed: &str) -> bool {
    let parts: Vec<&str> = sealed.split_whitespace().collect();
    if parts.len() != 5 || parts[0] != MAGIC_V2 {
        return true;
    }
    match parts[1].parse::<u32>() {
        Ok(iterations) => iterations < PBKDF2_ITERATIONS,
        Err(_) => true,
    }
}

// ---------- كتابة/قراءة ملف مختوم بأمان (REVSEC-03) ----------

/// استبدال وجهة بمؤقت عبر rename. على Unix ذري ولا
/// يحتاج إعادة. على Windows ‏`MoveFileEx` بالاستبدال
/// يفشل عابرًا بـ`ERROR_ACCESS_DENIED` (5) أو
/// `ERROR_SHARING_VIOLATION` (32) إن تنافس كاتبون على
/// الوجهة نفسها أو كانت مفتوحة لحظيًا (ظهر في تشغيل
/// Wine لاختبار الكاتبين المتزامنين: كاتب من ثمانية
/// سقط بـPermissionDenied)؛ إعادة محدودة بتراجع قصير
/// هي ممارسة Windows القياسية هنا. لا تُضعف أمانًا:
/// كل محاولة تستبدل الوجهة نفسها (رابط مزروع يزول
/// ولا يُتبع)، وبعد الحد يفشل مغلقًا ويُحذف المؤقت
/// في المستدعي. أخطاء أخرى لا تُعاد.
pub(crate) fn rename_replace(tmp: &Path, dest: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let mut attempt = 0u32;
        loop {
            match std::fs::rename(tmp, dest) {
                Ok(()) => return Ok(()),
                Err(e) if attempt < 50 && matches!(e.raw_os_error(), Some(5) | Some(32)) => {
                    attempt += 1;
                    std::thread::sleep(std::time::Duration::from_millis(u64::from(
                        attempt.min(10),
                    )));
                }
                Err(e) => return Err(e),
            }
        }
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(tmp, dest)
    }
}

/// كتابة ذرية آمنة لملف مختوم (خزنة/محفظة):
///
/// - مؤقت باسم عشوائي غير متوقع في نفس المجلد يُنشأ
///   `create_new` (`O_EXCL`) فلا يتبع رابطًا أو ملفًا
///   مزروعًا بأي اسم، ومنه `{name}.tmp` المتوقع قديمًا؛
///   إن غابت العشوائية تفشل الكتابة ولا ترجع لاسم متوقع.
/// - صلاحيات 0600 منذ الإنشاء على Unix (mode عند الفتح
///   ثم تثبيت صريح بعدها، فلا نافذة أوسع ولا أثر umask).
/// - كتابة كاملة + fsync للملف، تحقق أن المؤقت ما زال
///   نفس inode بلا روابط إضافية، ثم rename فوق الوجهة:
///   وجهة رابط مزروع تُستبدل هي نفسها ولا يُكتب هدفها.
/// - fsync لمجلد الوجهة بعد rename حتى يثبت الاستبدال.
/// - أي فشل يحذف المؤقت الذي أنشأناه ويترك الوجهة كما هي.
/// - مجلد وجهة غير موجود يُنشأ 0700 على Unix؛ مجلد قائم
///   لا تُغيَّر صلاحياته هنا (فرض 0700 على البروفايل
///   مسؤولية المضيف، موثق في تقرير الإصلاح).
///
/// حدود صريحة: مهاجم بنفس uid يبدّل المؤقت بين التحقق
/// وrename سباقًا ضيقًا لا يغلقه std وحده (يلزم
/// openat/renameat2 بـunsafe ممنوع في المكتبة)؛ الزرع
/// المسبق — هجوم REVSEC-03 — مغلق. على Windows لا
/// ACL صريحة بعد؛ `create_new`+rename فقط.
pub fn write_sealed_atomic(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let file_name = path
        .file_name()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "no file name"))?;
    let parent: &Path = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.exists() {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(parent)?;
    }
    // إنشاء المؤقت حصريًا؛ تصادم اسم عشوائي يعيد المحاولة
    // باسم جديد، وأي خطأ آخر يفشل مغلقًا.
    let mut tmp_path = None;
    let mut tmp_file = None;
    for _ in 0..16 {
        let rand = random_bytes(8).map_err(|_| std::io::Error::other("random unavailable"))?;
        let candidate = parent.join(format!(
            ".{}.tmp-{}-{}",
            file_name.to_string_lossy(),
            std::process::id(),
            to_hex(&rand)
        ));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&candidate) {
            Ok(f) => {
                tmp_path = Some(candidate);
                tmp_file = Some(f);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    let tmp_path = tmp_path.ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::AlreadyExists, "temp name collision")
    })?;
    let mut tmp_file = tmp_file.expect("temp file with temp path");
    let result = (|| -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // mode الإنشاء قد يضيّقه umask؛ التثبيت يجعلها
            // 0600 بالضبط، ولم تكن أوسع منها لحظة واحدة.
            tmp_file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        tmp_file.write_all(contents)?;
        tmp_file.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            // المؤقت على القرص يجب أن يكون نفس inode الذي
            // فتحناه، ملفًا عاديًا بلا رابط صلب إضافي؛
            // غير ذلك عبث أثناء الكتابة: ارفض ولا تسمِّ.
            let opened = tmp_file.metadata()?;
            let on_disk = std::fs::symlink_metadata(&tmp_path)?;
            if !on_disk.is_file()
                || on_disk.dev() != opened.dev()
                || on_disk.ino() != opened.ino()
                || on_disk.nlink() != 1
            {
                return Err(std::io::Error::other("temp file replaced during write"));
            }
        }
        drop(tmp_file);
        // rename يستبدل الوجهة نفسها: رابط وجهة مزروع
        // يزول ولا يُمس هدفه، وملف قائم بصلاحيات واسعة
        // يُستبدل بملفنا 0600.
        rename_replace(&tmp_path, path)?;
        #[cfg(unix)]
        {
            // ثبات الاستبدال نفسه عبر انقطاع كهرباء.
            std::fs::File::open(parent)?.sync_all()?;
        }
        Ok(())
    })();
    if result.is_err() {
        // حذف مؤقتنا فقط (اسم عشوائي أنشأناه حصريًا)؛
        // بعد rename ناجح لا وجود له فلا حذف أصلًا.
        let _ = std::fs::remove_file(&tmp_path);
    }
    result
}

/// قراءة ملف مختوم بلا اتباع روابط: وجهة رابط (مزروع
/// أو بقايا هجوم قديم) تُرفض، وملف غير عادي أو أكبر
/// من الحد يُرفض، قبل تحميل أي محتوى. على Unix يُقارن
/// inode المفتوح بـlstat لتضييق سباق التبديل.
pub fn read_sealed_file(path: &Path) -> std::io::Result<String> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_SEALED_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "sealed path is not a regular file within size limit",
        ));
    }
    let mut file = std::fs::File::open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let opened = file.metadata()?;
        if !opened.is_file() || opened.dev() != meta.dev() || opened.ino() != meta.ino() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "sealed file replaced during open",
            ));
        }
    }
    let mut text = String::new();
    use std::io::Read;
    std::io::Read::by_ref(&mut file)
        .take(MAX_SEALED_FILE_BYTES + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > MAX_SEALED_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "sealed file exceeds size limit",
        ));
    }
    Ok(text)
}

// ---------- خزنة كلمات المرور ----------

/// بلا `Clone` (REVSEC-05): نسخة إدخال تنجو من قفل
/// الخزنة وتبقي كلمة المرور مقروءة؛ النسخ يجب أن يكون
/// مستحيلًا بنيويًا كما محفظة EVM، والعرض يستعير تحت
/// القفل لا ينسخ الإدخالات.
///
/// ```compile_fail
/// use onyx_rust_shell::vault::PasswordEntry;
/// let e = PasswordEntry {
///     origin: "https://example.com".into(),
///     username: "u".into(),
///     password: "p".into(),
///     created_unix: 1,
/// };
/// let _copy = e.clone();
/// ```
#[derive(PartialEq, Eq)]
pub struct PasswordEntry {
    pub origin: String,
    pub username: String,
    pub password: String,
    pub created_unix: i64,
}

/// Debug محجّب (REV4-07): لا كلمة مرور ولا مستخدم في
/// أي سجل/رسالة خطأ عبر `{:?}`.
impl std::fmt::Debug for PasswordEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasswordEntry")
            .field("origin", &self.origin)
            .field("username", &"***")
            .field("password", &"***")
            .field("created_unix", &self.created_unix)
            .finish()
    }
}

/// إسقاط الإدخال يصفّر سرّيه في تخصيصيهما (أفضل جهد
/// بلا zeroize): حذف/استبدال/قفل لا يترك النص كما هو
/// في ذاكرة محررة بلا تصفير.
impl Drop for PasswordEntry {
    fn drop(&mut self) {
        for secret in [&mut self.password, &mut self.username] {
            let mut bytes = std::mem::take(secret).into_bytes();
            bytes.fill(0);
            std::hint::black_box(&bytes);
        }
    }
}

/// بلا `Clone` (REVSEC-05): قفل نسخة لا يترك نسخًا حية
/// بأسرارها؛ من يحتاج العرض يستعير `entries` تحت قفله.
///
/// ```compile_fail
/// use onyx_rust_shell::vault::PasswordVault;
/// let v = PasswordVault::default();
/// let _copy = v.clone();
/// ```
#[derive(Default)]
pub struct PasswordVault {
    pub entries: Vec<PasswordEntry>,
}

impl std::fmt::Debug for PasswordVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // عدد فقط: لا إدخالات ولا أسرار في Debug.
        f.debug_struct("PasswordVault")
            .field("entries_len", &self.entries.len())
            .finish()
    }
}

impl PasswordVault {
    /// قفل حقيقي: تصفير بايتات كلمات المرور/المستخدمين
    /// في تخصيصاتها نفسها ثم إفراغ القائمة، فلا تبقى
    /// نسخة قابلة للاستعمال بعد القفل (REV4-04 نظيره
    /// في المحفظة)، وبلا `Clone` أصلًا (REVSEC-05).
    /// التصفير بلا مكتبة zeroize: أفضل جهد موثق، ولا
    /// ضمان ضد نسخ يدوية لحقول صريحة بيد مستدعي يعرضها.
    pub fn lock(&mut self) {
        for e in &mut self.entries {
            for secret in [&mut e.password, &mut e.username] {
                let mut bytes = std::mem::take(secret).into_bytes();
                bytes.fill(0);
                std::hint::black_box(&bytes);
            }
        }
        self.entries.clear();
        self.entries.shrink_to_fit();
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// حفظ/تحديث: نفس الأصل+المستخدم يُستبدل (سلوك مديري
    /// كلمات المرور)، لا تكرار صامت.
    pub fn save(&mut self, mut entry: PasswordEntry) {
        // تقنين الأصل عند الحفظ (REV4-13): رابط كامل أو
        // مضيف بأحرف كبيرة/منفذ افتراضي يُحفظ أصلًا
        // مقنّنًا يطابق الملء، بدل إدخال ميت لا يطابق
        // أبدًا. أصل غير صالح أصلًا يبقى كما هو هنا؛
        // رفضه عند الإدخال مسؤولية واجهة `pages_stage45`.
        if let Some(origin) = origin_of(&entry.origin) {
            entry.origin = origin;
        }
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.origin == entry.origin && e.username == entry.username)
        {
            *e = entry;
        } else {
            self.entries.push(entry);
        }
    }
    pub fn remove(&mut self, origin: &str, username: &str) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|e| !(e.origin == origin && e.username == username));
        self.entries.len() != before
    }
    /// إدخالات الملء لهذا الرابط: مطابقة أصل تامة فقط.
    pub fn for_url(&self, url: &str) -> Vec<&PasswordEntry> {
        // مطابقة أصل الملء من جسر passwords-core:
        // تامة بعد تقنين الرابط، لا عبر أصول مختلفة.
        self.entries
            .iter()
            .filter(|e| fill_origin_matches(&e.origin, url))
            .collect()
    }
    fn to_plaintext(&self) -> String {
        // تهريب \t و\n حتى لا يكسر إدخالٌ الصيغة.
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('\t', "\\t")
                .replace('\r', "\\r")
                .replace('\n', "\\n")
        };
        self.entries
            .iter()
            .map(|e| {
                format!(
                    "{}\t{}\t{}\t{}",
                    esc(&e.origin),
                    esc(&e.username),
                    esc(&e.password),
                    e.created_unix
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    fn from_plaintext(text: &str) -> Result<Self, VaultError> {
        // فك هروب بمرور واحد: تسلسل replace يفسد كلمة
        // فيها \\t حرفيًا (S45-06).
        let unesc = |s: &str| {
            let mut out = String::new();
            let mut chars = s.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    match chars.next() {
                        Some('t') => out.push('\t'),
                        Some('n') => out.push('\n'),
                        Some('r') => out.push('\r'),
                        Some(other) => out.push(other),
                        None => out.push('\\'),
                    }
                } else {
                    out.push(c);
                }
            }
            out
        };
        let mut entries = Vec::new();
        for line in text.lines().filter(|l| !l.is_empty()) {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() != 4 {
                return Err(VaultError::BadFormat);
            }
            entries.push(PasswordEntry {
                origin: unesc(f[0]),
                username: unesc(f[1]),
                password: unesc(f[2]),
                created_unix: f[3].parse().map_err(|_| VaultError::BadFormat)?,
            });
        }
        Ok(PasswordVault { entries })
    }
    pub fn seal(&self, password: &str) -> Result<String, VaultError> {
        let mut pt = self.to_plaintext().into_bytes();
        let sealed = encrypt_with_password_for(PURPOSE_PASSWORD_VAULT, password, &pt);
        pt.fill(0);
        std::hint::black_box(&pt);
        sealed
    }
    #[cfg(test)]
    pub fn seal_iters(&self, password: &str, iterations: u32) -> Result<String, VaultError> {
        let mut pt = self.to_plaintext().into_bytes();
        let sealed =
            encrypt_with_password_for_iters(PURPOSE_PASSWORD_VAULT, password, &pt, iterations);
        pt.fill(0);
        std::hint::black_box(&pt);
        sealed
    }
    /// ختم وكتابة ذرية آمنة 0600 في خطوة واحدة
    /// (REVSEC-03): المستدعي لا يكتب الخزنة بيده أبدًا.
    pub fn seal_to_file(&self, password: &str, path: &Path) -> Result<(), VaultError> {
        let sealed = self.seal(password)?;
        write_sealed_atomic(path, sealed.as_bytes()).map_err(|_| VaultError::Io)
    }
    pub fn unseal(password: &str, sealed: &str) -> Result<Self, VaultError> {
        let pt = decrypt_with_password_for(PURPOSE_PASSWORD_VAULT, password, sealed)?;
        let mut text = String::from_utf8(pt).map_err(|_| VaultError::BadFormat)?;
        let vault = Self::from_plaintext(&text);
        // تصفير نسخة النص الصريح بعد التحليل (أفضل جهد).
        let mut bytes = std::mem::take(&mut text).into_bytes();
        bytes.fill(0);
        std::hint::black_box(&bytes);
        vault
    }
    /// فتح من ملف بلا اتباع رابط مزروع (`read_sealed_file`).
    /// إن كان الملف V1 قديمًا، على المستدعي بعد النجاح
    /// إعادة `seal_to_file` فورًا للترحيل إلى V2.
    pub fn unseal_from_file(password: &str, path: &Path) -> Result<Self, VaultError> {
        let sealed = read_sealed_file(path).map_err(|_| VaultError::Io)?;
        Self::unseal(password, sealed.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbkdf2_known_vector() {
        // متجه PBKDF2-HMAC-SHA256 المعروف: password/salt/1 دورة.
        let k = pbkdf2_hmac_sha256(b"password", b"salt", 1);
        assert_eq!(
            to_hex(&k),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        let k2 = pbkdf2_hmac_sha256(b"password", b"salt", 2);
        assert_eq!(
            to_hex(&k2),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
    }

    #[test]
    fn random_bytes_os_csprng_lengths_and_distinct() {
        // حارس انحدار Windows (CI 50342852328): المصدر
        // كان /dev/urandom وحده ففشل كل ختم وكتابة هناك.
        // يعمل على المنصتين: أطوال دقيقة، صفر فارغ،
        // وسحبتان 32 بايت مختلفتان (تصادمهما احتمال
        // مهمل إن كان المصدر CSPRNG حقيقيًا).
        assert_eq!(random_bytes(0).unwrap().len(), 0);
        assert_eq!(random_bytes(8).unwrap().len(), 8);
        let a = random_bytes(32).unwrap();
        let b = random_bytes(32).unwrap();
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert!(a.iter().any(|&x| x != 0));
    }

    #[test]
    fn vault_roundtrip_wrong_password_and_no_plaintext() {
        let mut v = PasswordVault::default();
        v.save(PasswordEntry {
            origin: "https://example.com".into(),
            username: "abdullah".into(),
            password: "S3cret!DoNotLeak".into(),
            created_unix: 42,
        });
        let sealed = v.seal_iters("master-pass", 1000).unwrap();
        assert!(!sealed.contains("S3cret!DoNotLeak"));
        assert!(!sealed.contains("abdullah"));
        assert_eq!(
            PasswordVault::unseal("wrong", &sealed).err(),
            Some(VaultError::WrongPasswordOrCorrupt)
        );
        let opened = PasswordVault::unseal("master-pass", &sealed).unwrap();
        assert_eq!(opened.entries, v.entries);
        // عبث ببايت واحد يفشل المصادقة.
        let mut tampered = sealed.clone();
        tampered.push('0');
        tampered.push('0');
        assert!(PasswordVault::unseal("master-pass", &tampered).is_err());
    }

    #[test]
    fn save_replaces_and_autofill_origin_exact() {
        let mut v = PasswordVault::default();
        for pw in ["old", "new"] {
            v.save(PasswordEntry {
                origin: "https://example.com".into(),
                username: "u".into(),
                password: pw.into(),
                created_unix: 1,
            });
        }
        assert_eq!(v.entries.len(), 1);
        assert_eq!(v.entries[0].password, "new");
        assert_eq!(v.for_url("https://example.com/login").len(), 1);
        assert_eq!(v.for_url("https://evil-example.com/login").len(), 0);
        assert_eq!(v.for_url("http://example.com/login").len(), 0);
        assert!(v.remove("https://example.com", "u"));
    }

    #[test]
    fn origin_parsing() {
        assert_eq!(
            origin_of("https://Example.COM:8443/a?b").as_deref(),
            Some("https://example.com:8443")
        );
        assert_eq!(origin_of("file:///etc/passwd"), None);
        assert_eq!(origin_of("onyx://settings"), None);
        // S45-06: userinfo مرفوض، منفذ افتراضي يُطبَّع،
        // مخطط كبير يقبل ويُطبَّع.
        assert_eq!(origin_of("https://example.com@evil.com/"), None);
        assert_eq!(
            origin_of("HTTPS://Example.COM:443/a").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            origin_of("http://example.com:80/a").as_deref(),
            Some("http://example.com")
        );
    }

    #[test]
    fn bridge_save_normalizes_origin_and_autofill_gate() {
        // C6-INT-WALLET: الحفظ يقنّن الأصل عبر جسر
        // passwords-core فلا إدخال ميت (REV4-13).
        let mut v = PasswordVault::default();
        v.save(PasswordEntry {
            origin: "https://EXAMPLE.com:443/login?next=/x".into(),
            username: "u".into(),
            password: "p".into(),
            created_unix: 1,
        });
        assert_eq!(v.entries[0].origin, "https://example.com");
        assert_eq!(v.for_url("https://example.com/other").len(), 1);
        assert_eq!(v.for_url("https://example.com./other").len(), 0);
        // بوابة REV4-02 وأسماء prefَيها من الجسر.
        assert!(autofill_allowed(true, false, false));
        assert!(!autofill_allowed(false, false, true));
        assert!(!autofill_allowed(true, true, false));
        assert!(autofill_allowed(true, true, true));
        assert_eq!(
            PASSWORD_FILL_ENABLED_PREF,
            "brave.password_manager.fill_enabled"
        );
        assert_eq!(
            AUTOFILL_PRIVATE_WINDOWS_PREF,
            "brave.autofill_private_windows"
        );
        // صيغة hex الخزنة من جسر wallet بلا بادئة.
        assert_eq!(to_hex(&[0x00, 0x0f, 0xff]), "000fff");
    }

    #[test]
    fn vault_escape_roundtrip_literal_backslash() {
        let mut v = PasswordVault::default();
        v.save(PasswordEntry {
            origin: "https://example.com".into(),
            username: "u\\tser".into(),
            password: "p\\t\\n\\\\end".into(),
            created_unix: 7,
        });
        let sealed = v.seal_iters("master-pass", 1000).unwrap();
        let opened = PasswordVault::unseal("master-pass", &sealed).unwrap();
        assert_eq!(opened.entries, v.entries);
        assert_eq!(
            v.seal_iters("short", 1000).err(),
            Some(VaultError::WeakPassword)
        );
    }

    #[test]
    fn from_hex_non_ascii_rejected_not_panic() {
        // REV4-01: كلها كانت/قد تنهار بفهرسة UTF-8.
        for bad in ["€a", "€€", "a€", "éé", "0x€a", "zz", "abc", "0x1", "12 34"] {
            assert_eq!(from_hex(bad), None, "{bad:?}");
        }
        assert_eq!(from_hex(""), Some(vec![]));
        assert_eq!(from_hex(" 0x00ffAB "), Some(vec![0x00, 0xff, 0xab]));
        assert_eq!(
            from_hex(&to_hex(&[0u8, 1, 254, 255])),
            Some(vec![0, 1, 254, 255])
        );
        // فك خزنة بمدخل غير ASCII: خطأ صيغة لا انهيار.
        let sealed = format!(
            "ONYX-VAULT-1 1 {} {} {}",
            "€a".repeat(16),
            "00".repeat(12),
            "00"
        );
        assert_eq!(
            decrypt_with_password("master-pass", &sealed).err(),
            Some(VaultError::BadFormat)
        );
    }

    #[test]
    fn debug_redacted_and_lock_clears_and_cr_roundtrip() {
        let mut v = PasswordVault::default();
        v.save(PasswordEntry {
            origin: "https://example.com".into(),
            username: "hidden-user".into(),
            password: "hidden-pass\r".into(),
            created_unix: 9,
        });
        let dbg = format!("{:?} {:?}", v, v.entries[0]);
        assert!(
            !dbg.contains("hidden-pass") && !dbg.contains("hidden-user"),
            "{dbg}"
        );
        // \r ختامي ينجو ذهابًا وعودة (REV4-14).
        let sealed = v.seal_iters("master-pass", 1000).unwrap();
        assert_eq!(
            PasswordVault::unseal("master-pass", &sealed)
                .unwrap()
                .entries,
            v.entries
        );
        v.lock();
        assert!(v.is_empty() && v.entries.is_empty());
    }

    #[test]
    fn low_pbkdf2_iterations_rejected_even_if_correctly_sealed() {
        // REVSEC-06 هجوميًا: حزمة سليمة التشفير فعلًا
        // بدورات قليلة (1/2/999) تُرفض صيغةً قبل الفك،
        // لا تُفتح بلا تحذير. حد اختبارنا 1000 وحد
        // الإنتاج 310000 مثبت بالـdoctest على المكتبة.
        for iters in [1u32, 2, 999] {
            let sealed = encrypt_with_password_for_iters(
                PURPOSE_PASSWORD_VAULT,
                "master-pass",
                b"secret",
                iters,
            )
            .unwrap();
            assert_eq!(
                decrypt_with_password_for(PURPOSE_PASSWORD_VAULT, "master-pass", &sealed),
                Err(VaultError::BadFormat),
                "iters {iters}"
            );
        }
        // فوق السقف وبلا رقم: رفض صيغة بلا اشتقاق.
        for bad_iters in ["0", "1000001", "99999999999999999999", "abc", "-5"] {
            let sealed = format!(
                "ONYX-VAULT-2 {bad_iters} {} {} {}",
                "00".repeat(32),
                "00".repeat(12),
                "00".repeat(16)
            );
            assert_eq!(
                decrypt_with_password("master-pass", &sealed),
                Err(VaultError::BadFormat),
                "{bad_iters}"
            );
        }
    }

    #[test]
    fn aad_binds_purpose_and_header() {
        // REVSEC-06: نفس كلمة المرور، غرض آخر = فشل
        // مصادقة؛ وعبث ترويسة V2 (دورات/ملح) فشل كذلك.
        let sealed = encrypt_with_password_for_iters(
            PURPOSE_PASSWORD_VAULT,
            "master-pass",
            b"vault-plaintext",
            1000,
        )
        .unwrap();
        assert!(sealed.starts_with("ONYX-VAULT-2 1000 "));
        assert_eq!(
            decrypt_with_password_for(PURPOSE_PASSWORD_VAULT, "master-pass", &sealed).unwrap(),
            b"vault-plaintext"
        );
        for wrong_purpose in [PURPOSE_EVM_WALLET, PURPOSE_SYNC_BUNDLE, PURPOSE_GENERIC] {
            assert_eq!(
                decrypt_with_password_for(wrong_purpose, "master-pass", &sealed),
                Err(VaultError::WrongPasswordOrCorrupt),
                "{wrong_purpose}"
            );
        }
        assert_eq!(
            decrypt_with_password("master-pass", &sealed),
            Err(VaultError::WrongPasswordOrCorrupt)
        );
        // عبث الدورات داخل الحد المقبول: AAD/مفتاح يفشلان.
        let tampered_iters = sealed.replacen(" 1000 ", " 1001 ", 1);
        assert!(
            decrypt_with_password_for(PURPOSE_PASSWORD_VAULT, "master-pass", &tampered_iters)
                .is_err()
        );
        // عبث أول خانة ملح.
        let mut parts: Vec<&str> = sealed.split_whitespace().collect();
        let salt = parts[2].to_string();
        let flipped = format!(
            "{}{}",
            if salt.starts_with('0') { "1" } else { "0" },
            &salt[1..]
        );
        parts[2] = &flipped;
        let tampered_salt = parts.join(" ");
        assert!(
            decrypt_with_password_for(PURPOSE_PASSWORD_VAULT, "master-pass", &tampered_salt)
                .is_err()
        );
        // غرض غير صالح الشكل لا يُختم ولا يُفك.
        assert_eq!(
            encrypt_with_password_for("Bad Purpose!", "master-pass", b"x"),
            Err(VaultError::BadFormat)
        );
        assert!(!sealed_needs_upgrade(&sealed.replace(" 1000 ", " 310000 ")));
        assert!(sealed_needs_upgrade(&sealed)); // دورات اختبار أقل من الحالية
    }

    #[test]
    fn legacy_v1_opens_for_migration_then_v2_reseal() {
        // ترحيل: ملف V1 شرعي قديم يُفتح بغرض الخزنة،
        // يُعلَّم للترقية، وإعادة ختمه V2 تربط الغرض.
        let mut v = PasswordVault::default();
        v.save(PasswordEntry {
            origin: "https://example.com".into(),
            username: "u".into(),
            password: "legacy-pass".into(),
            created_unix: 3,
        });
        let legacy =
            encrypt_legacy_v1_for_test("master-pass", v.to_plaintext().as_bytes(), 1000).unwrap();
        assert!(legacy.starts_with("ONYX-VAULT-1 "));
        assert!(sealed_needs_upgrade(&legacy));
        let opened = PasswordVault::unseal("master-pass", &legacy).unwrap();
        assert_eq!(opened.entries, v.entries);
        let resealed = opened.seal_iters("master-pass", 1000).unwrap();
        assert!(resealed.starts_with("ONYX-VAULT-2 "));
        assert_eq!(
            PasswordVault::unseal("master-pass", &resealed)
                .unwrap()
                .entries,
            v.entries
        );
        // بعد الترقية لا تبديل غرض.
        assert!(decrypt_with_password_for(PURPOSE_EVM_WALLET, "master-pass", &resealed).is_err());
    }

    fn temp_test_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "onyx-vault-test-{tag}-{}-{}",
            std::process::id(),
            to_hex(&random_bytes(6).unwrap())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_ignores_planted_tmp_and_dest_symlinks_0600() {
        // REVSEC-03 هجوميًا كما المراجعة: رابط .tmp
        // متوقع مزروع نحو ضحية، ورابط وجهة مزروع،
        // وملف وجهة قائم بصلاحيات واسعة.
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = temp_test_dir("symlink");
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "VICTIM-ORIGINAL").unwrap();
        let dest = dir.join("passwords.vault");
        symlink(&victim, dir.join("passwords.vault.tmp")).unwrap();
        symlink(&victim, &dest).unwrap();

        write_sealed_atomic(&dest, b"ONYX-VAULT-2 sealed").unwrap();

        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");
        let meta = std::fs::symlink_metadata(&dest).unwrap();
        assert!(meta.is_file() && !meta.file_type().is_symlink());
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        assert_eq!(
            std::fs::read_to_string(&dest).unwrap(),
            "ONYX-VAULT-2 sealed"
        );
        assert_eq!(read_sealed_file(&dest).unwrap(), "ONYX-VAULT-2 sealed");
        // لا بقايا مؤقتة من كتابتنا (المزروع وحده باقٍ).
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");

        // وجهة قائمة 0644 تُستبدل بملف 0600 لا تُضيَّق فقط.
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_sealed_atomic(&dest, b"second").unwrap();
        let meta = std::fs::symlink_metadata(&dest).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "second");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");

        // قراءة وجهة رابط مرفوضة لا تتبع الهدف.
        let link = dir.join("wallet.vault");
        symlink(&victim, &link).unwrap();
        assert!(read_sealed_file(&link).is_err());
        // وكتابة فوقها تستبدل الرابط نفسه بملف حقيقي 0600.
        write_sealed_atomic(&link, b"wallet-sealed").unwrap();
        assert!(!std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_hardlinked_dest_and_created_parent_0700() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_test_dir("hardlink");
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "VICTIM-ORIGINAL").unwrap();
        let dest = dir.join("passwords.vault");
        std::fs::hard_link(&victim, &dest).unwrap();
        write_sealed_atomic(&dest, b"sealed").unwrap();
        // rename فك الارتباط: الضحية (inode القديم) سليمة.
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "sealed");

        // مجلد وجهة جديد يُنشأ 0700 وملفه 0600.
        let nested = dir.join("new-profile");
        let nested_dest = nested.join("wallet.vault");
        write_sealed_atomic(&nested_dest, b"sealed").unwrap();
        assert_eq!(
            std::fs::metadata(&nested).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(&nested_dest)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );

        // فشل (أبٌ ملف لا مجلد) لا يمس الوجهة/الضحية.
        assert!(write_sealed_atomic(&victim.join("x.vault"), b"no").is_err());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // بلا cfg(unix): التزامن لا يعتمد على صلاحيات Unix،
    // فيعمل على Windows بنفس التغطية.
    #[test]
    fn atomic_write_concurrent_writers_never_tear() {
        let dir = temp_test_dir("concurrent");
        let dest = dir.join("passwords.vault");
        let payloads: Vec<Vec<u8>> = (0..8).map(|i| vec![b'a' + i; 4096]).collect();
        let handles: Vec<_> = payloads
            .iter()
            .map(|payload| {
                let dest = dest.clone();
                let payload = payload.clone();
                std::thread::spawn(move || write_sealed_atomic(&dest, &payload))
            })
            .collect();
        for h in handles {
            h.join().unwrap().unwrap();
        }
        let final_content = std::fs::read(&dest).unwrap();
        assert!(
            payloads.contains(&final_content),
            "final file is a torn mix"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
