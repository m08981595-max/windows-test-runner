# مثبت ONYX RUST — جاهز لبناء/اختبار Windows runner، لا مثبت نهائي بعد

التجربة والخطوات توأم Brave (SPEC-AR.md بنود 24-26) بهوية
ONYX RUST والأيقونة المعتمدة دون لمسها. لا تسليم ولا تثبيت على
جهاز عبد الله ولا نشر الآن؛ التنفيذ الفعلي ينتظر اكتمال المتصفح
وإثباته. ما جُهّز هو البناء والفحص على Windows runner فقط.

- `src/lib.rs` — منطق الخطة النقي: نطاق التثبيت والرجوع عند رفض
  UAC، المسارات، التسجيل، الارتباطات، خطوات التثبيت بلا معالج،
  التحديث التفاضلي/الكامل، إلغاء التثبيت مع حفظ البيانات،
  وسائط setup، التحقق من وصف الحزمة (ومنع مسارات هاربة منها).
- `src/main.rs` — عرض خطة فقط (dry-run)؛ `--execute` مرفوض صراحة
  (exit 2) حتى بوابة Windows.
- `tests/plan_tests.rs` — 15 اختبارًا خفيفًا بلا تبعيات، منطق نقي
  يعمل على Windows كما على Linux.
- `windows/build-windows.ps1` — يبني `setup.exe` بـcargo ويغلّفه مع
  ثنائي متصفح مُمرَّر (`-BrowserBuildDir` فيه `onyx-rust.exe`) في
  مجلد + zip + `payload-manifest.json` ببصمات SHA-256. يفشل صراحة
  بلا ثنائي حقيقي (مفقود/فارغ/بلا ترويسة MZ)، أو إصدار غير رباعي،
  أو أيقونة مخالفة للبصمة المعتمدة. يدعم `-WhatIf` (تحقق وعرض
  فقط، بلا كتابة). لا يثبّت ولا ينشر ولا يوقّع.
- `windows/install-onyx-rust.ps1` / `uninstall-onyx-rust.ps1` —
  تثبيت/إلغاء لكل مستخدم، `-WhatIf` للفحص الجاف؛ الإلغاء يحفظ
  البيانات افتراضيًا (`-DeleteUserData` للحذف الصريح).
- `windows/test-windows.ps1` — فحوص CI الآمنة على runner (parse
  لكل السكربتات، cargo test/build، رفض `--execute`، رفض البناء
  بلا ثنائي، WhatIf للتثبيت/الإلغاء/البناء) دون تثبيت أي شيء.
  `-PackageSmoke` يضيف بناء حزمة فعليًا في مجلد مؤقت للتحقق من
  التغليف والبصمات.
- `windows/` أيضًا: قوالب manifest وversion.rc ومهمة التحديث
  المجدولة (تضمين version.rc/الأيقونة داخل setup.exe غير موصول
  بعد؛ الأيقونة تُشحن بجانب الثنائيات).
- `payload-manifest.example.json` — مثال وصف حزمة؛ البصمات
  الحقيقية ينتجها `build-windows.ps1` وقت البناء.

التوثيق الكامل: `../docs/TEAM7-INSTALLER-AR.md`

## فحص محلي خفيف (Linux/Windows)

```sh
CARGO_TARGET_DIR=/tmp/onyx-installer-target cargo test -j2 --offline
```

## فحص Windows runner (CI)

```powershell
pwsh -NoProfile -File installer/windows/test-windows.ps1
pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke
# بثنائي متصفح حقيقي:
pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke -BrowserBuildDir <dir-with-onyx-rust.exe>
pwsh -NoProfile -File installer/windows/build-windows.ps1 -BrowserBuildDir <dir-with-onyx-rust.exe> -Version 0.1.0.0 -WhatIf
pwsh -NoProfile -File installer/windows/build-windows.ps1 -BrowserBuildDir <dir-with-onyx-rust.exe> -Version 0.1.0.0 -OutputDir <out>
```

بدون `-BrowserBuildDir` يستعمل فحص CI ثنائي المثبت المبني نفسه
كبديل PE مؤقت لفحوص WhatIf/التغليف فقط، ويصرّح بذلك في المخرجات؛
هذا لا يثبت شيئًا عن المتصفح ولا ينتج مثبتًا قابلًا للتسليم.
