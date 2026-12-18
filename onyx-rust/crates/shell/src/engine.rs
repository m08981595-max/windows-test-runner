//! حدود محرك Chromium — مرحلة 0 (قرارا عبد الله 22:25 و23:32
//! Cairo، SPEC-AR.md بندا 22 و23).
//!
//! الـshell والبيانات وShields والإعدادات لا تعرف محركًا بعينه؛
//! بينها وبين المحرك هذه الواجهة الضيقة فقط، حتى يبقى اختيار
//! المحرك (WebView2 أولًا على ويندوز، CEF بديلًا خلف نفس الحدود)
//! قابلًا للقلب بدليل قياس دون هدم النواة. التفاصيل والأرقام في
//! `docs/ENGINE-SPIKE-AR.md`.
//!
//! معيار قبول الشكل (تنبيه عبد الله 23:32): شكل الشريحة الأولى
//! المؤقت ليس النهائي ولا يُعرض كأنه كذلك؛ النهائي زي Brave في
//! الشكل والاستعمال ويُثبت بلقطات جنب-بجنب نفس الحالة والحجم.
//! هذه الوحدة منطق حدود فقط، لا واجهة ولا محرك فعلي بعد.

/// معرّف تبويب عند المحرك.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EngineTabId(pub u64);

/// قرار اعتراض طلب واحد (مسار Shields الشبكي).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestDecision {
    /// يمضي الطلب طبيعيًا.
    Continue,
    /// يُحجب الطلب بردّ فارغ/محظور كما يفعل الحجب الشبكي.
    Block,
    /// يُعدَّل عنوان الطلب ثم يمضي.
    Redirect(String),
}

/// طلب شبكي كما يراه معالج الاعتراض.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineRequest {
    pub tab: EngineTabId,
    pub url: String,
    pub resource_type: String,
    pub is_navigation: bool,
    /// رابط الطرف الأول (إصلاح R-01: قرار بلا مصدر ناقص).
    pub first_party_url: String,
    /// وضع الإعلانات: 0 عدواني، 1 قياسي، 2 سماح (AdBlockMode).
    pub ads_mode: i32,
}

/// أحداث المحرك التي يحتاجها الـshell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    LoadStarted {
        tab: EngineTabId,
        url: String,
    },
    LoadFinished {
        tab: EngineTabId,
        url: String,
        status: i32,
    },
    TitleChanged {
        tab: EngineTabId,
        title: String,
    },
    FaviconChanged {
        tab: EngineTabId,
        url: String,
    },
    NewWindowRequested {
        url: String,
    },
    DownloadStarting {
        url: String,
        suggested_name: String,
    },
}

/// حدود المحرك: العمليات التي تحتاجها النواة اليومية فقط.
/// التنفيذ الأول WebView2 على ويندوز؛ CEF خلف نفس الحدود إن
/// قلبت بوابات القياس القرار. لا عملية هنا بلا حاجة يومية.
pub trait EngineBoundary {
    type Error;

    fn create_tab(&mut self, url: &str) -> Result<EngineTabId, Self::Error>;
    fn close_tab(&mut self, tab: EngineTabId) -> Result<(), Self::Error>;
    fn navigate(&mut self, tab: EngineTabId, url: &str) -> Result<(), Self::Error>;
    fn go_back(&mut self, tab: EngineTabId) -> Result<(), Self::Error>;
    fn go_forward(&mut self, tab: EngineTabId) -> Result<(), Self::Error>;
    fn reload(&mut self, tab: EngineTabId) -> Result<(), Self::Error>;
    /// حقن سكربت قبل سكربتات الصفحة (تجميل/scriptlets/farbling).
    fn inject_early_script(&mut self, script: &str) -> Result<(), Self::Error>;
    /// قرار Shields لطلب واحد؛ يجب أن يكون سريعًا ومتزامنًا.
    fn decide_request(&mut self, request: &EngineRequest) -> RequestDecision;
    fn suspend_tab(&mut self, tab: EngineTabId) -> Result<bool, Self::Error>;
    fn resume_tab(&mut self, tab: EngineTabId) -> Result<(), Self::Error>;
}

/// محرك وهمي للاختبارات: يسجل العمليات ويحجب نمطًا واحدًا،
/// حتى تُختبر حدود العقد دون محرك فعلي.
#[derive(Debug, Default)]
pub struct MockEngine {
    next_id: u64,
    pub tabs: Vec<EngineTabId>,
    pub navigations: Vec<(EngineTabId, String)>,
    pub injected: Vec<String>,
    pub block_substring: Option<String>,
}

impl EngineBoundary for MockEngine {
    type Error = String;

    fn create_tab(&mut self, url: &str) -> Result<EngineTabId, Self::Error> {
        self.next_id += 1;
        let id = EngineTabId(self.next_id);
        self.tabs.push(id);
        self.navigations.push((id, url.to_string()));
        Ok(id)
    }
    fn close_tab(&mut self, tab: EngineTabId) -> Result<(), Self::Error> {
        self.tabs.retain(|t| *t != tab);
        Ok(())
    }
    fn navigate(&mut self, tab: EngineTabId, url: &str) -> Result<(), Self::Error> {
        self.navigations.push((tab, url.to_string()));
        Ok(())
    }
    fn go_back(&mut self, _tab: EngineTabId) -> Result<(), Self::Error> {
        Ok(())
    }
    fn go_forward(&mut self, _tab: EngineTabId) -> Result<(), Self::Error> {
        Ok(())
    }
    fn reload(&mut self, _tab: EngineTabId) -> Result<(), Self::Error> {
        Ok(())
    }
    fn inject_early_script(&mut self, script: &str) -> Result<(), Self::Error> {
        self.injected.push(script.to_string());
        Ok(())
    }
    fn decide_request(&mut self, request: &EngineRequest) -> RequestDecision {
        match &self.block_substring {
            Some(pat) if request.url.contains(pat.as_str()) => RequestDecision::Block,
            _ => RequestDecision::Continue,
        }
    }
    fn suspend_tab(&mut self, _tab: EngineTabId) -> Result<bool, Self::Error> {
        Ok(true)
    }
    fn resume_tab(&mut self, _tab: EngineTabId) -> Result<(), Self::Error> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_engine_contract_tabs_and_navigation() {
        let mut e = MockEngine::default();
        let a = e.create_tab("onyx://newtab").unwrap();
        let b = e.create_tab("https://example.com").unwrap();
        assert_ne!(a, b);
        e.navigate(a, "https://example.org").unwrap();
        assert_eq!(e.navigations.len(), 3);
        e.close_tab(b).unwrap();
        assert_eq!(e.tabs, vec![a]);
    }

    #[test]
    fn mock_engine_blocks_only_matching_pattern() {
        let mut e = MockEngine {
            block_substring: Some("blocked-tracker".into()),
            ..Default::default()
        };
        let tab = EngineTabId(1);
        let blocked = EngineRequest {
            tab,
            url: "https://ads.example/blocked-tracker.js".into(),
            resource_type: "script".into(),
            is_navigation: false,
            first_party_url: "https://example.com/".into(),
            ads_mode: 1,
        };
        let allowed = EngineRequest {
            url: "https://example.com/allowed.js".into(),
            ..blocked.clone()
        };
        assert_eq!(e.decide_request(&blocked), RequestDecision::Block);
        assert_eq!(e.decide_request(&allowed), RequestDecision::Continue);
    }
}
