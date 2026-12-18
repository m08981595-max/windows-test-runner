//! حالة المتصفح النقية: تبويبات، تنقّل لكل تبويب، إغلاق وإعادة فتح.
//!
//! بلا أي اعتماد على مكتبة رسم أو محرك: النافذة تعرض هذه الحالة
//! وترسل لها أفعال المستخدم، وربط Chromium لاحقًا يستهلك نفس
//! الأفعال (تنقّل/رجوع/تقدم/إعادة تحميل) دون تغيير المنطق.
//!
//! ثوابت الحالة (تختبرها الوحدات):
//! - تبويب واحد على الأقل دائمًا؛ إغلاق الأخير يفتح تبويبًا جديدًا
//!   مكانه (سلوك هيكل الشريحة الأولى، لا إغلاق نافذة بعد).
//! - المؤشر النشط داخل الحدود دائمًا.
//! - تاريخ كل تبويب غير فارغ ومؤشره داخل حدوده؛ التنقّل الجديد
//!   يقطع أي «تقدم» متبقٍّ كما في المتصفحات.

use onyx_rust_settings::{bookmark_bar_state, BookmarkBarState};
use onyx_rust_shields::ControlType;

use crate::omnibox::{resolve_input, InternalPage, NavigationTarget};

/// معرّف تبويب ثابت طوال عمره، لا يُعاد استعماله.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub u64);

/// مدخل واحد في تاريخ تنقّل تبويب.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
}

/// تبويب واحد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub pinned: bool,
    history: Vec<HistoryEntry>,
    history_index: usize,
    /// حالة Shields الافتراضية من مكوّن النواة المنسوخ؛
    /// التخصيص لكل موقع عمل شريحة الحماية.
    pub shields: ControlType,
}

impl Tab {
    fn new(id: TabId, target: &NavigationTarget) -> Self {
        Self {
            id,
            pinned: false,
            history: vec![HistoryEntry {
                url: target.display_url().to_owned(),
                title: target.provisional_title(),
            }],
            history_index: 0,
            shields: ControlType::Default,
        }
    }

    #[must_use]
    pub fn url(&self) -> &str {
        &self.history[self.history_index].url
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.history[self.history_index].title
    }

    #[must_use]
    pub fn is_new_tab_page(&self) -> bool {
        self.url() == InternalPage::NewTab.url()
    }

    #[must_use]
    pub fn can_go_back(&self) -> bool {
        self.history_index > 0
    }

    #[must_use]
    pub fn can_go_forward(&self) -> bool {
        self.history_index + 1 < self.history.len()
    }

    #[must_use]
    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    fn navigate(&mut self, target: &NavigationTarget) {
        // تنقّل لنفس العنوان الحالي = إعادة تحميل، لا مدخل مكرر.
        if target.display_url() == self.url() {
            return;
        }
        self.history.truncate(self.history_index + 1);
        self.history.push(HistoryEntry {
            url: target.display_url().to_owned(),
            title: target.provisional_title(),
        });
        self.history_index += 1;
    }
}

/// حالة نافذة متصفح واحدة.
#[derive(Debug, Clone)]
pub struct BrowserState {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    closed: Vec<Tab>,
    /// تفضيلا شريط الإشارات كما يقرأهما مكوّن الإعدادات المنسوخ:
    /// (إظهار دائم، إظهار على صفحة التبويب الجديد).
    /// الافتراضي من الأصل: الثاني `true` والأول `false`.
    bookmark_bar_prefs: (bool, bool),
}

impl Default for BrowserState {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserState {
    /// نافذة جديدة بتبويب واحد على صفحة البداية.
    #[must_use]
    pub fn new() -> Self {
        let mut state = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            closed: Vec::new(),
            bookmark_bar_prefs: (false, true),
        };
        state.open_tab(&NavigationTarget::Internal(InternalPage::NewTab));
        state
    }

    #[must_use]
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    #[must_use]
    pub fn active_index(&self) -> usize {
        self.active
    }

    #[must_use]
    pub fn active_tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn fresh_id(&mut self) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        id
    }

    /// فتح تبويب جديد بعد النشط وتفعيله، وإرجاع معرّفه.
    pub fn open_tab(&mut self, target: &NavigationTarget) -> TabId {
        let id = self.fresh_id();
        let at = if self.tabs.is_empty() {
            0
        } else {
            self.active + 1
        };
        self.tabs.insert(at, Tab::new(id, target));
        self.active = at;
        id
    }

    /// فتح تبويب جديد على صفحة البداية.
    pub fn open_new_tab_page(&mut self) -> TabId {
        self.open_tab(&NavigationTarget::Internal(InternalPage::NewTab))
    }

    /// تفعيل تبويب بموضعه؛ خارج الحدود لا يفعل شيئًا ويرجع `false`.
    pub fn activate(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        self.active = index;
        true
    }

    /// التبويب التالي دوريًا (Ctrl+Tab).
    pub fn cycle_next(&mut self) {
        self.active = (self.active + 1) % self.tabs.len();
    }

    /// التبويب السابق دوريًا (Ctrl+Shift+Tab).
    pub fn cycle_prev(&mut self) {
        self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
    }

    /// إغلاق تبويب بموضعه وحفظه لإعادة الفتح.
    /// إغلاق الأخير يترك تبويب بداية جديدًا (ثابت الشريحة الأولى).
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        let tab = self.tabs.remove(index);
        self.closed.push(tab);
        if self.tabs.is_empty() {
            self.open_new_tab_page();
            return true;
        }
        if index < self.active {
            self.active -= 1;
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        true
    }

    /// إغلاق التبويب النشط (Ctrl+W).
    pub fn close_active(&mut self) {
        self.close_tab(self.active);
    }

    /// إعادة فتح آخر تبويب مغلق بتاريخه كاملًا (Ctrl+Shift+T).
    pub fn reopen_closed(&mut self) -> Option<TabId> {
        let tab = self.closed.pop()?;
        let id = tab.id;
        let at = self.active + 1;
        self.tabs.insert(at, tab);
        self.active = at;
        Some(id)
    }

    /// نقل تبويب لموضع آخر مع بقاء النشط هو نفسه.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tabs.len() || to >= self.tabs.len() {
            return false;
        }
        let active_id = self.active_tab().id;
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = self
            .tabs
            .iter()
            .position(|t| t.id == active_id)
            .expect("التبويب النشط لا يختفي بالنقل");
        true
    }

    /// تنقّل التبويب النشط من نص شريط العنوان.
    pub fn navigate_active_input(&mut self, input: &str) -> NavigationTarget {
        let target = resolve_input(input);
        self.tabs[self.active].navigate(&target);
        target
    }

    /// تنقّل التبويب النشط لوجهة محسومة (اختصار/زر داخلي).
    pub fn navigate_active(&mut self, target: &NavigationTarget) {
        self.tabs[self.active].navigate(target);
    }

    /// رجوع خطوة؛ يرجع العنوان الجديد إن تحرك.
    pub fn go_back(&mut self) -> Option<&str> {
        let tab = &mut self.tabs[self.active];
        if !tab.can_go_back() {
            return None;
        }
        tab.history_index -= 1;
        Some(tab.url())
    }

    /// تقدم خطوة؛ يرجع العنوان الجديد إن تحرك.
    pub fn go_forward(&mut self) -> Option<&str> {
        let tab = &mut self.tabs[self.active];
        if !tab.can_go_forward() {
            return None;
        }
        tab.history_index += 1;
        Some(tab.url())
    }

    /// إعادة تحميل: العنوان الحالي كما هو (المحرك يعيد جلبه لاحقًا).
    #[must_use]
    pub fn reload(&self) -> &str {
        self.active_tab().url()
    }

    /// تحديث عنوان الصفحة الحالية (يأتي من المحرك عند الربط).
    pub fn set_active_title(&mut self, title: &str) {
        let tab = &mut self.tabs[self.active];
        let index = tab.history_index;
        tab.history[index].title = title.to_owned();
    }

    /// حالة شريط الإشارات من مكوّن الإعدادات المنسوخ نفسه.
    #[must_use]
    pub fn bookmark_bar_state(&self) -> BookmarkBarState {
        bookmark_bar_state(self.bookmark_bar_prefs.0, self.bookmark_bar_prefs.1)
    }

    /// هل يظهر شريط الإشارات الآن؟ (دائمًا / على البداية فقط / أبدًا)
    #[must_use]
    pub fn bookmark_bar_visible(&self) -> bool {
        match self.bookmark_bar_state() {
            BookmarkBarState::Always => true,
            BookmarkBarState::Ntp => self.active_tab().is_new_tab_page(),
            BookmarkBarState::Never => false,
        }
    }

    /// كل عناوين تاريخ كل التبويبات (لصفحة السجل في الهيكل).
    #[must_use]
    pub fn all_history(&self) -> Vec<&HistoryEntry> {
        self.tabs.iter().flat_map(|t| t.history()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_one_new_tab_page() {
        let state = BrowserState::new();
        assert_eq!(state.tabs().len(), 1);
        assert!(state.active_tab().is_new_tab_page());
        assert_eq!(state.active_tab().title(), "New Tab");
        assert_eq!(state.active_tab().shields, ControlType::Default);
    }

    #[test]
    fn open_close_and_active_tracking() {
        let mut state = BrowserState::new();
        let second = state.open_new_tab_page();
        assert_eq!(state.tabs().len(), 2);
        assert_eq!(state.active_tab().id, second);
        assert!(state.activate(0));
        assert!(!state.activate(9));
        // إغلاق تبويب قبل النشط يزيح المؤشر مع بقاء النشط نفسه.
        assert!(state.activate(1));
        assert!(state.close_tab(0));
        assert_eq!(state.active_tab().id, second);
        assert_eq!(state.active_index(), 0);
    }

    #[test]
    fn closing_last_tab_leaves_a_fresh_start_page() {
        let mut state = BrowserState::new();
        state.navigate_active_input("example.com");
        state.close_active();
        assert_eq!(state.tabs().len(), 1);
        assert!(state.active_tab().is_new_tab_page());
        // والمغلق قابل لإعادة الفتح بتاريخه.
        assert!(state.reopen_closed().is_some());
        assert_eq!(state.active_tab().url(), "https://example.com");
        assert!(state.active_tab().can_go_back());
    }

    #[test]
    fn navigation_history_back_forward_and_truncation() {
        let mut state = BrowserState::new();
        state.navigate_active_input("example.com");
        state.navigate_active_input("rust lang");
        assert!(state.active_tab().url().contains("onyx://search?q="));
        assert_eq!(state.go_back(), Some("https://example.com"));
        assert_eq!(state.go_back(), Some("onyx://newtab"));
        assert_eq!(state.go_back(), None);
        assert_eq!(state.go_forward(), Some("https://example.com"));
        // تنقّل جديد بعد الرجوع يقطع التقدم.
        state.navigate_active_input("onyx://settings");
        assert!(!state.active_tab().can_go_forward());
        assert_eq!(state.active_tab().title(), "Settings");
        assert_eq!(state.reload(), "onyx://settings");
    }

    #[test]
    fn same_url_navigation_is_reload_not_duplicate() {
        let mut state = BrowserState::new();
        state.navigate_active_input("example.com");
        state.navigate_active_input("https://example.com");
        assert_eq!(state.active_tab().history().len(), 2);
    }

    #[test]
    fn cycling_and_moving_keep_active_identity() {
        let mut state = BrowserState::new();
        state.open_new_tab_page();
        state.open_new_tab_page();
        assert_eq!(state.active_index(), 2);
        state.cycle_next();
        assert_eq!(state.active_index(), 0);
        state.cycle_prev();
        assert_eq!(state.active_index(), 2);
        let active_id = state.active_tab().id;
        assert!(state.move_tab(2, 0));
        assert_eq!(state.active_tab().id, active_id);
        assert_eq!(state.active_index(), 0);
        assert!(!state.move_tab(0, 9));
    }

    #[test]
    fn bookmark_bar_follows_copied_settings_logic() {
        // الافتراضي من الأصل: يظهر على صفحة البداية فقط.
        let mut state = BrowserState::new();
        assert_eq!(state.bookmark_bar_state(), BookmarkBarState::Ntp);
        assert!(state.bookmark_bar_visible());
        state.navigate_active_input("example.com");
        assert!(!state.bookmark_bar_visible());
    }
}
