//! أبعاد واجهة Brave كما هي في السورس — مرحلة 1 من النواة
//! (قرارا عبد الله 22:25 و02:29، SPEC-AR.md بندا 22 و23).
//!
//! المصدر الحرفي: `reference/brave-core/chromium_src/chrome/browser/ui/
//! layout_constants.cc` (تجاوزات Brave فوق Chromium) و
//! `browser/ui/views/brave_layout_provider.cc` (أنصاف أقطار الزوايا).
//! القيم للوضع العادي غير المدمج وغير اللمسي (الافتراضي على ويندوز):
//! `UseCompactHorizontalTabs()` افتراضيًا خطأ و`touch_ui` خطأ.
//!
//! هذه الوحدة منطق نقي بلا مكتبة رسم: مضيف المحرك (CEF Views على
//! Linux للإثبات، WebView2 أولًا على ويندوز) يستهلك نفس الأرقام،
//! فلا تتفرع الأبعاد بين المنصات. أي رقم هنا بلا مرجع سورس يُعد
//! عيب مطابقة؛ ما لم يوجد في السورس مصرّح به في
//! `docs/CORE-STAGE1-AR.md` ولا يُخترع هنا.

/// ارتفاع التبويب الواحد: `tabs::GetHorizontalTabHeight()` غير المدمج.
pub const TAB_HEIGHT: i32 = 32;
/// التباعد الرأسي حول التبويب: `GetHorizontalTabVerticalSpacing()`.
pub const TAB_VERTICAL_SPACING: i32 = 4;
/// ارتفاع شريط التبويبات: تبويب + تباعد علوي وسفلي، بلا تداخل مع
/// شريط الأدوات (`kTabstripToolbarOverlap = 0` عند Brave لأن
/// تبويباته حبوب عائمة بفجوة مقصودة تحتها).
pub const TAB_STRIP_HEIGHT: i32 = TAB_HEIGHT + TAB_VERTICAL_SPACING * 2;
/// الفجوة الأفقية بين التبويبات: `GetHorizontalTabGap()` = التباعد الرأسي.
pub const TAB_GAP: i32 = TAB_VERTICAL_SPACING;
/// حشوة التبويب الداخلية: `GetHorizontalTabPadding()` غير المدمج.
pub const TAB_PADDING: i32 = 8;
/// ارتفاع فاصل التبويبات: `kTabSeparatorHeight`.
pub const TAB_SEPARATOR_HEIGHT: i32 = 16;

/// ارتفاع شريط العنوان: `kLocationBarHeight` غير المدمج.
pub const LOCATION_BAR_HEIGHT: i32 = 32;
/// نصف قطر زاوية عناصر شريط العنوان: `kLocationBarChildCornerRadius`.
pub const LOCATION_BAR_CHILD_RADIUS: i32 = 6;
/// حشوة شريحة أيقونة شريط العنوان: `kLocationBarChipPadding` غير المدمج.
pub const LOCATION_BAR_CHIP_PADDING: i32 = 6;
/// حشوة عناصر شريط العنوان: `kLocationBarElementPadding` غير المدمج.
pub const LOCATION_BAR_ELEMENT_PADDING: i32 = 2;
/// أقصى عرض شريط العنوان: `kLocationBarMaxWidth` في
/// `browser/ui/views/toolbar/brave_toolbar_view.cc` (VIS-10).
pub const LOCATION_BAR_MAX_WIDTH: i32 = 1080;

/// عرض شريط العنوان وهامشه الأفقي لكل جهة، بمنطق
/// `CalcLocationBarMargin`/`GetLocationBarMarginHPercent`
/// الحرفي في `brave_toolbar_view.cc`: هامش مستهدف 7% من
/// عرض شريط الأدوات (0% تحت 700، ‏3% تحت 850، ‏5% تحت
/// 1000)، لا يضيّق العنوان تحت حدّه الأدنى، والفائض فوق
/// 1080 يتحول هامشًا. يُرجع (العرض، الهامش لكل جهة).
/// التوسيط النهائي داخل الشريط حساب مضيف (مواضع أزرار).
#[must_use]
pub fn location_bar_layout(toolbar_width: i32, available: i32, min_width: i32) -> (i32, i32) {
    if available <= 0 {
        return (0, 0);
    }
    let percent = if toolbar_width < 700 {
        0.0
    } else if toolbar_width < 850 {
        0.03
    } else if toolbar_width < 1000 {
        0.05
    } else {
        0.07
    };
    let max_margin = ((available - min_width) / 2).max(0);
    #[allow(clippy::cast_possible_truncation)]
    let mut margin = ((f64::from(toolbar_width) * percent) as i32).min(max_margin);
    let mut width = available - margin * 2;
    if width > LOCATION_BAR_MAX_WIDTH {
        margin += (width - LOCATION_BAR_MAX_WIDTH) / 2;
        width = LOCATION_BAR_MAX_WIDTH;
    }
    (width.max(0), margin.max(0))
}

/// نصف قطر حبة التبويب: `tabs::kTabBorderRadius = 8`
/// في `chromium_src/chrome/browser/ui/layout_constants.h`
/// ويرجعه `GetTabCornerRadius` في
/// `browser/ui/views/tabs/brave_tab_strip_layout_helper.cc`.
/// (كان 16 مشتقًا عندنا؛ صُحّح لقيمة المصدر، TEAM10.)
pub const TAB_PILL_RADIUS: i32 = 8;

/// ملاءمة قائمة منبثقة لارتفاع النافذة (VIS-05): تُرجع
/// (الارتفاع المعروض، تحتاج تمريرًا؟). القائمة لا تتجاوز
/// ما تحت نقطة فتحها ناقص هامش سفلي؛ الفائض تمرير لا
/// قصّ صامت لآخر عنصر. القيم مدخلات مضيف لا ثوابت Brave.
#[must_use]
pub fn menu_fit(
    window_height: i32,
    top_offset: i32,
    content_height: i32,
    bottom_margin: i32,
) -> (i32, bool) {
    let room = (window_height - top_offset - bottom_margin).max(0);
    if content_height <= room {
        (content_height.max(0), false)
    } else {
        (room, true)
    }
}

/// ارتفاع زر شريط الأدوات غير اللمسي: `kToolbarButtonHeight`.
pub const TOOLBAR_BUTTON_HEIGHT: i32 = 28;
/// أيقونة زر شريط الأدوات العادية: التعليق في السورس يحسمها
/// `(28 - 20) / 2 = 4` حشوة، أي الأيقونة 20.
pub const TOOLBAR_BUTTON_ICON_SIZE: i32 = 20;
/// أيقونة صغيرة اختيارية: `kToolbarsSmallIconSize`.
pub const TOOLBAR_SMALL_ICON_SIZE: i32 = 18;
/// نصف قطر زاوية شريط الأدوات: `kToolbarCornerRadius`.
pub const TOOLBAR_CORNER_RADIUS: i32 = 8;
/// هامش شريط الأدوات الداخلي الرأسي: `TOOLBAR_INTERIOR_MARGIN`
/// ‏`Insets::VH(4, 6)` غير المدمج.
pub const TOOLBAR_INTERIOR_MARGIN_V: i32 = 4;
/// هامش شريط الأدوات الداخلي الأفقي (نفس المرجع).
pub const TOOLBAR_INTERIOR_MARGIN_H: i32 = 6;
/// ارتفاع شريط الأدوات الكلي: عنوان + هامش علوي وسفلي.
/// **مشتق عندنا لا ثابت صريح في ملف Brave المفحوص**
/// (VIS-10): 32+4×2؛ الارتفاع الفعلي عند Brave يحكمه
/// Chromium upstream. لا يُنسب للمصدر كقيمة موثقة.
pub const TOOLBAR_HEIGHT: i32 = LOCATION_BAR_HEIGHT + TOOLBAR_INTERIOR_MARGIN_V * 2;

/// حشوة نص التحكم الرأسية: `DISTANCE_CONTROL_VERTICAL_TEXT_PADDING`
/// في `BraveLayoutProvider::GetDistanceMetric`.
pub const CONTROL_VERTICAL_TEXT_PADDING: i32 = 8;
/// نصف قطر الزاوية المنخفض/المتوسط/العالي في `BraveLayoutProvider`.
pub const CORNER_RADIUS: i32 = 4;
/// نصف قطر الزاوية الأقصى في `BraveLayoutProvider`.
pub const CORNER_RADIUS_MAXIMUM: i32 = 8;
/// نصف قطر زوايا المحتوى المستديرة: `kRoundedCornersBorderRadius`.
pub const CONTENT_CORNER_RADIUS: i32 = 6;

/// ارتفاع «الكروم» الكلي فوق الصفحة بلا شريط إشارات:
/// شريط تبويبات + شريط أدوات.
pub const CHROME_HEIGHT: i32 = TAB_STRIP_HEIGHT + TOOLBAR_HEIGHT;

/// عرض التبويبات العمودية الموسعة الافتراضي:
/// `kVerticalTabsExpandedWidth` مسجل 220 في
/// `browser/ui/tabs/brave_tab_prefs.cc`.
pub const VERTICAL_TABS_EXPANDED_WIDTH: i32 = 220;
/// ارتفاع التبويب العمودي وتباعده: `kVerticalTabHeight = 32`
/// و`kVerticalTabsSpacing = 4` في
/// `browser/ui/views/tabs/brave_tab_strip_layout_helper.h`.
pub const VERTICAL_TAB_HEIGHT: i32 = 32;
pub const VERTICAL_TABS_SPACING: i32 = 4;
/// زر الشريط الجانبي: `SidebarButtonView::kSidebarButtonSize`
/// ‏28 وهامشه `kMargin` ‏4، فيكون عرض الشريط 36
/// ‏(`browser/ui/views/sidebar/sidebar_button_view.{h,cc}`).
pub const SIDEBAR_BUTTON_SIZE: i32 = 28;
pub const SIDEBAR_BUTTON_MARGIN: i32 = 4;
pub const SIDEBAR_WIDTH: i32 = SIDEBAR_BUTTON_SIZE + SIDEBAR_BUTTON_MARGIN * 2;
/// أيقونة الشريط الجانبي الافتراضية 20 (`GetDefaultIconSize`).
pub const SIDEBAR_ICON_SIZE: i32 = 20;

/// صندوق بحث صفحة البداية: عرض 540 في
/// `components/brave_new_tab_ui/components/search/SearchBox.tsx`
/// (`width: 540px`)؛ الارتفاع 48 ونصف القطر 12 عندنا
/// (رمز radius.xl في Nala غير موجود في المرجع المجلوب).
/// (كان 416 من مسار refresh غير الموجود؛ صُحّح، TEAM10.)
pub const NTP_SEARCH_MAX_WIDTH: i32 = 540;
pub const NTP_SEARCH_HEIGHT: i32 = 48;
pub const NTP_SEARCH_RADIUS: i32 = 12;
/// بلاطة موقع في صفحة البداية: 72×107 وحاوية أيقونة
/// 56×56 بنصف قطر 16 وفجوة 8
/// (`components/brave_new_tab_ui/components/default/gridSites/index.ts`).
/// (كان الارتفاع 82؛ صُحّح لقيمة المصدر، TEAM10.)
pub const NTP_TILE_WIDTH: i32 = 72;
pub const NTP_TILE_HEIGHT: i32 = 107;
pub const NTP_TILE_ICON_SIZE: i32 = 56;
pub const NTP_TILE_ICON_RADIUS: i32 = 16;
/// فجوة بلاطات صفحة البداية 8 (نفس المرجع).
pub const NTP_TILE_GAP: i32 = 8;

/// مقاييس القائمة الداكنة (TEAM12): **عندنا معلنة** لا
/// من brave-core — أبعاد قوائم Brave في Chromium upstream
/// غير المجلوب، فلا تُنسب للمصدر. العرض 320 قريب من
/// قائمة CEF البيضاء في لقطة TEAM11 ‏(~330 عند 1280)
/// بلا ازدحام اختصارات RTL، وصف 36 مريح للمس/ماوس،
/// ونصف قطر 12 هوية ONYX (الهدف المعتمد)، وحشو 6.
pub const MENU_WIDTH: i32 = 320;
pub const MENU_ITEM_HEIGHT: i32 = 36;
pub const MENU_SEPARATOR_HEIGHT: i32 = 9;
pub const MENU_PADDING: i32 = 6;
pub const MENU_RADIUS: i32 = 12;
/// ارتفاع قائمة بعدد صفوف وفواصل، قبل `menu_fit`.
#[must_use]
pub const fn menu_content_height(items: usize, separators: usize) -> i32 {
    MENU_PADDING * 2 + MENU_ITEM_HEIGHT * items as i32 + MENU_SEPARATOR_HEIGHT * separators as i32
}

/// مقاييس widgets صفحة البداية (TEAM12): بطاقة الإحصاء
/// وشرائح التخصيص في الهدف المعتمد؛ **عندنا** ما لم
/// يُذكر مصدر Brave (بحث 540 وبلاطة 72×107 أعلاه).
/// تحت 900px تتكدس البطاقة والشرائح بدل التصادم في
/// الزوايا (ازدحام RTL/ضيق)، وفوقه زوايا منطقية.
pub const NTP_WIDGET_RADIUS: i32 = 16;
pub const NTP_STATS_MIN_WIDTH: i32 = 340;
pub const NTP_CORNERS_MIN_WIDTH: i32 = 900;
pub const NTP_CLOCK_FONT_SIZE: i32 = 68;
pub const NTP_PERIOD_FONT_SIZE: i32 = 26;

/// احتياطي أزرار شريط الأدوات عند حساب عرض العنوان
/// (TEAM11): مشتق عندنا من ترتيب Brave في
/// `brave_toolbar_view.cc` وأحجام المصدر أعلاه، لا ثابت
/// منسوب للمصدر: 11 زرًا×28 + Shields ‏52 + تباعد
/// 13×2 + حشو 6×2 = 398 ≈ 400. كان المضيف يحجز 560
/// فيضيق العنوان ويترك فراغًا أحادي الجانب (ازدحام/قصّ
/// RTL في لقطات TEAM10)؛ الهامش النسبي نفسه من
/// `location_bar_layout` الحرفي.
pub const TOOLBAR_BUTTONS_RESERVE: i32 = 400;
/// احتياطي شريط التبويبات (TEAM11): مشتق عندنا: بحث
/// تبويبات 32 + جديد 32 + أزرار نافذة 3×44 + فجوات/حشو
/// ≈ 240، بهامش أمان 60 حتى لا يُقصّ زر البحث عند
/// الحافة في RTL (لقطة TEAM10). حدود التبويب نفسها
/// Chromium لا brave-core كما في `tab_width`.
pub const TAB_STRIP_RESERVE: i32 = 300;

/// عرض التبويب عند عدد معين داخل عرض شريط متاح.
///
/// Brave/Chromium يوزعان العرض المتاح على التبويبات بحد أقصى
/// وحد أدنى ثم قصّ؛ ثوابت الحدين في كود Chromium نفسه لا في
/// brave-core، فلا تُخترع هنا: الدالة تأخذ الحدين من المستدعي
/// وتطبق التوزيع فقط، وقيمتاهما عيب مطابقة مفتوح حتى تُدرس
/// من سورس Chromium أو تُقاس من Brave نفسه (CORE-STAGE1-AR.md).
#[must_use]
pub fn tab_width(available: i32, tab_count: usize, min_width: i32, max_width: i32) -> i32 {
    if tab_count == 0 || available <= 0 {
        return max_width;
    }
    let gaps = TAB_GAP * i32::try_from(tab_count.saturating_sub(1)).unwrap_or(i32::MAX);
    let each = (available - gaps) / i32::try_from(tab_count).unwrap_or(i32::MAX);
    each.clamp(min_width, max_width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brave_layout_constants_match_source_values() {
        // layout_constants.cc: تبويب 32، تباعد 4، شريط 40، عنوان 32.
        assert_eq!(TAB_HEIGHT, 32);
        assert_eq!(TAB_STRIP_HEIGHT, 40);
        assert_eq!(LOCATION_BAR_HEIGHT, 32);
        assert_eq!(TOOLBAR_HEIGHT, 40);
        assert_eq!(CHROME_HEIGHT, 80);
        assert_eq!(TOOLBAR_BUTTON_HEIGHT, 28);
        assert_eq!(TOOLBAR_BUTTON_ICON_SIZE, 20);
        // حشوة الزر من تعليق السورس: (28 - 20) / 2 = 4.
        assert_eq!(
            (TOOLBAR_BUTTON_HEIGHT - TOOLBAR_BUTTON_ICON_SIZE) / 2,
            TOOLBAR_INTERIOR_MARGIN_V
        );
    }

    #[test]
    fn location_bar_caps_at_1080_like_brave() {
        // نافذة عريضة: العرض 1080 بالضبط والفائض هامش.
        let (w, m) = location_bar_layout(1920, 1600, 200);
        assert_eq!(w, 1080);
        assert_eq!(m, (1600 - 1080) / 2);
        // 1280: هامش 7% من شريط الأدوات بلا بلوغ السقف.
        let (w, m) = location_bar_layout(1280, 1000, 200);
        assert_eq!(m, 89); // 1280*0.07 مقطوعًا كما C++
        assert_eq!(w, 1000 - 178);
        // ضيّق: لا هامش نسبي، والحد الأدنى محمي.
        assert_eq!(location_bar_layout(600, 500, 200), (500, 0));
        let (w, _) = location_bar_layout(1280, 300, 280);
        assert!(w >= 280, "min width protected: {w}");
        assert_eq!(location_bar_layout(1280, 0, 200), (0, 0));
    }

    #[test]
    fn menu_never_clips_silently_at_800() {
        // قائمة أطول من المتاح عند 800: تمرير لا قصّ.
        assert_eq!(menu_fit(800, 80, 900, 8), (712, true));
        assert_eq!(menu_fit(800, 80, 600, 8), (600, false));
        assert_eq!(TAB_PILL_RADIUS, 8);
    }

    #[test]
    fn chrome_geometry_fits_without_overflow() {
        // TEAM10: كل شريط = حشو + محتوى + حشو بالضبط؛
        // تجاوز واحد كان يدفع الحبوب فوق شريط الأدوات.
        assert_eq!(TAB_STRIP_HEIGHT, TAB_VERTICAL_SPACING * 2 + TAB_HEIGHT);
        assert_eq!(
            TOOLBAR_HEIGHT,
            TOOLBAR_INTERIOR_MARGIN_V * 2 + LOCATION_BAR_HEIGHT
        );
        assert_eq!(VERTICAL_TAB_HEIGHT, TAB_HEIGHT);
        assert_eq!(VERTICAL_TABS_SPACING, TAB_GAP);
        assert_eq!(
            SIDEBAR_WIDTH,
            SIDEBAR_BUTTON_SIZE + SIDEBAR_BUTTON_MARGIN * 2
        );
        assert_eq!(NTP_SEARCH_MAX_WIDTH, 540);
        assert_eq!(
            (NTP_TILE_WIDTH, NTP_TILE_HEIGHT, NTP_TILE_ICON_SIZE),
            (72, 107, 56)
        );
    }

    #[test]
    fn team11_reserves_leave_room_without_crowding() {
        // 1280: عنوان أوسع من حجز 560 القديم، بهامش Brave
        // النسبي 7%، وداخل سقف 1080.
        let (w, m) = location_bar_layout(1280, 1280 - TOOLBAR_BUTTONS_RESERVE, 240);
        assert_eq!(m, 89);
        assert_eq!(w, 880 - 178);
        assert!(w > 542, "wider than TEAM10 reserve-560 width: {w}");
        // 4 تبويبات عند 1280 لا تتجاوز المتاح بعد الاحتياطي.
        let each = tab_width(1280 - TAB_STRIP_RESERVE, 4, 48, 240);
        assert!(each * 4 + TAB_STRIP_RESERVE <= 1280 + TAB_GAP * 3);
        assert_eq!(TOOLBAR_BUTTONS_RESERVE, 400);
        assert_eq!(TAB_STRIP_RESERVE, 300);
    }

    #[test]
    fn team12_menu_and_widget_metrics() {
        // قائمة TEAM11: ‏17 صفًا و5 فواصل عند 800 لا تُقصّ
        // صامتًا؛ الارتفاع محسوب وmenu_fit يقرر التمرير.
        let h = menu_content_height(17, 5);
        assert_eq!(h, 12 + 612 + 45);
        assert_eq!(menu_fit(800, 80, h, 8), (669, false));
        assert_eq!(menu_fit(600, 80, h, 8), (512, true));
        const { assert!(MENU_WIDTH >= 300 && MENU_ITEM_HEIGHT >= 32) };
        // widgets: زوايا فوق 900 فقط، وإحصاء لا يضيق عن حده.
        const { assert!(NTP_CORNERS_MIN_WIDTH > NTP_STATS_MIN_WIDTH * 2) };
        const { assert!(NTP_CLOCK_FONT_SIZE > NTP_PERIOD_FONT_SIZE * 2) };
    }

    #[test]
    fn tab_width_distributes_and_clamps() {
        // تبويب واحد في شريط واسع يأخذ الحد الأقصى لا العرض كله.
        assert_eq!(tab_width(1200, 1, 40, 240), 240);
        // عشرة تبويبات تتقاسم العرض بعد الفجوات.
        assert_eq!(tab_width(1200, 10, 40, 240), (1200 - 36) / 10);
        // ازدحام شديد لا ينزل تحت الحد الأدنى.
        assert_eq!(tab_width(300, 20, 40, 240), 40);
        assert_eq!(tab_width(1200, 0, 40, 240), 240);
    }
}
