# البناء من المصدر

## المتطلبات
- Rust stable (https://rustup.rs) — على Windows: MSVC أو GNU toolchain.
- لا حاجة لـ Windows SDK منفصل؛ crate `windows` يربط مكتبات النظام.

## Windows
```powershell
.\build-windows.ps1
```
أو يدويًا:
```powershell
cargo test --workspace
cargo build --release -p otm-app
.\target\release\onyx-task-manager.exe
```

## Linux (للتطوير والاختبار فقط — طبقة Windows ترجع «requires Windows»)
```bash
cargo test --workspace
cargo run --release -p otm-app
```

## ملاحظات
- الواجهة Slint بالعارض البرمجي (renderer-software): خفيفة ولا تعتمد على تعريف GPU.
- خط Noto Kufi Arabic مضمّن (SIL OFL 1.1، انظر assets/FONT-LICENSE.txt).
- PresentMon اختياري بجانب الـexe لقياس FPS (MIT، Intel) — لا يُبنى من المصدر هنا.
