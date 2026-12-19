//! Sync — مقابلنا الخاص: سلسلة بلا حساب، بذرة 32 بايت،
//! انضمام بـQR (واجهة كريت sync الحالية) أو رمز انضمام
//! محدود الوقت، وكيانات مشفرة طرف-لطرف يخزنها خادم
//! «صندوق بريد أعمى» لا يقرأ محتواها. هنا الخادم مقابل
//! محلي في الذاكرة مختبر؛ النشر على وجهتنا بوابة تهيئة
//! في [`crate::Registry`] لا ادعاء هنا.
//!
//! عيب صريح باقٍ: عبارة 24 كلمة BIP39 كما الأصل تحتاج
//! قائمة الكلمات القياسية (غائبة من اللقطة، SVC-STUDY1)؛
//! رمز الانضمام هنا hex مجمّع بنفس انتهاء الصلاحية حتى
//! تُجلب القائمة بقرار تبعية منفصل.

use crate::crypto::{
    ct_eq, derive_key, framed_material, hex, hmac_sha256, open_aad, seal_aad, unhex,
};
use std::collections::BTreeMap;

pub const SEED_LEN: usize = 32;
pub const JOIN_CODE_TTL_SECS: i64 = 30 * 60;
pub const MAX_ENTITY_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataType {
    Bookmarks,
    History,
    Passwords,
    OpenTabs,
    Settings,
    AssistantChats,
    NewsSubscriptions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub joined_at: i64,
}

/// كيان كما يراه الخادم: نص مشفر وبيانات وصفية فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredEntity {
    pub data_type: DataType,
    pub id: String,
    pub version: u64,
    pub sealed: Vec<u8>,
    pub deleted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncError {
    BadSeed,
    JoinCodeExpired,
    JoinCodeInvalid,
    UnknownChain,
    ChainExists,
    UnknownDevice,
    EntityTooLarge,
    BadSignature,
    DecryptFailed,
}

/// هوية سلسلة من بذرة المستخدم. معرّف السلسلة ومفتاح
/// التوقيع مشتقان، والبذرة نفسها لا تغادر الجهاز.
pub struct ChainIdentity {
    seed: [u8; SEED_LEN],
}

impl ChainIdentity {
    pub fn from_seed(seed: &[u8]) -> Result<Self, SyncError> {
        if seed.len() != SEED_LEN {
            return Err(SyncError::BadSeed);
        }
        let mut s = [0u8; SEED_LEN];
        s.copy_from_slice(seed);
        Ok(Self { seed: s })
    }
    pub fn chain_id(&self) -> String {
        hex(&derive_key(&self.seed, "onyx-sync/chain-id")[..16])
    }
    fn sign_key(&self) -> [u8; 32] {
        derive_key(&self.seed, "onyx-sync/auth")
    }
    fn data_key(&self) -> [u8; 32] {
        derive_key(&self.seed, "onyx-sync/data")
    }
    /// توقيع مصادقة على طابع زمني (كما شكل الأصل: لا كلمة
    /// مرور تصل الخادم).
    pub fn auth_token(&self, timestamp: i64) -> String {
        hex(&hmac_sha256(
            &self.sign_key(),
            format!("{}:{timestamp}", self.chain_id()).as_bytes(),
        ))
    }
    /// QR الانضمام بصيغة كريت sync المترجمة الحالية
    /// (إصدار + بذرة hex + انتهاء 30 دقيقة).
    pub fn qr_json(&self) -> String {
        onyx_rust_sync::QrCodeData::create_with_actual_date(&hex(&self.seed)).to_json()
    }
    pub fn from_qr_json(json: &str) -> Result<Self, SyncError> {
        let data = onyx_rust_sync::QrCodeData::from_json(json).ok_or(SyncError::JoinCodeInvalid)?;
        let seed = unhex(&data.sync_code_hex).ok_or(SyncError::JoinCodeInvalid)?;
        Self::from_seed(&seed)
    }
    /// رمز انضمام محدود الوقت يُعرض للمستخدم وينتهي.
    /// لا يحمل أي بايت من البذرة (كان يسرّب أول 8 قبل
    /// TEAM8): معرّف سلسلة مختصر + انتهاء + وسم.
    pub fn join_code(&self, now: i64) -> String {
        let expiry = now + JOIN_CODE_TTL_SECS;
        let mac = hmac_sha256(
            &self.sign_key(),
            &framed_material(
                "onyx-sync/join-code/v1",
                &[self.chain_id().as_bytes(), &expiry.to_be_bytes()],
            ),
        );
        format!("{}-{expiry}-{}", &self.chain_id()[..16], hex(&mac[..16]))
    }

    /// تحقق رمز انضمام: شكل وانتهاء ووسم ثابت الزمن،
    /// قبل أي استعمال له.
    pub fn verify_join_code(&self, code: &str, now: i64) -> bool {
        let mut parts = code.split('-');
        let (Some(prefix), Some(expiry), Some(mac), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return false;
        };
        if prefix != &self.chain_id()[..16] {
            return false;
        }
        let Ok(expiry) = expiry.parse::<i64>() else {
            return false;
        };
        if now > expiry || expiry.saturating_sub(now) > JOIN_CODE_TTL_SECS {
            return false;
        }
        let expected = hmac_sha256(
            &self.sign_key(),
            &framed_material(
                "onyx-sync/join-code/v1",
                &[self.chain_id().as_bytes(), &expiry.to_be_bytes()],
            ),
        );
        ct_eq(hex(&expected[..16]).as_bytes(), mac.as_bytes())
    }
    pub fn seal_entity(
        &self,
        data_type: DataType,
        id: &str,
        version: u64,
        plaintext: &[u8],
        nonce: &[u8; 16],
    ) -> Result<StoredEntity, SyncError> {
        if plaintext.len() > MAX_ENTITY_BYTES {
            return Err(SyncError::EntityTooLarge);
        }
        Ok(StoredEntity {
            data_type,
            id: id.to_string(),
            version,
            sealed: seal_aad(
                &self.data_key(),
                nonce,
                &entity_aad(data_type, id, version),
                plaintext,
            ),
            deleted: false,
        })
    }
    pub fn open_entity(&self, entity: &StoredEntity) -> Result<Vec<u8>, SyncError> {
        open_aad(
            &self.data_key(),
            &entity_aad(entity.data_type, &entity.id, entity.version),
            &entity.sealed,
        )
        .ok_or(SyncError::DecryptFailed)
    }
}

fn entity_aad(data_type: DataType, id: &str, version: u64) -> Vec<u8> {
    framed_material(
        "onyx-sync/entity/v1",
        &[
            format!("{data_type:?}").as_bytes(),
            id.as_bytes(),
            &version.to_be_bytes(),
        ],
    )
}

/// خادم المزامنة المقابل (محلي): يخزن مشفرًا فقط، يتحقق
/// من توقيع السلسلة ونافذة الوقت، ويدير الأجهزة والحذف.
#[derive(Default)]
pub struct SyncServer {
    chains: BTreeMap<String, ChainState>,
}

struct ChainState {
    sign_key: [u8; 32],
    devices: Vec<Device>,
    entities: BTreeMap<(DataType, String), StoredEntity>,
}

impl SyncServer {
    pub fn new() -> Self {
        Self::default()
    }

    fn verify(
        &self,
        chain_id: &str,
        timestamp: i64,
        token: &str,
        now: i64,
    ) -> Result<(), SyncError> {
        let state = self.chains.get(chain_id).ok_or(SyncError::UnknownChain)?;
        if (now as i128 - timestamp as i128).abs() > 300 {
            return Err(SyncError::BadSignature);
        }
        let expected = hex(&hmac_sha256(
            &state.sign_key,
            format!("{chain_id}:{timestamp}").as_bytes(),
        ));
        if !ct_eq(expected.as_bytes(), token.as_bytes()) {
            return Err(SyncError::BadSignature);
        }
        Ok(())
    }

    /// إنشاء سلسلة: العميل يسجل مفتاح توقيعه المشتق فقط
    /// (في النشر الحقيقي زوج Ed25519؛ هنا مفتاح HMAC
    /// المشتق للمقابل المحلي، والبذرة لا تصل أبدًا).
    /// إنشاء غير مدمّر: سلسلة موجودة لا تُمسح أجهزتها
    /// وكياناتها بإعادة إنشاء (عيب TEAM8). الصارم
    /// [`SyncServer::try_create_chain`].
    pub fn create_chain(&mut self, identity: &ChainIdentity, device: Device) -> String {
        let id = identity.chain_id();
        self.chains.entry(id.clone()).or_insert_with(|| ChainState {
            sign_key: identity.sign_key(),
            devices: vec![device],
            entities: BTreeMap::new(),
        });
        id
    }

    pub fn try_create_chain(
        &mut self,
        identity: &ChainIdentity,
        device: Device,
    ) -> Result<String, SyncError> {
        if self.chains.contains_key(&identity.chain_id()) {
            return Err(SyncError::ChainExists);
        }
        Ok(self.create_chain(identity, device))
    }

    pub fn join_chain(
        &mut self,
        identity: &ChainIdentity,
        device: Device,
    ) -> Result<(), SyncError> {
        let state = self
            .chains
            .get_mut(&identity.chain_id())
            .ok_or(SyncError::UnknownChain)?;
        if !state.devices.iter().any(|d| d.id == device.id) {
            state.devices.push(device);
        }
        Ok(())
    }

    pub fn devices(&self, chain_id: &str) -> Vec<Device> {
        self.chains
            .get(chain_id)
            .map(|s| s.devices.clone())
            .unwrap_or_default()
    }

    pub fn remove_device(
        &mut self,
        identity: &ChainIdentity,
        device_id: &str,
        now: i64,
    ) -> Result<(), SyncError> {
        self.verify(&identity.chain_id(), now, &identity.auth_token(now), now)?;
        let state = self.chains.get_mut(&identity.chain_id()).unwrap();
        let before = state.devices.len();
        state.devices.retain(|d| d.id != device_id);
        if state.devices.len() == before {
            return Err(SyncError::UnknownDevice);
        }
        Ok(())
    }

    /// Commit: يرفض أي كيان غير مشفر الشكل (قصير عن حد
    /// الختم) كما حارس «لا commit غير مشفر» في الأصل.
    pub fn commit(
        &mut self,
        identity: &ChainIdentity,
        entity: StoredEntity,
        now: i64,
    ) -> Result<(), SyncError> {
        self.verify(&identity.chain_id(), now, &identity.auth_token(now), now)?;
        if entity.id.is_empty() || entity.id.len() > 256 {
            return Err(SyncError::DecryptFailed);
        }
        if !entity.deleted
            && (entity.sealed.len() < 48 || entity.sealed.len() > MAX_ENTITY_BYTES + 48)
        {
            return Err(SyncError::EntityTooLarge);
        }
        let state = self.chains.get_mut(&identity.chain_id()).unwrap();
        let key = (entity.data_type, entity.id.clone());
        if let Some(existing) = state.entities.get(&key) {
            if existing.version >= entity.version {
                return Ok(()); // أقدم/مكرر: لا تراجع.
            }
        }
        state.entities.insert(key, entity);
        Ok(())
    }

    pub fn get_updates(
        &self,
        identity: &ChainIdentity,
        types: &[DataType],
        now: i64,
    ) -> Result<Vec<StoredEntity>, SyncError> {
        self.verify(&identity.chain_id(), now, &identity.auth_token(now), now)?;
        let state = self.chains.get(&identity.chain_id()).unwrap();
        Ok(state
            .entities
            .values()
            .filter(|e| types.contains(&e.data_type))
            .cloned()
            .collect())
    }

    /// حذف نهائي يمحو السلسلة من الخادم.
    pub fn delete_chain(&mut self, identity: &ChainIdentity, now: i64) -> Result<(), SyncError> {
        self.verify(&identity.chain_id(), now, &identity.auth_token(now), now)?;
        self.chains.remove(&identity.chain_id());
        Ok(())
    }

    /// فحص خصوصية: هل يظهر نص صريح في تخزين الخادم؟
    pub fn server_sees_plaintext(&self, needle: &[u8]) -> bool {
        self.chains.values().any(|s| {
            s.entities
                .values()
                .any(|e| e.sealed.windows(needle.len()).any(|w| w == needle))
        })
    }
}

/// تحقق رمز انضمام منتهٍ قبل أي استعمال.
pub fn join_code_expired(code: &str, now: i64) -> bool {
    code.split('-')
        .nth(1)
        .and_then(|e| e.parse::<i64>().ok())
        .map(|expiry| now > expiry)
        .unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str) -> Device {
        Device {
            id: id.into(),
            name: id.into(),
            joined_at: 1000,
        }
    }

    #[test]
    fn two_devices_sync_encrypted_and_delete() {
        let identity = ChainIdentity::from_seed(&[9u8; 32]).unwrap();
        let mut server = SyncServer::new();
        server.create_chain(&identity, device("phone"));
        // جهاز ثانٍ ينضم من QR الكريت الحالي.
        let joined = ChainIdentity::from_qr_json(&identity.qr_json()).unwrap();
        assert_eq!(joined.chain_id(), identity.chain_id());
        server.join_chain(&joined, device("pc")).unwrap();
        assert_eq!(server.devices(&identity.chain_id()).len(), 2);

        let entity = identity
            .seal_entity(
                DataType::Bookmarks,
                "b1",
                1,
                b"https://example.com/secret-title",
                &[3u8; 16],
            )
            .unwrap();
        server.commit(&identity, entity, 1000).unwrap();
        assert!(!server.server_sees_plaintext(b"secret-title"));
        let updates = server
            .get_updates(&joined, &[DataType::Bookmarks], 1000)
            .unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(
            joined.open_entity(&updates[0]).unwrap(),
            b"https://example.com/secret-title".to_vec()
        );
        // نوع غير مختار لا يصل.
        assert!(server
            .get_updates(&joined, &[DataType::History], 1000)
            .unwrap()
            .is_empty());

        server.remove_device(&identity, "pc", 1000).unwrap();
        assert_eq!(server.devices(&identity.chain_id()).len(), 1);
        server.delete_chain(&identity, 1000).unwrap();
        assert!(server.devices(&identity.chain_id()).is_empty());
    }

    #[test]
    fn recreate_preserves_and_ciphertext_transplant_rejected() {
        let identity = ChainIdentity::from_seed(&[9u8; 32]).unwrap();
        let mut server = SyncServer::new();
        server.create_chain(&identity, device("phone"));
        let entity = identity
            .seal_entity(DataType::Bookmarks, "b1", 1, b"secret", &[3u8; 16])
            .unwrap();
        server.commit(&identity, entity.clone(), 1000).unwrap();
        // إعادة الإنشاء لا تمسح، والصارم يرفض.
        server.create_chain(&identity, device("other"));
        assert_eq!(server.devices(&identity.chain_id()).len(), 1);
        assert_eq!(
            server.try_create_chain(&identity, device("x")),
            Err(SyncError::ChainExists)
        );
        assert_eq!(
            server
                .get_updates(&identity, &[DataType::Bookmarks], 1000)
                .unwrap()
                .len(),
            1
        );
        // نقل المشفر لمعرّف/نوع/إصدار آخر يفشل (AAD):
        // ثلاث نسخ مستقلة، كل واحدة بطفرة واحدة فقط.
        let mut moved_id = entity.clone();
        moved_id.id = "b2".into();
        assert_eq!(
            identity.open_entity(&moved_id),
            Err(SyncError::DecryptFailed)
        );
        let mut moved_type = entity.clone();
        moved_type.data_type = DataType::History;
        assert_eq!(
            identity.open_entity(&moved_type),
            Err(SyncError::DecryptFailed)
        );
        let mut moved_version = entity.clone();
        moved_version.version = 2;
        assert_eq!(
            identity.open_entity(&moved_version),
            Err(SyncError::DecryptFailed)
        );
        // رمز الانضمام: تحقق وسم وانتهاء، وبلا بايتات بذرة.
        let code = identity.join_code(1000);
        assert!(identity.verify_join_code(&code, 1000));
        assert!(!identity.verify_join_code(&code, 1000 + JOIN_CODE_TTL_SECS + 1));
        let mut forged = code.clone();
        forged.push('0');
        assert!(!identity.verify_join_code(&forged, 1000));
        assert!(!code.contains(&hex(&[9u8; 8])));
    }

    #[test]
    fn join_code_expires_and_bad_seed_rejected() {
        let identity = ChainIdentity::from_seed(&[1u8; 32]).unwrap();
        let code = identity.join_code(1000);
        assert!(!join_code_expired(&code, 1000));
        assert!(join_code_expired(&code, 1000 + JOIN_CODE_TTL_SECS + 1));
        assert!(ChainIdentity::from_seed(&[1u8; 16]).is_err());
    }
}
