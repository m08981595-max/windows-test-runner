# تقييم Intel PresentMon لقياس FPS في ONYX Task Manager

تاريخ التقييم: 2026-12-27. البحث من التوثيق الرسمي لمشروع
[GameTechDev/PresentMon](https://github.com/gametechdev/presentmon)
(README الرئيسي + README تطبيق الكونسول + README الخدمة)، ومصادر ثانوية
موسومة صراحة حيث استُخدمت. كل ادعاء له حالة تحقق في الجدول الأخير.

## القرار

**عملية مرافقة اختيارية بجانب التطبيق، تقرأ stdout فقط.**

- نشغّل تطبيق الكونسول الرسمي `PresentMon-*-x64.exe` (نسمّيه عندنا
  `PresentMon.exe`) كعملية ابنة، ونقرأ CSV من stdout سطرًا سطرًا
  (`crates/otm-hud`: `PresentMonRunner` + `PresentMonParser` + `FpsTracker`).
- **لا injection ولا hooking ولا DLL داخل اللعبة**: PresentMon يقرأ أحداث
  ETW (Event Tracing for Windows) الخاصة بعرض الإطارات من خارج العملية.
- **غياب PresentMon = حالة صريحة `PresentMonMissing`** تُعرض للمستخدم،
  ولا يُعرض أي رقم FPS تقديري أو بديل. نفس الشيء عند رفض الصلاحية
  (`PermissionRequired`) أو عدم رصد لعبة (`GameNotDetected`).
- لا نستخدم خدمة PresentMon ولا الـSDK في المرحلة الأولى (الأسباب تحت).

## ما هو PresentMon وكيف يُوزَّع

المستودع الرسمي فيه أربعة مكوّنات (مؤكد من README الرئيسي):

| المكوّن | الوصف | موقفنا |
|---|---|---|
| PresentData | مكتبة جمع/تحليل أحداث ETW منخفضة المستوى (C++) | لا نربطها مباشرة |
| **PresentMon Console Application** | تطبيق كونسول مستقل يجمع CSV من تطبيق هدف؛ ثنائي الإصدار مثل `PresentMon-2.3.1-x64.exe` | **هذا ما ندمجه** |
| PresentMon Service | خدمة Windows (`PresentMonSharedService`) تجمع ETW + قياسات عتاد (حرارة/طاقة/استخدام GPU من NVAPI وغيرها) وتعرّضها عبر PresentMon API | لا: تتطلب تثبيت خدمة بصلاحيات، وربط DLL |
| PresentMon Capture Application | واجهة GUI + overlay فوق الخدمة | لا: عندنا HUD خاص بنا |

الثنائيات الرسمية على intel.com وصفحة إصدارات GitHub. الـSDK (من الإصدار
2.3.1): الخدمة تثبّت `PresentMonAPI2.dll` بجانبها، والتطبيقات تحمّله
ديناميكيًا أو عبر `PresentMonAPI2Loader.dll/.lib`، والملفات اختيارية التثبيت
في `Program Files\Intel\PresentMon\SDK` — والتوثيق يحذّر أن شحن نسختنا من
`PresentMonAPI2.dll` بدل نسخة الخدمة لا يضمن توافقًا ثنائيًا. هذا وحده سبب
كافٍ لتأجيل مسار الخدمة/SDK: مسار الكونسول لا يحتاج تثبيتًا ولا خدمة ولا
توافق DLL، وثمنه الوحيد أننا لا نحصل على قياسات عتاد GPU من PresentMon
(عندنا مصادرنا الخاصة لها في بقية المشروع).

## الترخيص

**MIT** (مؤكد: شارة الترخيص في المستودع + نص الترخيص في README:
Copyright (C) 2017-2024 Intel Corporation). MIT يسمح بالاستخدام والنسخ
والتوزيع وإعادة التوزيع مع المنتج، بشرط إبقاء إشعار حقوق النشر ونص
الترخيص في النسخ/الأجزاء الجوهرية.

التزامات عملية علينا عند الشحن:

1. تضمين نص ترخيص PresentMon وإشعار Intel في مجلد التطبيق/صفحة «حول».
2. تثبيت إصدار محدد معروف (pin) والتحقق من بصمته (SHA-256) وقت التغليف،
   لا «أحدث إصدار» عشوائيًا — أعمدة CSV والأعلام تتغير بين الإصدارات.
   (نُفِّذ في موجة 2، 2026-12-27: الإصدار المثبّت 2.6.1 وبصمته تحت،
   والـCI ينزّله من إصدار GitHub الرسمي ويفشل عند أي اختلاف بصمة،
   ويضعه بجانب التطبيق مع ملف الترخيص في الحزمة.)
3. عدم تقديمه كأنه من صنعنا أو معتمد من Intel.

## الصلاحيات (ETW)

مؤكد من README الرئيسي (قسم Troubleshooting) ومن رد المشرف على القضية
[#96](https://github.com/GameTechDev/PresentMon/issues/96):

- بدء جلسة تتبع ETW يحتاج **صلاحيات مسؤول أو عضوية مجموعة
  "Performance Log Users"**. بدون أيٍّ منهما يفشل PresentMon بخطأ
  `failed to start trace session (access denied)`. هذا قيد من Windows
  نفسه، لا اختيار من Intel.
- إضافة المستخدم للمجموعة تتم مرة واحدة (compmgmt.msc كمسؤول) وتحتاج
  تسجيل خروج/دخول؛ بعدها يعمل الالتقاط دون رفع صلاحيات كل مرة.
- بدون صلاحيات مسؤول تكون معلومات العمليات ناقصة للعمليات على حسابات
  أخرى أو قصيرة العمر: تظهر `<unknown>` في CSV ولا يمكن استهدافها بالاسم
  (`--process_name`). لعبة المستخدم نفسه على حسابه لا تتأثر بهذا عادة،
  لكن الحالة يجب أن تظهر بصدق لو حدثت.

موقفنا: **لا نرفع صلاحيات التطبيق كله من أجل FPS، ولا نستخدم
`--restart_as_admin`** (يعيد تشغيل PresentMon مرتفعًا منفصلًا عنا فيصعب
إيقافه وربطه). عند الرفض نعرض `PermissionRequired` مع شرح الخيارين
(تشغيل كمسؤول، أو الانضمام للمجموعة مرة واحدة) ونترك القرار للمستخدم.
`PresentMonRunner::stderr_tail()` يحتفظ بآخر أسطر stderr لتشخيص الرفض
وتمييزه عن غيره.

## أعلام CLI التي نستخدمها (موثقة رسميًا)

من [README-ConsoleApplication.md](https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md):

| العلم | المعنى | لماذا |
|---|---|---|
| `--process_name <name>` | تسجيل عمليات بهذا الاسم فقط (قابل للتكرار) | استهداف اللعبة وحدها |
| `--output_stdout` | كتابة CSV إلى stdout | قراءة مباشرة دون ملفات وسيطة |
| `--no_console_stats` | عدم عرض إحصائيات الكونسول | stdout يبقى CSV نقيًا |
| `--session_name ONYXTaskManager` | اسم جلسة ETW خاص بنا بدل الافتراضي `PresentMon` | حتى لا نتصادم مع جلسات المستخدم |
| `--stop_existing_session` | إيقاف جلسة بنفس الاسم قبل البدء | مع اسمنا الخاص: يوقف جلستنا السابقة فقط، لا جلسة CapFrameX/PresentMon بدأها المستخدم |

ملاحظة إصدارات: الإصدارات القديمة (1.x) كانت تقبل الأعلام بشرطة واحدة
(`-process_name`)؛ التوثيق الحالي بشرطتين. لذلك نشترط عمليًا كونسول 2.x
عند الشحن المدمج، والـparser نفسه يتحمل صيغتي الأعمدة (تحت).

## صيغة CSV

كل صف = إطار عُرض، وكل القيم الزمنية بالملي ثانية (مؤكد من توثيق
الكونسول). الأعمدة الافتراضية في 2.x تشمل: `Application`, `ProcessID`,
`SwapChainAddress`, `PresentRuntime`, `SyncInterval`, `PresentFlags`,
`AllowsTearing`, `PresentMode`, `FrameType`, `CPUStartTime`, `MsCPUBusy`,
`MsCPUWait`, `MsGPULatency`, `MsGPUTime`, `MsGPUBusy`, `MsGPUWait`,
`DisplayLatency`, `DisplayedTime`, `MsAnimationError`, `AnimationTime`,
`MsBetweenPresents`, `MsInPresentAPI`, `MsBetweenDisplayChange`,
`MsUntilDisplayed`, `MsRenderPresentLatency`. صيغة 1.x (`--v1_metrics`)
أقصر وفيها `Runtime` و`Dropped` و`TimeInSeconds` و`MsUntilRenderComplete`
بدل بعض أعمدة 2.x.

ما يهمنا:

- **`MsBetweenPresents`** — الزمن بين استدعاء Present() الحالي والسابق
  بالملي ثانية = زمن الإطار. منه FPS و1% low عبر `FrameStats` في
  `otm-core`. موجود في الصيغتين.
- `Application` / `ProcessID` — هوية العملية (قد تكون `<unknown>` دون
  صلاحيات، انظر فوق).
- `MsBetweenDisplayChange` — كم بقي الإطار السابق معروضًا؛ مفيد تشخيصيًا
  لاحقًا، لا نستخدمه الآن.
- `PresentMode` — قيم مثل `Hardware: Independent Flip`,
  `Composed: Flip`, `Hardware: Legacy Flip` (الأخير = اللعبة مالكة
  للشاشة)؛ مفيد لتشخيص لماذا الـoverlay غير مرئي، لا للحساب.
- إطارات لم تصل الشاشة: `Dropped=1` في 1.x، و`DisplayedTime=NA` في 2.x.
  الـparser يتجاهلها: نعرض إطارات معروضة فعلًا، وزمن الإطار المعروض
  التالي يشمل فترة الإطار الساقط أصلًا فلا يضيع زمن من الحساب.

الـparser يحدد الأعمدة **بالاسم من سطر الترويسة** (لا بمواضع ثابتة)،
ويتجاهل أسطر البانر (`**RECORDING**`) والأسطر الفاسدة وقيم `NA` وغير
الموجبة. عينات الاختبار في `otm-hud` موسومة كعينات اختبار بصيغة موثقة،
ليست بيانات منتج.

## دعم واجهات الرسوميات

مؤكد من README الرئيسي: يعمل عبر DirectX وOpenGL وVulkan، على عتاد
مختلف، لتطبيقات سطح المكتب وUWP. تفاصيل وقيود موثقة:

- **DX11/DX12** (وDX9/DXGI تاريخيًا): المسار الأكمل قياسًا.
- **OpenGL/Vulkan**: تظهر `Runtime`/`PresentRuntime` بقيمة `Other` عادة،
  وبها instrumentation أقل في مسار العرض: `CPUFramePacingStall` دائمًا 0
  و`CPUFrameTime` أقل دقة قليلًا، ويؤثر ذلك في حسابات زمن الاستجابة
  المشتقة منه. زمن الإطار `MsBetweenPresents` نفسه يبقى أساس حسابنا.
- **HWS** (Hardware-Accelerated GPU Scheduling): قياسات عمل GPU
  (`msUntilRenderStart`, `msUntilRenderComplete`, `msGPUActive`...) قد
  تتأخر/تكبر (~0.5ms في مثال GPU-bound موثق). لا نعتمد على هذه الأعمدة.
- **توليد الإطارات** (Frame Generation): `MsBetweenPresents` يعدّ
  الإطارات المقدَّمة بما فيها المولّدة؛ إصدارات الخدمة الحديثة تميّز
  FPS-Presents / FPS-Display / FPS-App. رقمنا إذن «FPS الإطارات
  المقدَّمة/المعروضة» ويجب تسميته بصدق في الواجهة، لا ادعاء أنه معدل
  إطارات اللعبة الأصلية عند تفعيل التوليد.

## Exclusive Fullscreen وAnti-Cheat — فصل مهم

يجب فصل شيئين يختلطان عادة:

1. **الالتقاط (القياس)**: ETW خارجي، لا يتأثر بوضع الشاشة؛ اللعبة في
   Exclusive Fullscreen تُقاس عاديًا. لا injection ولا hooking في مسار
   الكونسول الذي نستخدمه. (تنبيه: خدمة PresentMon فيها ميزة تجريبية
   اختيارية لحقن كود وميض لقياسات بصرية خاصة — لا نستخدمها ولا نقربها.)
2. **عرض الـHUD**: نافذتنا topmost click-through منفصلة. في
   Borderless/Windowed تظهر فوق اللعبة. في **True Exclusive Fullscreen**
   (خاصة DX9/10/11 مع إيقاف Fullscreen Optimizations، وبعض ألعاب
   OpenGL/Vulkan) تتجاوز اللعبة مركّب سطح المكتب فلا تستطيع أي نافذة
   عادية الظهور فوقها؛ الحل العملي Borderless. تطبيق Intel نفسه يستخدم
   Z-bands + `uiAccess` في الـmanifest ليظهر فوق أوضاع أكثر — تقنية غير
   موثقة رسميًا من Microsoft وتتطلب توقيعًا/موضع تثبيت خاصًا؛ **لا
   نتبناها الآن**، ونوثّق القيد للمستخدم بدل وعد كاذب.
   (مصادر هذا البند ثانوية: مشاريع overlay مفتوحة تستخدم نفس المنهج —
   انظر الروابط — لم يُتحقق منه على جهاز بعد.)

**Anti-Cheat**: غياب الحقن والـhooking يجعل المنهج منخفض المخاطر مقارنة
بـRTSS/Afterburner، وهو المنهج الذي تبنيه أدوات معروفة (CapFrameX وOCAT
وFrameView مذكورة في README الرسمي كبرامج مبنية على PresentMon). لكن
**لا ضمان مطلقًا**: بعض أنظمة مكافحة الغش أو العمليات المحمية أو سياسات
المؤسسات قد تقيد الوصول إلى ETW أو تتعامل بحذر مع أي overlay. صياغتنا
للمستخدم: «لا يحقن شيئًا في اللعبة» — حقيقة تصميم — دون وعد «آمن 100%
ولن تُحظر أبدًا». عند تقييد ETW تظهر الحالة الصريحة بدل رقم مختلق.

## مخاطر وتكاليف تشغيلية

- **حمل stdout**: سطر CSV لكل إطار؛ عند FPS عالٍ هذا تدفق مستمر. خيط
  القارئ يفرّغ الأنبوب دائمًا وقناة `mpsc` غير محدودة فلا يُحبس
  PresentMon أبدًا بانتظار الواجهة. إن مات تطبيقنا وبقي المرافق حيًا
  امتلأت ذاكرة الأنبوب (مشكلة موثقة في قضايا المشروع) — لذلك `Drop`
  و`stop()` ينهيان المرافق، ويجب على طبقة التطبيق ضمان ذلك عند الإغلاق.
- **إيقاف المرافق فقط**: `stop()` يقتل عملية PresentMon الابنة وحدها،
  لا اللعبة ولا غيرها.
- **تعارض الجلسات**: حُلّ باسم جلسة خاص (فوق).
- **نافذة كونسول**: `CREATE_NO_WINDOW` حتى لا تومض نافذة CMD.
- **إصدار غير متوقع بجانب التطبيق أو على PATH**: الـparser بالاسم يتحمل
  اختلاف الأعمدة، والأعلام بشرطتين تفترض 2.x؛ ثنائي 1.x قد يرفض الأعلام
  فيخرج بخطأ يظهر في `stderr_tail` كحالة صريحة لا كرقم.

## ما لم يُتحقق منه بعد (NOT TESTED)

- لم يُشغَّل PresentMon فعليًا على Windows في هذا التقييم (بحث توثيق
  فقط، ولا بناء محلي). الالتقاط الحقيقي، وسلوك الصلاحيات على جهاز
  المستخدم، وظهور الـHUD فوق ألعابه، كلها تحتاج اختبار جهاز/CI Windows.
- لم يُدمج أي ثنائي PresentMon في المنتج بعد، ولم تُحسب بصمة إصدار.
- سلوك `--output_stdout` مع `--no_console_stats` معًا على إصدار بعينه،
  وتوقيت وصول الأسطر (buffering)، يحتاج قياسًا على Windows.
- توافق Anti-Cheat بعينه غير مختبر ولا يُدّعى.

## حالة كل ادعاء

| الادعاء | الحالة | المصدر |
|---|---|---|
| الترخيص MIT مع إبقاء الإشعار | مؤكد رسمي | README الرئيسي + شارة المستودع |
| مكوّنات: PresentData / Console / Service / Capture App | مؤكد رسمي | README الرئيسي |
| الثنائيات على intel.com وGitHub releases؛ مثال `PresentMon-2.3.1-x64.exe` | مؤكد رسمي | README الرئيسي + README الكونسول |
| SDK: `PresentMonAPI2.dll` من 2.3.1، loader، تحذير التوافق الثنائي | مؤكد رسمي | README-Service |
| ETW يحتاج مسؤول أو Performance Log Users، وإلا access denied | مؤكد رسمي | README الرئيسي + قضية #96 |
| دون مسؤول: `<unknown>` ولا استهداف بالاسم لحسابات أخرى/قصيرة العمر | مؤكد رسمي | README الرئيسي |
| الأعلام الخمسة المستخدمة ومعانيها | مؤكد رسمي | README-ConsoleApplication |
| أعمدة CSV الافتراضية ومعنى `MsBetweenPresents`/`MsBetweenDisplayChange`/`PresentMode` | مؤكد رسمي | README-ConsoleApplication |
| `DisplayedTime=NA` = إطار غير معروض | مؤكد رسمي | README-ConsoleApplication |
| DirectX/OpenGL/Vulkan + UWP؛ OpenGL/Vulkan أقل instrumentation | مؤكد رسمي | README الرئيسي |
| HWS يضخّم قياسات GPU قليلًا | مؤكد رسمي | README الرئيسي |
| CapFrameX/OCAT/FrameView مبنية على PresentMon | مؤكد رسمي | README الرئيسي |
| الـoverlay العادي يختفي في True Exclusive Fullscreen؛ Borderless هو الحل | ثانوي، غير مختبر عندنا | مشاريع overlay مفتوحة (روابط تحت) |
| لا injection = مخاطر Anti-Cheat منخفضة، بلا ضمان مطلق | استنتاج تصميم + ثانوي | منهج ETW الموثق + مصادر ثانوية |
| أداء/توقيت الالتقاط على جهاز المستخدم | NOT TESTED | — |

## المصادر

رسمية:

- المستودع والREADME الرئيسي: https://github.com/gametechdev/presentmon
- README تطبيق الكونسول (الأعلام والأعمدة):
  https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md
- README الخدمة والSDK:
  https://raw.githubusercontent.com/GameTechDev/PresentMon/main/README-Service.md
- README تطبيق الالتقاط:
  https://raw.githubusercontent.com/GameTechDev/PresentMon/main/README-CaptureApplication.md
- قضية الصلاحيات #96: https://github.com/GameTechDev/PresentMon/issues/96

ثانوية (قيود overlay/Anti-Cheat فقط، موسومة كذلك في النص):

- https://github.com/KeremAvciogli/PeekFPS/
- https://github.com/p1ccalo/fps-counter

## موجة 2 — تثبيت الإصدار والتحقق في CI (2026-12-27)

الإصدار المثبّت (pin) في `ci/onyx-task-manager-windows.yml`:

| البند | القيمة |
|---|---|
| الإصدار | PresentMon 2.6.1 (كونسول x64)، من إصدار GitHub الرسمي `GameTechDev/PresentMon` وسم `v2.6.1` |
| الملف | `PresentMon-2.6.1-x64.exe` — 980,320 بايت |
| SHA-256 | `809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a` (بصمة `digest` المنشورة في GitHub Releases API لهذا الأصل بالذات؛ الـCI يفشل عند أي اختلاف) |
| الترخيص | `LICENSE.txt` من نفس الوسم، SHA-256 ‏`4c949341b1893c8c6ad82f7fb4eedf622cd1fd9c22a9af8f19b2dac19d1947b6`، يُشحن في الحزمة باسم `PresentMon-LICENSE.txt` بجانب `PresentMon.exe` |
| موضع الشحن | بجانب `onyx-task-manager.exe` في حزمة Portable ZIP — وهو أول موضع يبحث فيه `locate_presentmon` |

خطوات الـCI (Windows Server 2025 على GitHub، ليس Windows 11 ولا جهاز
المستخدم): تنزيل + تحقق بصمة، تشغيل `--help` كإثبات أن الثنائي يعمل،
محاولة التقاط حقيقية بأعلام المنتج نفسها (`--process_name
onyx-task-manager.exe --output_stdout --no_console_stats --session_name
ONYXTaskManagerCI --stop_existing_session`) أثناء تشغيل التطبيق نفسه،
ثم تمرير المخرجات الفعلية على الـparser الحقيقي
(`crates/otm-hud/examples/parse_presentmon_csv.rs`). لا injection ولا
hooking في أي خطوة.

### نتيجة CI الفعلية (2026-12-27، Windows Server 2025)

التشغيل الأخير: run 52040560827
(https://github.com/m08981595-max/windows-test-runner/actions/runs/52040560827)،
commit `cd1e4b5`، **success**، artifact `onyx-task-manager-windows`
‏8,886,601 بايت، digest
`sha256:c1061ced580b5f09b21fcc508cdaf69ab1a4d7327b36c24da2732693cdf0773a`.
سبقته ثلاثة تشغيلات ناجحة أثناء بناء الأدلة (52036941346 و52038337334
و52039481450) بنفس النتائج الجوهرية.

ما ثبت فعلًا على الـrunner:

- تنزيل PresentMon 2.6.1 وبصمتا SHA-256 (الثنائي والترخيص) طابقتا
  المثبّت — الخطوة تفشل عند أي اختلاف ولم تفشل.
- `--help` أنتج مخرجات (الخطوة ترمي إن لم يُنتج شيئًا) — الثنائي يعمل.
- `--self-test` وجد `PresentMon.exe` بجانب التطبيق (`presentmon_found
  True`)، مع خدمات 259 (105 تعمل) وGPU ‏Microsoft Basic Render Driver.
- جلسة ETW بدأت وبقيت تلتقط، ومع `--timed 6 --terminate_after_timed`
  خرج PresentMon بنفسه بـexit code ‏0 — الأعلام صالحة والجلسة تعمل.

ما لم يثبت — **TM-11 ما زال BLOCKED**:

- الالتقاط المستهدف (`onyx-task-manager.exe`، عارض برمجي بلا DXGI
  presents) والالتقاط التشخيصي غير المستهدف معًا أنتجا ملفًا من
  **2 بايت فقط (BOM)** في 6 ثوانٍ، بلا ترويسة CSV وبلا أي إطار، حتى مع
  الإنهاء الرشيق الذي يسمح بالـflush. التفسير المرجح: لا عملية على
  هذا الـrunner (Basic Render Driver، تركيب برمجي) تقدّم إطارات DXGI
  يرصدها ETW؛ لم يُثبت عكس ذلك ولا يُدّعى.
- الـparser الحقيقي شُغِّل على الملفين الفعليين ورفضهما صراحة
  (`header_found: false`, exit 2) — سلوك صحيح، لكنه **ليس** إثبات
  parser على مخرجات إطارات حقيقية؛ ذلك ما زال بعينات الاختبار فقط.
- الحسم يحتاج جهازًا حقيقيًا بـGPU ولعبة DX11/DX12 (جهاز المستخدم
  بموافقته)، وهناك يُقاس FPS و1% low ويُقارن بأداة مرجعية.
