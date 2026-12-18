# مثبت ONYX RUST لويندوز — زي تجربة Brave (SPEC بنود 24-26)

الحالة: **جاهز للبناء والفحص على Windows runner، لم يُثبَّت شيء على
جهاز عبد الله**، لأن ثنائي المتصفح لويندوز غير موجود/مثبت بعد.
لا يُسلَّم مثبت قبل اكتمال البناء واختباره ومراجعته (بند 24).

## التجربة المستهدفة زي Brave
- تثبيت لكل مستخدم بلا صلاحيات مدير في
  `%LOCALAPPDATA%\ONYXRust\Application\<version>\onyx-rust.exe`
  (نفس نمط Brave: مجلد إصدار داخل Application، تحديث بجانب القديم
  ثم تبديل، لا استبدال أعمى).
- اختصار سطح مكتب وقائمة ابدأ باسم ONYX RUST وبالأيقونة المعتمدة
  `onyx-rust-icon.ico` (نفس بصمة `assets/onyx-rust-icon.ico`،
  مثبّتة بالبصمة في سكربت البناء).
- مدخل إلغاء تثبيت في إعدادات ويندوز (HKCU Uninstall) بهويتنا،
  و`UninstallString` يشير لنسخة سكربت الإلغاء داخل مجلد الإصدار.
- إلغاء التثبيت يحفظ بيانات المستخدم افتراضيًا؛ الحذف بـ
  `-DeleteUserData` صراحة فقط.
- لا حذف ولا استبدال Brave، ولا نشر، وخدماتنا المقابلة الخاصة
  حيث الخدمة خادمية (بندا 25-26).

## الملفات
- `build-windows.ps1` — يبني `setup.exe` (خطة dry-run حاليًا،
  `--execute` مرفوض) بـcargo ويغلّفه مع `onyx-rust.exe` المُمرَّر
  والأيقونة وسكربتي التثبيت/الإلغاء في مجلد + zip +
  `payload-manifest.json` ببصمات SHA-256. يفشل صراحة بلا ثنائي
  حقيقي (مفقود/فارغ/غير PE) أو إصدار غير رباعي أو أيقونة مخالفة.
  `-WhatIf` للتحقق والعرض دون كتابة. لا تثبيت ولا نشر ولا توقيع.
- `install-onyx-rust.ps1` — يرفض العمل بلا `onyx-rust.exe` حقيقي
  (PE) وأيقونة وإصدار رقمي صالح؛ يدعم `-WhatIf`.
- `uninstall-onyx-rust.ps1` — يزيل ONYX RUST فقط ويحفظ البيانات
  افتراضيًا؛ يدعم `-WhatIf` و`-DeleteUserData`.
- `test-windows.ps1` — فحوص CI الآمنة (انظر أسفل).
- `onyx-rust-icon.ico` — الأيقونة المعتمدة كما هي.
- قوالب `onyx-rust-setup.manifest` و`version.rc.template` و
  `update-task.template.xml` — غير موصولة بالبناء بعد.

السكربتات متوافقة مع PowerShell 5.1 وpwsh 7 (الملفات العربية
بـUTF-8 BOM حتى لا تنكسر على 5.1).

## فحص CI على Windows runner (لا يثبّت شيئًا)

```powershell
pwsh -NoProfile -File installer/windows/test-windows.ps1
pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke
pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke -BrowserBuildDir <dir-with-onyx-rust.exe>
pwsh -NoProfile -File installer/windows/build-windows.ps1 -BrowserBuildDir <dir-with-onyx-rust.exe> -Version 0.1.0.0 -WhatIf
```

بدون ثنائي متصفح حقيقي يستعمل الفحص ثنائي المثبت المبني كبديل PE
مؤقت لفحوص WhatIf/التغليف فقط مع تصريح بذلك؛ لا يثبت شيئًا عن
المتصفح.

## ما لا يثبته إلا Windows فعلي/جهاز حقيقي
1. تثبيت/تشغيل/إلغاء فعليان (اختصارات COM، تسجيل HKCU، ظهور مدخل
   إلغاء التثبيت في الإعدادات) — الفحوص هنا WhatIf/parse فقط.
2. مضيف ويندوز فعلي للمتصفح وبناء `onyx-rust.exe` مفحوص، ثم حزمة
   بثنائي حقيقي بدل البديل المؤقت.
3. تنفيذ `setup.exe` الحقيقي (رفع صلاحية/رجوع عند رفض UAC، فك
   أرشيف، تسجيل متصفح افتراضي، مهام تحديث) — غير مكتوب بعد عمدًا.
4. تضمين version.rc/الأيقونة/manifest داخل setup.exe، والتوقيع،
   ومقارنة جنب Brave بعد وجوده على الجهاز، بلقطات.
