# مصفوفة الميزات — ONYX Task Manager 0.1.0

الحالات فقط: VERIFIED / NOT VERIFIED / BLOCKED / NOT SUPPORTED / FAILED.
التفصيل بندًا بندًا (510 بنود فرعية) في `docs/REQUIREMENTS-AR.md`.
تنبيه إثبات: GitHub windows-latest = Windows Server 2025، ليس Windows 11
ولا جهاز عبد الله. نجاح Linux لا يُسمى نجاح Windows.

| ID | الميزة | الحالة | الدليل / السبب |
|---|---|---|---|
| TM-01 | Rust + Desktop حقيقي بلا WebView | NOT VERIFIED | بناء Linux release + اختبارات Windows Server 2025 ناجحة؛ تشغيل Windows 11 مصور لم يحدث |
| TM-02 | عربي RTL مشكّل + إنجليزي LTR | NOT VERIFIED | صور Linux عربي سليم (evidence)؛ كل صفحة باللغتين على Windows لم تُصور |
| TM-03 | Overview حية | NOT VERIFIED | صورة Linux ببيانات حقيقية؛ مقارنة Windows Task Manager لم تحدث |
| TM-04 | Processes بحث/فرز/شجرة/تفاصيل | NOT VERIFIED | صورة Linux + اختبارات فرز/شجرة؛ تحقق PID/مسارات على Windows لم يحدث |
| TM-05 | إجراءات العمليات | NOT VERIFIED | كود Windows حقيقي + تأكيدات؛ تجربة كل زر على Windows لم تحدث |
| TM-06 | Rules وJob Objects مطلوب/مطبق | NOT VERIFIED | كود + query readback؛ قياس حد مطبق على برنامج تجريبي لم يحدث |
| TM-07 | حماية PID 0/4 والمحمي | NOT VERIFIED | guard مختبَر وحدةً (12 اختبار platform)؛ رفض على عملية محمية حقيقية لم يُجرَّب |
| TM-08 | Profiles الأربعة | NOT VERIFIED | seed/تفعيل مختبَر تخزينًا؛ دورة تفعيل/استعادة على Windows لم تحدث |
| TM-09 | Performance بمصادرها | NOT VERIFIED | صفحات + Unsupported صادق؛ GPU/PDH على Windows لم تُتحقق |
| TM-10 | Game HUD شفاف/click-through | NOT VERIFIED | HUD ظاهر بالتجربة Linux؛ مرور نقرات على Windows/لعبة لم يُختبر |
| TM-11 | FPS من PresentMon | BLOCKED | التقييم والدمج جاهزان (MIT)؛ يحتاج PresentMon.exe ولعبة على Windows — انظر docs/PRESENTMON-EVALUATION-AR.md |
| TM-12 | Problem Log + Ring Buffer | NOT VERIFIED | ring/تشخيص/تخزين مختبَرة وحدةً؛ حدث اصطناعي حي واسترجاع نافذتيه لم يُجرَّب |
| TM-13 | Smart Diagnosis | NOT VERIFIED | اختبارات وحدة على أحداث معروفة؛ تشخيص حي لم يُعرض |
| TM-14 | App History | NOT VERIFIED | تراكمي مختبَر تخزينًا؛ بقاء بعد إعادة تشغيل التطبيق لم يُعرض |
| TM-15 | Startup | NOT VERIFIED | كود HKCU/StartupApproved؛ تغيير واستعادة على Windows لم يحدث |
| TM-16 | Users | NOT VERIFIED | كود WTS؛ عرض على Windows حقيقي لم يحدث |
| TM-17 | Services | NOT VERIFIED | كود SCM + حماية أساسية؛ بدء/إيقاف موثق لم يحدث |
| TM-18 | Details + CSV | NOT VERIFIED | CSV مختبَر وحدةً؛ صفحة Details مستقلة بأعمدة قابلة للاختيار غير مكتملة (العمليات تحمل الجدول) |
| TM-19 | SQLite/خصوصية/تصدير | NOT VERIFIED | 14 اختبار تخزين؛ إعادة تشغيل وبقاء بيانات في التطبيق لم تُعرض |
| TM-20 | أداء التطبيق نفسه | NOT VERIFIED | RSS خمول Linux ‏27-28MB؛ CPU% وWindows وهدف <1% لم تُقاس |
| TM-21 | اختبارات التكليف | NOT VERIFIED | 62 اختبار وحدة Linux + Windows Server؛ الوظائف الـ14 و30 دقيقة لم تُنفذ |
| TM-22 | التسليم | NOT VERIFIED | مصدر + وثائق؛ exe/ZIP من CI ناجح (artifact 8,271,461 بايت)؛ لا تثبيت على جهاز عبد الله بعد |
| TM-23 | اسكلز الواجهة + مراجعة | NOT VERIFIED | inventory + صور صفحتين؛ مراجعة كل شاشة وراوي لم تكتمل |
