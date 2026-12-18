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
/// عند Brave شريط العنوان هو الأطول (32) فيحكم الارتفاع.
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
/// زر الشريط الجانبي: `SidebarButtonView::kSidebarButtonSize`
/// ‏28 وهامشه `kMargin` ‏4، فيكون عرض الشريط 36
/// ‏(`browser/ui/views/sidebar/sidebar_button_view.{h,cc}`).
pub const SIDEBAR_BUTTON_SIZE: i32 = 28;
pub const SIDEBAR_BUTTON_MARGIN: i32 = 4;
pub const SIDEBAR_WIDTH: i32 = SIDEBAR_BUTTON_SIZE + SIDEBAR_BUTTON_MARGIN * 2;
/// أيقونة الشريط الجانبي الافتراضية 20 (`GetDefaultIconSize`).
pub const SIDEBAR_ICON_SIZE: i32 = 20;

/// صندوق بحث صفحة البداية (refresh): أقصى عرض 416 وارتفاع
/// أدنى 48 ونصف قطر 12 (`search_box.style.ts`).
pub const NTP_SEARCH_MAX_WIDTH: i32 = 416;
pub const NTP_SEARCH_HEIGHT: i32 = 48;
pub const NTP_SEARCH_RADIUS: i32 = 12;
/// بلاطة موقع في صفحة البداية: 72×82 وأيقونة 56
/// (`top_sites.style.ts`: tileWidth/tileHeight/icon-size).
pub const NTP_TILE_WIDTH: i32 = 72;
pub const NTP_TILE_HEIGHT: i32 = 82;
pub const NTP_TILE_ICON_SIZE: i32 = 56;
/// فجوة بلاطات صفحة البداية 8 (`top_sites.style.ts`).
pub const NTP_TILE_GAP: i32 = 8;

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
