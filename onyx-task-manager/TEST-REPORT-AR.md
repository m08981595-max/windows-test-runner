# تقرير الاختبارات — ONYX Task Manager 0.1.0 (2026-12-27)

## بيئات الإثبات (منفصلة ولا تُخلط)
1. InstaBox Linux (Xvfb) — منطق وواجهة وقياسات Linux.
2. GitHub windows-latest = Windows Server 2025 — بناء واختبار Windows،
   **ليس Windows 11 وليس جهاز عبد الله**.
3. جهاز عبد الله — لم يُثبَّت ولم يُختبر بعد (يحتاج موافقته).

## نتائج فعلية
- تجربة واجهة Slint 1.19.1: تشكيل عربي وبيدي سليم، قائمة 500 صف، HUD شفاف
  always-on-top ظاهر. RSS: عارض femtovg ‏197MB مقابل برمجي 23.5MB ← اخترنا البرمجي.
  الصور: docs/evidence/spike-slint-*.png
- `cargo test --workspace` على Linux: EXIT=0 — ‏62 ناجح / 0 فاشل
  (core 16, hud 19, metrics 1, platform 12, store 14).
- `cargo check --workspace --target x86_64-pc-windows-gnu`: EXIT=0 بعد إصلاح
  توقيعات windows crate 0.62 (18 خطأ أول مرة، موثقة في سجل العمل).
- بناء Linux release: ‏21,579,432 بايت؛ RSS خمول ~27-28MB على 5 صفحات.
- صور تطبيق ببيانات حقيقية (Linux): docs/evidence/app-overview-ar.png
  وapp-processes-ar.png — شريط جانبي يمينًا (مرآة RTL صريحة)، GPU «غير متاح»
  بسببها على Linux.
- GitHub Actions run 52034359522 (commit 4a683fbd) على Windows Server 2025:
  **success كامل** — cargo test، بناء release، fmt --check، clippy،
  حزمة Portable ZIP ورفع artifact ‏`onyx-task-manager-windows` بحجم
  8,271,461 بايت (id 17945849535، احتفاظ 14 يومًا).
  الرابط: https://github.com/m08981595-max/windows-test-runner/actions/runs/52034359522

## لم يُختبر بعد (صريح)
مقارنة Windows Task Manager، كل زر على Windows، حد Job Object بقياس،
رفض عملية محمية حقيقية، PresentMon داخل لعبة DX11/DX12، مرور نقرات HUD،
حدث مشكلة حي بنافذتيه، 30 دقيقة ثبات، DPI/scaling، جهاز عبد الله كله.
التفصيل: docs/REQUIREMENTS-AR.md (510 بنود فرعية بحالاتها).
