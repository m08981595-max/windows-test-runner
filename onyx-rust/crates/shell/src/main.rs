//! نافذة هيكل ONYX RUST (شريحة النواة الأولى).
//!
//! عارض مؤقت (egui/eframe) فوق منطق المكتبة النقي: تبويبات
//! وشريط عنوان وصفحة بداية قابلة للاستعمال فعلًا (فتح/إغلاق/
//! تنقّل/رجوع/تقدم/بحث/اختصارات/اختصارات لوحة مفاتيح)، بهوية
//! سوداء وذهبية (بندا 32/33). عرض صفحات الويب نفسه عمل Chromium الذي لم
//! يُربط بعد؛ التنقّل لرابط خارجي يُحسم ويُحفظ ويُعرض مكانه
//! بصراحة بدل ادعاء عرض لم يحدث.
//!
//! ملحوظة عارض مؤقت موثقة: egui لا يشكّل النص العربي (حروف
//! منفصلة بلا اتجاه)، فواجهة النافذة بالإنجليزية نظيفة كما
//! Brave، والعربية السليمة RTL في HTML صفحة البداية الجاهز
//! لـChromium (`--dump-start-page`). يُستبدل العارض عند الربط.
//!
//! لوحة Shields هنا نموذج `shields_engine` الحقيقي
//! (`ShieldsPanelData`/`panel_data` وsetters لكل موقع،
//! C6-INT-SHIELDS) لا نص نائب، وزيارات الويب تُسجَّل في
//! `HistoryStore` بقصّ احتفاظ الجسر وتغذّي مواقع قمة
//! NTP بعدد الجسر؛ الحفظ في البروفايل والحجب الحي
//! وCNAME/adblock الكامل عند مالكي profile/المحرك
//! (`docs/TEAM6-INT-SHIELDS-AR.md`).
//!
//! أوامر بلا نافذة (فحص/قياس): `--version` و`--dump-start-page`.

#![forbid(unsafe_code)]

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, FontData, FontDefinitions, FontFamily, Id, Key,
    Layout, Panel, RichText, ScrollArea, Sense, Stroke, TextEdit, Vec2, Visuals,
};
use onyx_rust_shell::browser::BrowserState;
use onyx_rust_shell::data_stage4::{HistoryStore, HISTORY_RETENTION_DEFAULT_DAYS};
use onyx_rust_shell::omnibox::{InternalPage, NavigationTarget};
use onyx_rust_shell::shields_engine::{host_of, BlockCounters, ShieldsPanelData, SiteSettings};
use onyx_rust_shell::start_page::{
    render_start_page_html_with, NtpView, NtpWidgets, DEFAULT_SHORTCUTS,
};
use onyx_rust_shell::theme::{self, Rgb};
use onyx_rust_shell::visual_parity::{
    app_menu_items_ar, render_dark_menu_html, render_tab_strip_html, tab_pill_style,
};
use onyx_rust_shields::{
    AdBlockMode, AutoShredMode, CookieBlockMode, FarblingLevel, FingerprintMode, HttpsUpgradeMode,
};

fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

/// بيانات لوحة Shields للرابط الحالي من نموذج
/// `shields_engine` الحقيقي (`SiteSettings::panel_data`،
/// TEAM6-SHIELDS) بدل نص النائب السابق. الصفحات الداخلية
/// وبلا مضيف لا لوحة موقع لها (`None`) فتعرض الواجهة
/// الافتراضيات العامة. العدّادات صفر لأن محرك الصفحات
/// غير مربوط بعد فلا حجب يُعدّ — لا أرقام مخترعة.
fn shields_panel_for(settings: &SiteSettings, url: &str) -> Option<ShieldsPanelData> {
    if url.starts_with("onyx://") {
        return None;
    }
    let host = host_of(url);
    if host.is_empty() {
        return None;
    }
    Some(settings.panel_data(&host, BlockCounters::default()))
}

/// تسجيل زيارة ويب في مخزن تاريخ shell مع قصّ احتفاظ
/// الأصل عبر جسر browser-data (TEAM6-DATA §2.1): قيمة
/// pref ‏`brave.history.retention_days` لا سجل prefs لها
/// في هذا العارض بعد، فتُستعمل قيمة الجسر الافتراضية
/// المسجلة (90) صراحة حتى يصل سجل prefs من مالكه؛
/// الصفحات الداخلية لا تُسجَّل. يعيد عدد المقصوص.
fn record_visit(store: &mut HistoryStore, target: &NavigationTarget, now_unix: i64) -> usize {
    match target {
        NavigationTarget::Internal(_) => 0,
        NavigationTarget::Url(url) => {
            store.visit_with_retention(url, &host_of(url), now_unix, HISTORY_RETENTION_DEFAULT_DAYS)
        }
        NavigationTarget::Search { query, url } => store.visit_with_retention(
            url,
            &format!("{query} — Search"),
            now_unix,
            HISTORY_RETENTION_DEFAULT_DAYS,
        ),
    }
}

/// بطاقات مواقع قمة NTP من التاريخ بعدد الأصل عبر الجسر
/// (`HistoryStore::top_sites`، 12 لسطح المكتب) بدل عدد
/// اختصارات محلي؛ فارغة تعني عرض الاختصارات الافتراضية.
fn top_site_cards(store: &HistoryStore) -> Vec<(String, String)> {
    store
        .top_sites(false)
        .into_iter()
        .map(|r| {
            let title = if r.title.is_empty() {
                host_of(&r.url)
            } else {
                r.title.clone()
            };
            (title, r.url.clone())
        })
        .collect()
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("{} {}", theme::PRODUCT_NAME, env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // أسطح VIS بلا نافذة للفحص/اللقطات (TEAM12):
    // --dump-start-page [--clock=08:54 --period=م
    //   --greeting=...] و--dump-dark-menu و--dump-tab-strip.
    // الساعة مدخلة صراحة فلا وقت وهمي في المخرجات.
    let arg_value = |name: &str| {
        args.iter()
            .find_map(|a| a.strip_prefix(name).map(str::to_owned))
            .unwrap_or_default()
    };
    if args.iter().any(|a| a == "--dump-start-page") {
        let clock = arg_value("--clock=");
        let period = arg_value("--period=");
        let greeting = arg_value("--greeting=");
        let view = NtpView {
            clock: &clock,
            period: &period,
            greeting: &greeting,
            stats: (0, 0, 0),
            widgets: NtpWidgets::default(),
        };
        print!("{}", render_start_page_html_with(&DEFAULT_SHORTCUTS, &view));
        return Ok(());
    }
    if args.iter().any(|a| a == "--dump-dark-menu") {
        print!("{}", render_dark_menu_html(&app_menu_items_ar(), true, 800));
        return Ok(());
    }
    if args.iter().any(|a| a == "--dump-tab-strip") {
        print!(
            "{}",
            render_tab_strip_html(
                &["تبويب جديد", "Wikipedia", "GitHub", "YouTube"],
                0,
                true,
                1280,
            )
        );
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(theme::PRODUCT_NAME)
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        theme::PRODUCT_NAME,
        options,
        Box::new(|cc| Ok(Box::new(ShellApp::new(cc)))),
    )
}

/// تحميل خط عربي من النظام إن وُجد (لعناوين صفحات عربية لاحقًا)؛
/// غيابه لا يكسر شيئًا. لا خطوط مضمّنة في الشريحة الأولى.
fn install_system_font(ctx: &egui::Context) {
    // مرشحات كل نظام على حدة: مسارات Linux لا تُجرَّب على
    // Windows ولا العكس، وعلى Windows يُحترم %WINDIR% الفعلي
    // (قد لا يكون C:\Windows) مع بقائه احتياطًا أخيرًا.
    #[cfg(target_os = "windows")]
    let candidates: Vec<std::path::PathBuf> = {
        let windir = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
        ["segoeui.ttf", "tahoma.ttf", "arial.ttf"]
            .iter()
            .map(|name| windir.join("Fonts").join(name))
            .collect()
    };
    #[cfg(not(target_os = "windows"))]
    let candidates: Vec<std::path::PathBuf> = [
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    .iter()
    .map(std::path::PathBuf::from)
    .collect();
    for path in &candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts.font_data.insert(
                "system".to_owned(),
                std::sync::Arc::new(FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("system".to_owned());
            ctx.set_fonts(fonts);
            return;
        }
    }
}

fn install_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = color(theme::BACKGROUND);
    visuals.window_fill = color(theme::BACKGROUND);
    visuals.extreme_bg_color = color(theme::SURFACE);
    visuals.faint_bg_color = color(theme::SURFACE);
    visuals.override_text_color = Some(color(theme::TEXT));
    visuals.widgets.noninteractive.bg_fill = color(theme::SURFACE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, color(theme::TEXT_MUTED));
    visuals.widgets.inactive.bg_fill = color(theme::SURFACE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, color(theme::TEXT));
    visuals.widgets.hovered.bg_fill = color(theme::SURFACE_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, color(theme::WHITE));
    visuals.widgets.active.bg_fill = color(theme::WHITE);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, color(theme::BLACK));
    visuals.selection.bg_fill = color(theme::ACCENT);
    visuals.selection.stroke = Stroke::new(1.0_f32, color(theme::BLACK));
    ctx.set_visuals(visuals);
}

struct ShellApp {
    state: BrowserState,
    /// إعدادات Shields لكل موقع (مخزن content-settings
    /// بخطط crates/shields المترجمة)؛ حفظها في البروفايل
    /// عمل مالك profile/المضيف، فهنا حية لعمر النافذة.
    shields: SiteSettings,
    /// تاريخ زيارات هذه النافذة لمواقع قمة NTP وقصّ
    /// الاحتفاظ؛ الحفظ في ملف البروفايل عند مالكه.
    history_store: HistoryStore,
    address: String,
    address_synced_url: String,
    search: String,
    shields_open: bool,
    status: String,
}

impl ShellApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_system_font(&cc.egui_ctx);
        install_theme(&cc.egui_ctx);
        let state = BrowserState::new();
        let url = state.active_tab().url().to_owned();
        Self {
            state,
            shields: SiteSettings::default(),
            history_store: HistoryStore::default(),
            address: url.clone(),
            address_synced_url: url,
            search: String::new(),
            shields_open: false,
            status: "Core slice 1 shell — Chromium engine not wired yet".to_owned(),
        }
    }

    fn sync_address(&mut self) {
        let url = self.state.active_tab().url();
        if url != self.address_synced_url {
            self.address = url.to_owned();
            self.address_synced_url = url.to_owned();
        }
    }

    fn navigate_input(&mut self, input: &str) {
        let target = self.state.navigate_active_input(input);
        record_visit(&mut self.history_store, &target, now_unix());
        self.status = match &target {
            NavigationTarget::Internal(page) => format!("Opened {}", page.url()),
            NavigationTarget::Url(url) => {
                format!("{url} — resolved and saved; page rendering awaits Chromium")
            }
            NavigationTarget::Search { query, .. } => {
                format!("Search: {query} — results await Chromium")
            }
        };
        self.sync_address();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (ctrl, shift, key_t, key_w, key_tab, key_l, key_r, left, right) = ctx.input(|i| {
            (
                i.modifiers.ctrl,
                i.modifiers.shift,
                i.key_pressed(Key::T),
                i.key_pressed(Key::W),
                i.key_pressed(Key::Tab),
                i.key_pressed(Key::L),
                i.key_pressed(Key::R),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
            )
        });
        if ctrl && key_t && shift {
            if self.state.reopen_closed().is_some() {
                self.status = "Reopened closed tab".to_owned();
            }
        } else if ctrl && key_t {
            self.state.open_new_tab_page();
            self.status = "New tab".to_owned();
        } else if ctrl && key_w {
            self.state.close_active();
            self.status = "Closed tab".to_owned();
        } else if ctrl && key_tab && shift {
            self.state.cycle_prev();
        } else if ctrl && key_tab {
            self.state.cycle_next();
        } else if ctrl && key_l {
            ctx.memory_mut(|m| m.request_focus(Id::new("address")));
        } else if ctrl && key_r {
            self.status = format!("Reload {}", self.state.reload());
        }
        let alt = ctx.input(|i| i.modifiers.alt);
        if alt && left {
            self.state.go_back();
        } else if alt && right {
            self.state.go_forward();
        }
        self.sync_address();
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui) {
        let mut activate: Option<usize> = None;
        let mut close: Option<usize> = None;
        let mut new_tab = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("ONYX")
                    .strong()
                    .size(15.0)
                    .color(color(theme::WHITE)),
            );
            ui.label(
                RichText::new("RUST")
                    .strong()
                    .size(15.0)
                    .background_color(color(theme::ACCENT))
                    .color(color(theme::BLACK)),
            );
            ui.add_space(10.0);
            ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, tab) in self.state.tabs().iter().enumerate() {
                        let active = index == self.state.active_index();
                        let title: String = tab.title().chars().take(22).collect();
                        let text = if active {
                            RichText::new(title)
                                .strong()
                                .color(color(theme::TAB_ACTIVE_TEXT))
                        } else {
                            RichText::new(title).color(color(theme::TEXT_MUTED))
                        };
                        // حبة تبويب TEAM12: أسلوب visual_parity
                        // نفسه (نشط مرتفع بحد ذهبي كامل ونصف
                        // قطر Brave ‏8، غير نشط ذائب في الشريط).
                        let pill = tab_pill_style(active, false);
                        let mut button = Button::new(text)
                            .min_size(Vec2::new(150.0, 32.0))
                            .fill(color(pill.bg))
                            .corner_radius(pill.radius as f32);
                        if let Some(border) = pill.border {
                            button = button.stroke(Stroke::new(1.0_f32, color(border)));
                        }
                        if ui.add(button).clicked() {
                            activate = Some(index);
                        }
                        if ui
                            .add(Button::new("×").min_size(Vec2::new(24.0, 30.0)))
                            .on_hover_text("Close tab (Ctrl+W)")
                            .clicked()
                        {
                            close = Some(index);
                        }
                        ui.add_space(4.0);
                    }
                    if ui
                        .add(Button::new("+").min_size(Vec2::new(34.0, 30.0)))
                        .on_hover_text("New tab (Ctrl+T)")
                        .clicked()
                    {
                        new_tab = true;
                    }
                });
            });
        });
        if let Some(index) = activate {
            self.state.activate(index);
        }
        if let Some(index) = close {
            self.state.close_tab(index);
            self.status = "Closed tab".to_owned();
        }
        if new_tab {
            self.state.open_new_tab_page();
            self.status = "New tab".to_owned();
        }
        self.sync_address();
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let can_back = self.state.active_tab().can_go_back();
        let can_forward = self.state.active_tab().can_go_forward();
        let mut action: Option<&str> = None;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(can_back, Button::new("<"))
                .on_hover_text("Back (Alt+Left)")
                .clicked()
            {
                action = Some("back");
            }
            if ui
                .add_enabled(can_forward, Button::new(">"))
                .on_hover_text("Forward (Alt+Right)")
                .clicked()
            {
                action = Some("forward");
            }
            if ui.button("⟳").on_hover_text("Reload (Ctrl+R)").clicked() {
                action = Some("reload");
            }
            if ui.button("Home").on_hover_text("Home").clicked() {
                action = Some("home");
            }
            // شارة Shields من بيانات لوحة الموقع الحالي
            // (panel_data) لا حالة تبويب عامة.
            let panel = shields_panel_for(&self.shields, self.state.active_tab().url());
            let shields_label = match &panel {
                Some(p) if !p.settings.enabled => "⛨ Shields: Off",
                Some(p) => match p.settings.ads {
                    AdBlockMode::Aggressive => "⛨ Shields: Aggressive",
                    AdBlockMode::Standard => "⛨ Shields",
                    AdBlockMode::Allow => "⛨ Shields: Allow",
                },
                None => "⛨ Shields",
            };
            if ui.button(shields_label).clicked() {
                self.shields_open = !self.shields_open;
            }
            let address = TextEdit::singleline(&mut self.address)
                .id(Id::new("address"))
                .hint_text("Search or type a URL")
                .desired_width(ui.available_width() - 190.0);
            let response = ui.add(address);
            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let input = self.address.clone();
                self.navigate_input(&input);
            }
            if ui.button("Menu").on_hover_text("Settings").clicked() {
                action = Some("settings");
            }
        });
        match action {
            Some("back") => {
                self.state.go_back();
            }
            Some("forward") => {
                self.state.go_forward();
            }
            Some("reload") => {
                self.status = format!("Reload {}", self.state.reload());
            }
            Some("home") => self.navigate_input(InternalPage::NewTab.url()),
            Some("settings") => self.navigate_input(InternalPage::Settings.url()),
            _ => {}
        }
        self.sync_address();
        if self.shields_open {
            ui.separator();
            self.shields_panel(ui);
        }
    }

    /// لوحة Shields للموقع الحالي: كل قيمة معروضة من
    /// `ShieldsPanelData` وكل تغيير عبر setters
    /// `SiteSettings` المترجمة، فتُقرأ اللوحة بعدها من
    /// المخزن نفسه. حدود صريحة: العدّادات صفر حتى يُربط
    /// المحرك، وCNAME uncloaking وقوائم adblock الكاملة
    /// غير مربوطة بعد (TEAM6-SHIELDS) فلا ادعاء حجب حي.
    fn shields_panel(&mut self, ui: &mut egui::Ui) {
        let url = self.state.active_tab().url().to_owned();
        let Some(panel) = shields_panel_for(&self.shields, &url) else {
            let d = self.shields.defaults;
            ui.label(format!(
                "Shields defaults: {} · ads/trackers {:?} · cookies {:?} · \
                 fingerprinting {:?} · HTTPS {:?}. Open a web site for per-site controls.",
                if d.enabled { "on" } else { "off" },
                d.ads,
                d.cookies,
                d.fingerprint,
                d.https
            ));
            return;
        };
        let host = panel.host.clone();
        let s = panel.settings;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Shields for {host}"))
                    .strong()
                    .color(color(theme::WHITE)),
            );
            if panel.has_site_override {
                ui.label(RichText::new("(site override)").color(color(theme::TEXT_MUTED)));
            }
            ui.label(
                RichText::new(format!(
                    "Blocked: {} ads/trackers · {} cookies · {} HTTPS upgrades",
                    panel.counters.ads_trackers,
                    panel.counters.cookies_stripped,
                    panel.counters.https_upgrades
                ))
                .color(color(theme::TEXT_MUTED)),
            );
        });
        let mut enabled = s.enabled;
        if ui.checkbox(&mut enabled, "Shields up").changed() {
            self.shields.set_enabled_for_host(&host, enabled);
        }
        ui.horizontal(|ui| {
            ui.label("Ads & trackers:");
            for (mode, label) in [
                (AdBlockMode::Standard, "Standard"),
                (AdBlockMode::Aggressive, "Aggressive"),
                (AdBlockMode::Allow, "Allow"),
            ] {
                if ui.selectable_label(s.ads == mode, label).clicked() {
                    // التجميل مربوط بمستوى الإعلانات كما الأصل.
                    self.shields.set_ads_mode_for_host(&host, mode);
                }
            }
            ui.label(
                RichText::new(format!(
                    "cosmetic {:?}, first-party {}",
                    s.cosmetic,
                    if panel.first_party_cosmetic_enabled {
                        "on"
                    } else {
                        "off"
                    }
                ))
                .color(color(theme::TEXT_MUTED)),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Cookies:");
            for (mode, label) in [
                (CookieBlockMode::CrossSiteBlocked, "Cross-site blocked"),
                (CookieBlockMode::Blocked, "Blocked"),
                (CookieBlockMode::Allow, "Allow"),
            ] {
                if ui.selectable_label(s.cookies == mode, label).clicked() {
                    self.shields.set_cookies_mode_for_host(&host, mode);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Fingerprinting:");
            // Strict مخفي افتراضيًا كما المرجع
            // (show_strict_fingerprinting معطلة)، فلا يُعرض
            // خيارًا؛ إن خُزّن يظهر اسمه فقط.
            for (mode, label) in [
                (FingerprintMode::StandardMode, "Standard"),
                (FingerprintMode::AllowMode, "Allow"),
            ] {
                if ui
                    .selectable_label(panel.fingerprint_mode == mode, label)
                    .clicked()
                {
                    self.shields.set_fingerprint_mode_for_host(&host, mode);
                }
            }
            if panel.fingerprint_mode == FingerprintMode::StrictMode {
                ui.label("Strict");
            }
            ui.label(
                RichText::new(format!(
                    "farbling {} · reduce language {}",
                    match panel.farbling_level {
                        FarblingLevel::Off => "off",
                        FarblingLevel::Balanced => "balanced",
                        FarblingLevel::Maximum => "maximum",
                    },
                    if s.reduce_language { "on" } else { "off" }
                ))
                .color(color(theme::TEXT_MUTED)),
            );
        });
        ui.horizontal(|ui| {
            ui.label("HTTPS upgrade:");
            for (mode, label) in [
                (HttpsUpgradeMode::StandardMode, "Standard"),
                (HttpsUpgradeMode::StrictMode, "Strict"),
                (HttpsUpgradeMode::DisabledMode, "Disabled"),
            ] {
                if ui.selectable_label(s.https == mode, label).clicked() {
                    self.shields.set_https_mode_for_host(&host, mode);
                }
            }
            let mut noscript = s.noscript_blocked;
            if ui.checkbox(&mut noscript, "Block scripts").changed() {
                self.shields.set_noscript_blocked_for_host(&host, noscript);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Auto-shred:");
            for (mode, label) in [
                (AutoShredMode::Never, "Never"),
                (AutoShredMode::LastTabClosed, "Last tab closed"),
                (AutoShredMode::AppExit, "App exit"),
            ] {
                if ui.selectable_label(s.auto_shred == mode, label).clicked() {
                    self.shields.set_auto_shred_for_host(&host, mode);
                }
            }
            if panel.has_site_override && ui.button("Reset site settings").clicked() {
                self.shields.reset_host(&host);
            }
        });
        ui.label(
            RichText::new(
                "Settings are stored per site in the shields model; blocking itself, \
                 CNAME uncloaking and full adblock lists arrive with the engine.",
            )
            .size(12.0)
            .color(color(theme::TEXT_MUTED)),
        );
    }

    fn bookmarks_bar(&mut self, ui: &mut egui::Ui) {
        if !self.state.bookmark_bar_visible() {
            return;
        }
        let mut go: Option<&str> = None;
        ui.horizontal(|ui| {
            for shortcut in DEFAULT_SHORTCUTS {
                if ui.button(shortcut.title).clicked() {
                    go = Some(shortcut.url);
                }
            }
        });
        if let Some(url) = go {
            let url = url.to_owned();
            self.navigate_input(&url);
        }
    }

    fn start_page(&mut self, ui: &mut egui::Ui) {
        let mut go: Option<String> = None;
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.horizontal(|ui| {
                let total = 330.0;
                ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                ui.label(
                    RichText::new("ONYX")
                        .strong()
                        .size(52.0)
                        .color(color(theme::WHITE)),
                );
                ui.label(
                    RichText::new(" RUST ")
                        .strong()
                        .size(52.0)
                        .background_color(color(theme::ACCENT))
                        .color(color(theme::BLACK)),
                );
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new("Your browser — black and gold")
                    .size(16.0)
                    .color(color(theme::TEXT_MUTED)),
            );
            ui.add_space(30.0);
            ui.horizontal(|ui| {
                let width = 540.0_f32.min(ui.available_width() - 40.0); // بحث Brave NTP
                ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                let search = TextEdit::singleline(&mut self.search)
                    .hint_text("Search or type a URL")
                    .desired_width(width - 110.0);
                let response = ui.add(search);
                let submitted = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if ui
                    .add(
                        Button::new(RichText::new("Search").strong().color(color(theme::BLACK)))
                            .fill(color(theme::ACCENT))
                            .min_size(Vec2::new(96.0, 30.0)),
                    )
                    .clicked()
                    || submitted
                {
                    go = Some(self.search.clone());
                }
            });
            ui.add_space(36.0);
            // مواقع القمة من تاريخ الزيارات بعدد الجسر
            // (top_sites)؛ بلا تاريخ بعد الاختصارات
            // الافتراضية كما كانت.
            let top = top_site_cards(&self.history_store);
            let cards: Vec<(String, String)> = if top.is_empty() {
                DEFAULT_SHORTCUTS
                    .iter()
                    .map(|s| (s.title.to_owned(), s.url.to_owned()))
                    .collect()
            } else {
                top
            };
            if !self.history_store.records.is_empty() {
                ui.label(
                    RichText::new("Top sites")
                        .size(13.0)
                        .color(color(theme::TEXT_MUTED)),
                );
                ui.add_space(8.0);
            }
            ui.horizontal_wrapped(|ui| {
                let width = 760.0_f32.min(ui.available_width() - 40.0);
                ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
                for (title, url) in &cards {
                    let initial: String = title.chars().take(1).collect();
                    let card =
                        Button::new(RichText::new(format!("{initial} · {title}")).size(15.0))
                            .min_size(Vec2::new(112.0, 84.0));
                    if ui.add(card).clicked() {
                        go = Some(url.clone());
                    }
                    ui.add_space(8.0);
                }
            });
        });
        if let Some(input) = go {
            if !input.trim().is_empty() {
                self.navigate_input(&input);
            }
        }
    }

    fn internal_page(&mut self, ui: &mut egui::Ui, page: InternalPage) {
        let mut go: Option<String> = None;
        ui.add_space(28.0);
        ui.heading(RichText::new(page.title()).size(30.0).strong());
        ui.add_space(14.0);
        match page {
            InternalPage::Settings => {
                ui.label(format!(
                    "Bookmarks bar: {:?} (from the copied settings core)",
                    self.state.bookmark_bar_state()
                ));
                let d = self.shields.defaults;
                ui.label(format!(
                    "Shields defaults: {} · ads/trackers {:?} · cosmetic {:?} · \
                     cookies {:?} · fingerprinting {:?} · HTTPS {:?} · auto-shred {:?}",
                    if d.enabled { "on" } else { "off" },
                    d.ads,
                    d.cosmetic,
                    d.cookies,
                    d.fingerprint,
                    d.https,
                    d.auto_shred
                ));
                ui.label(
                    RichText::new(
                        "Full settings arrive with the settings slice; \
                         this page is the shell placeholder, not a claim.",
                    )
                    .color(color(theme::TEXT_MUTED)),
                );
            }
            InternalPage::Bookmarks => {
                for shortcut in DEFAULT_SHORTCUTS {
                    if ui
                        .button(format!("{} — {}", shortcut.title, shortcut.url))
                        .clicked()
                    {
                        go = Some(shortcut.url.to_owned());
                    }
                }
            }
            InternalPage::Downloads => {
                ui.label(
                    RichText::new("No downloads yet. Downloads arrive with the engine slice.")
                        .color(color(theme::TEXT_MUTED)),
                );
            }
            InternalPage::History => {
                let entries: Vec<(String, String)> = self
                    .state
                    .all_history()
                    .iter()
                    .map(|e| (e.title.clone(), e.url.clone()))
                    .collect();
                if entries.is_empty() {
                    ui.label("No history yet.");
                }
                for (title, url) in entries {
                    if ui.button(format!("{title} — {url}")).clicked() {
                        go = Some(url);
                    }
                }
            }
            InternalPage::NewTab => {}
            // صفحات مرحلتي 4-6 تُعرض في مضيف CEF؛ العارض
            // المؤقت يسميها فقط ولا يدّعي تنفيذها.
            other => {
                ui.label(format!("{} — available in the CEF host.", other.title()));
            }
        }
        if let Some(url) = go {
            self.navigate_input(&url);
        }
    }

    fn external_page(&mut self, ui: &mut egui::Ui) {
        let url = self.state.active_tab().url().to_owned();
        ui.vertical_centered(|ui| {
            ui.add_space(90.0);
            ui.label(RichText::new("⛨").size(44.0));
            ui.heading(RichText::new(url.clone()).size(22.0).strong());
            ui.add_space(12.0);
            ui.label(
                RichText::new(
                    "Address resolved and saved in this tab's history.\n\
                     Rendering web pages needs the Chromium engine, \
                     which is not wired in slice 1 yet —\n\
                     so this placeholder says so instead of faking a page.",
                )
                .size(15.0)
                .color(color(theme::TEXT_MUTED)),
            );
            ui.add_space(20.0);
            if ui.button("Back to start page").clicked() {
                self.navigate_input(InternalPage::NewTab.url());
            }
        });
        // المنطقة كلها قابلة للنقر لإرجاع التركيز من شريط العنوان.
        let _ = ui.interact(ui.max_rect(), Id::new("page"), Sense::click());
    }
}

impl eframe::App for ShellApp {
    // TEAM14: eframe 0.34 استبدل App::update بـApp::ui
    // وTopBottomPanel::show بـPanel::show_inside؛ نفس
    // اللوحات والمحتوى والترتيب بلا تغيير وظيفة.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        Panel::top("chrome").show_inside(ui, |ui| {
            ui.add_space(6.0);
            self.tab_strip(ui);
            ui.add_space(6.0);
            self.toolbar(ui);
            self.bookmarks_bar(ui);
            ui.add_space(6.0);
        });
        Panel::bottom("status").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} tab(s) · {}",
                        self.state.tabs().len(),
                        self.status
                    ))
                    .size(12.0)
                    .color(color(theme::TEXT_MUTED)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(theme::PRODUCT_NAME)
                            .size(12.0)
                            .strong()
                            .color(color(theme::TEXT_MUTED)),
                    );
                });
            });
        });
        CentralPanel::default().show_inside(ui, |ui| {
            let url = self.state.active_tab().url().to_owned();
            match url.as_str() {
                "onyx://newtab" => self.start_page(ui),
                "onyx://settings" => self.internal_page(ui, InternalPage::Settings),
                "onyx://bookmarks" => self.internal_page(ui, InternalPage::Bookmarks),
                "onyx://downloads" => self.internal_page(ui, InternalPage::Downloads),
                "onyx://history" => self.internal_page(ui, InternalPage::History),
                _ => self.external_page(ui),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c6_shields_panel_from_model_not_placeholder() {
        let mut shields = SiteSettings::default();
        // صفحة داخلية: لا لوحة موقع.
        assert!(shields_panel_for(&shields, "onyx://newtab").is_none());
        let panel = shields_panel_for(&shields, "https://Example.COM/page").unwrap();
        assert_eq!(panel.host, "example.com");
        assert!(panel.settings.enabled);
        assert_eq!(panel.settings.ads, AdBlockMode::Standard);
        assert_eq!(panel.fingerprint_mode, FingerprintMode::StandardMode);
        assert_eq!(panel.farbling_level, FarblingLevel::Balanced);
        assert!(!panel.has_site_override);
        assert_eq!(panel.counters, BlockCounters::default());
        // تغييرات اللوحة عبر الـsetters تُقرأ من panel_data،
        // ولا تسري على نطاق فرعي (مضيف دقيق).
        shields.set_ads_mode_for_host("example.com", AdBlockMode::Aggressive);
        shields.set_cookies_mode_for_host("example.com", CookieBlockMode::Blocked);
        shields.set_noscript_blocked_for_host("example.com", true);
        let panel = shields_panel_for(&shields, "https://example.com/").unwrap();
        assert_eq!(panel.settings.ads, AdBlockMode::Aggressive);
        assert!(panel.first_party_cosmetic_enabled);
        assert_eq!(panel.settings.cookies, CookieBlockMode::Blocked);
        assert!(panel.settings.noscript_blocked);
        assert!(panel.has_site_override);
        let sub = shields_panel_for(&shields, "https://sub.example.com/").unwrap();
        assert_eq!(sub.settings.ads, AdBlockMode::Standard);
        // إطفاء وإعادة تعيين كما أزرار اللوحة.
        shields.set_enabled_for_host("example.com", false);
        assert!(
            !shields_panel_for(&shields, "https://example.com/")
                .unwrap()
                .settings
                .enabled
        );
        shields.reset_host("example.com");
        let panel = shields_panel_for(&shields, "https://example.com/").unwrap();
        assert!(panel.settings.enabled);
        assert_eq!(panel.settings.ads, AdBlockMode::Standard);
        assert!(!panel.has_site_override);
    }

    #[test]
    fn c6_history_visit_retention_and_top_sites() {
        let mut store = HistoryStore::default();
        let now = 1_800_000_000;
        // داخلي لا يُسجَّل، وويب/بحث يُسجَّلان.
        assert_eq!(
            record_visit(
                &mut store,
                &NavigationTarget::Internal(InternalPage::NewTab),
                now
            ),
            0
        );
        assert!(store.records.is_empty());
        record_visit(
            &mut store,
            &NavigationTarget::Url("https://a.example/".into()),
            now - 100,
        );
        record_visit(
            &mut store,
            &NavigationTarget::Url("https://b.example/".into()),
            now,
        );
        // الأحدث أولًا من top_sites الجسر.
        let cards = top_site_cards(&store);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].1, "https://b.example/");
        assert_eq!(cards[1].0, "a.example");
        // زيارة بعد 91 يومًا تقصّ القديم باحتفاظ 90 الافتراضي.
        let pruned = record_visit(
            &mut store,
            &NavigationTarget::Url("https://c.example/".into()),
            now + 91 * 86_400,
        );
        assert_eq!(pruned, 2);
        assert_eq!(store.records.len(), 1);
        assert_eq!(top_site_cards(&store)[0].1, "https://c.example/");
    }
}
