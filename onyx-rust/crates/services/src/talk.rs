//! Talk — مقابلنا الخاص: غرف بروابط على وجهتنا، إشارات
//! WebRTC مرحّلة، وحدود مجاني/مدفوع بتوكن حسابنا. هنا
//! خدمة غرف/إشارات محلية مختبرة؛ SFU/TURN وعرض النطاق
//! بنية تشغيل عند قيام الخدمة لا ادعاء هنا. قرارات
//! الإظهار/السياسة من كريت talk الحالي.

use crate::crypto::{ct_eq, derive_key, hex, hmac_sha256};
use std::collections::BTreeMap;

pub const FREE_MAX_PARTICIPANTS: usize = 4;
pub const PAID_MAX_PARTICIPANTS: usize = 12;
pub const ROOM_TTL_SECS: i64 = 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkError {
    UnknownRoom,
    RoomExpired,
    RoomFull,
    BadGuestToken,
    DisabledByPolicy,
    TorUnsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signal {
    pub from: String,
    pub to: String,
    pub kind: &'static str, // offer/answer/ice
    pub payload: String,
}

struct Room {
    host: String,
    participants: Vec<String>,
    paid: bool,
    expiry: i64,
    signals: Vec<Signal>,
}

/// خدمة غرف مقابلنا (محلية). لا تسجيل مكالمات افتراضيًا.
pub struct TalkService {
    /// `brave.new_tab_page.show_together` مسجل true
    /// (`brave_profile_prefs.cc:513-514`).
    pub show_on_new_tab_page: bool,
    /// `brave.talk.disabled_by_policy` مسجل false
    /// (`brave_profile_prefs.cc:515`)؛ قيمته المدارة
    /// تعطّل المداخل وإنشاء الغرف.
    pub disabled_by_policy: bool,
    rooms: BTreeMap<String, Room>,
    server_key: [u8; 32],
    seq: u64,
}

impl TalkService {
    pub fn new(server_entropy: &[u8]) -> Self {
        Self {
            show_on_new_tab_page: true,
            disabled_by_policy: false,
            rooms: BTreeMap::new(),
            server_key: derive_key(server_entropy, "onyx-talk/server"),
            seq: 0,
        }
    }

    /// إظهار المداخل بقرارات كريت talk المترجمة.
    pub fn surface_visible(build_enabled: bool, policy_disabled: bool, widget_pref: bool) -> bool {
        let feature =
            onyx_rust_talk::talk_decisions::talk_feature_enabled(build_enabled, policy_disabled);
        onyx_rust_talk::talk_decisions::should_display_talk_widget(
            feature,
            widget_pref,
            policy_disabled,
        )
    }

    /// إظهار المدخل بإعدادات هذا البروفايل المحفوظة،
    /// لا بمعاملات يخترعها المنادي كل مرة.
    pub fn surface_visible_for_profile(&self, build_enabled: bool) -> bool {
        Self::surface_visible(
            build_enabled,
            self.disabled_by_policy,
            self.show_on_new_tab_page,
        )
    }

    /// دعم API الإضافات كما الأصل: Tor غير مدعوم.
    pub fn supported(in_tor_window: bool) -> bool {
        !in_tor_window
    }

    pub fn create_room(
        &mut self,
        host: &str,
        paid: bool,
        entropy: &[u8],
        now: i64,
        policy_disabled: bool,
        in_tor_window: bool,
    ) -> Result<String, TalkError> {
        if policy_disabled || self.disabled_by_policy {
            return Err(TalkError::DisabledByPolicy);
        }
        if in_tor_window {
            return Err(TalkError::TorUnsupported);
        }
        self.seq += 1;
        let id = hex(&hmac_sha256(
            &self.server_key,
            &crate::crypto::framed_material(
                "onyx-talk/room/v1",
                &[entropy, host.as_bytes(), &self.seq.to_be_bytes()],
            ),
        )[..12]);
        self.rooms.insert(
            id.clone(),
            Room {
                host: host.into(),
                participants: vec![host.into()],
                paid,
                expiry: now + ROOM_TTL_SECS,
                signals: Vec::new(),
            },
        );
        Ok(id)
    }

    /// رابط ضيف غير قابل للتخمين وينتهي مع الغرفة.
    /// الوجهة تمرّ ببوابة الوجهات (لا Brave ولا نص صريح).
    pub fn guest_link(&self, room_id: &str, endpoint_origin: &str) -> Option<String> {
        let endpoint = crate::Endpoint::parse(endpoint_origin).ok()?;
        let room = self.rooms.get(room_id)?;
        let mac = hex(&hmac_sha256(
            &self.server_key,
            format!("guest:{room_id}:{}", room.expiry).as_bytes(),
        )[..16]);
        Some(format!("{}/talk/{room_id}?g={mac}", endpoint.origin()))
    }

    pub fn join(
        &mut self,
        room_id: &str,
        participant: &str,
        guest_mac: Option<&str>,
        now: i64,
    ) -> Result<(), TalkError> {
        let room = self.rooms.get_mut(room_id).ok_or(TalkError::UnknownRoom)?;
        if now > room.expiry {
            return Err(TalkError::RoomExpired);
        }
        if participant != room.host {
            let expected = hex(&hmac_sha256(
                &self.server_key,
                format!("guest:{room_id}:{}", room.expiry).as_bytes(),
            )[..16]);
            match guest_mac {
                Some(mac) if ct_eq(mac.as_bytes(), expected.as_bytes()) => {}
                _ => return Err(TalkError::BadGuestToken),
            }
        }
        let cap = if room.paid {
            PAID_MAX_PARTICIPANTS
        } else {
            FREE_MAX_PARTICIPANTS
        };
        if !room.participants.iter().any(|p| p == participant) {
            if room.participants.len() >= cap {
                return Err(TalkError::RoomFull);
            }
            room.participants.push(participant.into());
        }
        Ok(())
    }

    pub fn leave(&mut self, room_id: &str, participant: &str) {
        if let Some(room) = self.rooms.get_mut(room_id) {
            room.participants.retain(|p| p != participant);
        }
    }

    pub fn participants(&self, room_id: &str) -> Vec<String> {
        self.rooms
            .get(room_id)
            .map(|r| r.participants.clone())
            .unwrap_or_default()
    }

    /// ترحيل إشارة WebRTC معتمة بين مشاركين في الغرفة.
    pub fn relay_signal(&mut self, room_id: &str, signal: Signal) -> Result<(), TalkError> {
        if !matches!(signal.kind, "offer" | "answer" | "ice") || signal.payload.len() > 64 * 1024 {
            return Err(TalkError::BadGuestToken);
        }
        let room = self.rooms.get_mut(room_id).ok_or(TalkError::UnknownRoom)?;
        if room.signals.len() >= 256 {
            return Err(TalkError::RoomFull);
        }
        if !room.participants.contains(&signal.from) || !room.participants.contains(&signal.to) {
            return Err(TalkError::BadGuestToken);
        }
        room.signals.push(signal);
        Ok(())
    }

    pub fn drain_signals(&mut self, room_id: &str, to: &str) -> Vec<Signal> {
        match self.rooms.get_mut(room_id) {
            Some(room) => {
                let (mine, rest): (Vec<_>, Vec<_>) =
                    room.signals.drain(..).partition(|s| s.to == to);
                room.signals = rest;
                mine
            }
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_guest_signaling_and_caps() {
        let mut talk = TalkService::new(b"entropy");
        assert_eq!(
            talk.create_room("host", false, b"e", 1000, true, false),
            Err(TalkError::DisabledByPolicy)
        );
        assert_eq!(
            talk.create_room("host", false, b"e", 1000, false, true),
            Err(TalkError::TorUnsupported)
        );
        let room = talk
            .create_room("host", false, b"e", 1000, false, false)
            .unwrap();
        let link = talk.guest_link(&room, "https://talk.example.com").unwrap();
        let mac = link.rsplit("g=").next().unwrap().to_string();
        assert_eq!(
            talk.join(&room, "guest", Some("wrong"), 1000),
            Err(TalkError::BadGuestToken)
        );
        talk.join(&room, "guest", Some(&mac), 1000).unwrap();
        talk.relay_signal(
            &room,
            Signal {
                from: "host".into(),
                to: "guest".into(),
                kind: "offer",
                payload: "sdp".into(),
            },
        )
        .unwrap();
        assert_eq!(talk.drain_signals(&room, "guest").len(), 1);
        // وجهة Brave لا تُبنى عليها روابط ضيف.
        assert!(talk.guest_link(&room, "https://talk.brave.com").is_none());
        talk.leave(&room, "guest");
        assert_eq!(talk.participants(&room), vec!["host".to_string()]);
    }

    #[test]
    fn team14_talk_settings_defaults_and_policy_gate() {
        let mut talk = TalkService::new(b"entropy");
        assert!(talk.show_on_new_tab_page && !talk.disabled_by_policy);
        assert!(talk.surface_visible_for_profile(true));
        assert!(!talk.surface_visible_for_profile(false));
        talk.show_on_new_tab_page = false;
        assert!(!talk.surface_visible_for_profile(true));
        talk.show_on_new_tab_page = true;
        talk.disabled_by_policy = true;
        assert!(!talk.surface_visible_for_profile(true));
        // السياسة المحفوظة تعطّل الإنشاء ولو لم يمررها المنادي.
        assert_eq!(
            talk.create_room("host", false, b"e", 1000, false, false),
            Err(TalkError::DisabledByPolicy)
        );
    }
}
