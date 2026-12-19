# مضيف Windows WebView2 — `crates/win-host`

مضيف ONYX RUST الحقيقي على ويندوز: جانب المحرك فقط خلف حدود
`EngineBoundary` (`crates/shell/src/engine.rs`)، بربط COM مباشر
`webview2-com =0.39.1` + `windows =0.62.2` (لا wry) كما في
`docs/ENGINE-SPIKE-WEBVIEW2-AR.md`.

## ما يفعله

- فحص WebView2 Evergreen runtime (`GetAvailableCoreWebView2BrowserVersionString`)؛
  غيابه رمز خروج **2** مميز عن فشل خطوة.
- نافذة Win32 واحدة (1024×720) + بيئة WebView2 بخيارات (إضافات
  مفعلة، منع تتبع مفعّل) + تحكم يملأ منطقة العميل ويتابع تغيير الحجم.
- تسجيل قبل التنقل: `NavigationCompleted` (نجاح/خطأ ويب/مصدر)،
  `DocumentTitleChanged` (سجل + عنوان نافذة)،
  `WebResourceRequested` مع مرشح `*` بالواجهة الحديثة
  `AddWebResourceRequestedFilterWithRequestSourceKinds`
  (`ICoreWebView2_22`، كل المصادر) ورجوع مسجَّل للمرشح القديم
  على runtime أقدم.
- قرار الاعتراض منطق نقي في `src/policy.rs` (لاحقات مضيف
  حجب/سماح + أجزاء URL؛ مستند ومخططات غير شبكية تمضي؛ السماح
  يغلب) يُختبر على أي نظام، وتنفيذه: مضيّ / ردّ 403 فارغ /
  ردّ 302 (هدف بـCRLF يُحجب لا يُحقن).
- تنقل لعنوان `--url` أو صفحة `data:` محلية افتراضية؛ لا وجهة
  شبكية افتراضية ولا أي وجهة Brave.

## الاستعمال

```powershell
onyx-rust-win-host.exe [--url <URL>] [--block-host tracker.example]...
                       [--allow-host cdn.tracker.example]... [--timeout-secs 30]
onyx-rust-win-host.exe --self-test [--timeout-secs 30]
onyx-rust-win-host.exe --help
```

رموز الخروج: `0` نجاح/PASS، `1` فشل/FAIL، `2` runtime غير متاح
(أو نظام غير ويندوز — stub صريح)، `64` خطأ وسائط.

مجلد بيانات المستخدم: `ONYX_WIN_HOST_USER_DATA` إن ضُبط، وإلا
`%LOCALAPPDATA%\ONYX RUST\win-host-profile` للتشغيل العادي،
ومجلد مؤقت معزول يُحذف بعد `--self-test`.

## الاختبار الذاتي لـCI

`--self-test` بلا أي تفاعل: ينشئ البيئة والتحكم، يتنقل لصفحة
`data:` محلية (عنوان معروف `ONYX-SELF-TEST` + مورد فرعي من
`blocked.invalid` المحجوب دائمًا في هذا الوضع)، ينتظر
`NavigationCompleted` ضمن مهلة كلية (`--timeout-secs`، افتراضي
30) مع ضخ رسائل، ثم يطبع `SELF-TEST PASS` أو
`SELF-TEST FAIL <سبب>` ويخرج برمز مناسب. كل مرحلة لها سطر
`WIN-HOST <step> OK|FAIL|INFO`.

معيار PASS الحالي: اكتمال تنقل ناجح + اكتمال فحص EME أدناه في
سياق آمن وتقريره كل أنظمة المفاتيح. وصول العنوان وحجب المورد
الفرعي فحصان مطبوعان `gating=no`. توفر DRM نفسه نتيجة مسجلة
لا بوابة PASS (انظر قسم DRM).

## DRM — مجاني فقط، بديلان لا ثالث لهما

قرار عبد الله (2026-12-19): DRM مجاني فقط، لا دفع ولا التزام
مدفوع ولا ترخيص Widevine مدفوع يُسعى إليه. البديلان:

2. **قدرة منصة WebView2 كما هي**: `--self-test` يجرّبها فعليًا
   كل تشغيل — صفحة محلية على أصل `https://onyx-selftest.invalid`
   افتراضي (virtual host mapping بمجلد مؤقت، `DENY_CORS`، سياق
   آمن كما يشترط EME، بلا شبكة) تستدعي
   `navigator.requestMediaKeySystemAccess` لـ
   `com.widevine.alpha` و`com.microsoft.playready`
   (`org.w3.clearkey` شاهد ضبط لا يُحسب DRM)، وعند القبول تنشئ
   `MediaKeys` وتقرأ الإعداد المقبول. النتيجة تُطبع سطور
   `WIN-HOST eme-probe INFO ...` حرفيًا مع
   `protected-playback-tested=no licence-claimed=no`: لا محتوى
   محمي ولا خادم تراخيص ولا `generateRequest` ولا تشغيل فعلي
   في الفحص، ونجاحه لا يثبت قبول أي خدمة بث ولا حدود جودة
   (robustness/L1/L3 قرار الخدمة وترخيصها). لا CDM يُضمَّن أو
   يُجلب أو يُنسخ من عندنا؛ أي قدرة تظهر ملك WebView2 runtime
   على الجهاز، وشحنها يحتاج تحقق شروط الـruntime بلا مقابل أو
   التزام مدفوع قبل أي ادعاء — الفحص وحده لا يمنح حقًا.
3. **شحن معلن بلا DRM** (بناء CEF بلا ترخيص، وأي بناء لا تثبت
   فيه قدرة مجانية بشروطها): الإعلان الرسمي في
   `src/eme.rs` (`NO_DRM_SHIP_DECLARATION_AR/EN`) ويُعرض حيث
   يُذكر DRM في الإعدادات/حول/عند طلب موقع محمي:

> هذا الإصدار يُشحن بلا DRM: لا يتضمن Widevine ولا PlayReady
> ولا أي وحدة فك تشفير محتوى، ولن تُجلب أو تُثبَّت أي وحدة
> كهذه. المواقع والخدمات التي تشترط DRM لتشغيل محتوى محمي
> (مثل بعض خدمات البث) لن تشغّل ذلك المحتوى هنا، وستظهر
> رسالة الخدمة نفسها بذلك. هذا قرار معلن لا نقص مخفي: لا
> ندفع مقابل ترخيص DRM ولا نلتزم به.

خطوة CI مقترحة (خارج هذا الكريت، يضيفها من يملك ملف CI بعد
تحديث `Cargo.lock` لتبعيات الكريت — CI الحالي `--locked`):

```yaml
- name: WebView2 host self-test
  run: .\target\release\onyx-rust-win-host.exe --self-test --timeout-secs 60
```

متطلبات تشغيل: WebView2 Evergreen runtime مثبّت (موجود مع Edge
على أجهزة ويندوز وrunners عادة) و`WebView2Loader.dll` بجانب
الـexe — `build.rs` ينسخه تلقائيًا من كاش Cargo
(`webview2-com-sys-0.39.1/<arch>/`) إلى مجلد البناء عند بناء
هدف ويندوز؛ إن حذّر البناء أنه لم يجده (vendoring مثلًا) انسخه
يدويًا من نفس المصدر بجانب الـexe.

## حدود الإثبات — صريحة

- نافذة المضيف مؤقتة وليست واجهة التوأم النهائية (SPEC-AR.md
  تنبيه 2026-12-17 23:32: النهائي زي Brave ويُثبت بلقطات
  جنب-بجنب). تبويب واحد، لا شريط عنوان/قوائم/إعدادات هنا.
- تطبيق console عمدًا (سجلات CI)؛ نافذة console ظاهرة في
  التشغيل العادي قيد مرحلة معلن.
- قدرات spike الأخرى (حقن مبكر، تنزيلات، كوكيز، إضافات،
  ذاكرة، تعليق) موثقة الواجهات في وثيقة الـspike ولم تدخل
  المضيف بعد؛ تدخل عند دمج shell خلف `EngineBoundary`.
- حجب مستندات الإطارات الفرعية غير مفعل: حدث الاعتراض الأساسي
  لا يميز تنقل المستخدم الرئيسي من إطار فرعي، وحجب تنقل
  المستخدم بقاعدة متعقب كسر لا حماية (عيب مفتوح معلن في
  `policy.rs`).
- مرشح `*` يعترض كل طلب عبر IPC ويحجبه حتى القرار — كلفة
  معروفة (وثيقة الـspike §5.1) تُقاس قبل تضييقه أو توسيعه.
- أي قدرة runtime لا تُعد مثبتة إلا بتشغيل ويندوز فعلي
  (`--self-test` في CI أو جهاز عبد الله بإذنه)؛ التصريف
  المتقاطع من Linux إثبات واجهات وربط فقط.
