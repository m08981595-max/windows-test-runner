// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قراءة ملفات DAT — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/dat_file_util.h`
//!   + `components/brave_component_updater/browser/dat_file_util.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على فروع الأصل كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::PathExists` و`base::ReadFileToBytes` و
//!   `base::ReadFileToString` (Chromium) ممثلة بـ`std::fs` بنفس
//!   الفروع: ملف غائب أو قراءة فاشلة ترجع فارغًا، بلا خطأ
//!   للمستدعي كما في الأصل.
//! - `LOG(ERROR)` و`TRACE_EVENT_BEGIN/END` (فئة `brave.adblock`)
//!   لم تُترجم (لا طبقة logging/tracing بعد)؛ السلوك المرئي
//!   للمستدعي نفسه. (UPD-04)
//! - `base::ReadFileToString` يقرأ بايتات خام في `std::string`؛
//!   هنا [`get_dat_file_as_string`] يرجع `String`، فملف بترميز
//!   غير UTF-8 صالح يرجع فارغًا بدل بايتاته الخام. ملفات DAT في
//!   الاستعمال الفعلي نصية/ثنائية تُقرأ بالبايتات عادة؛ الفرق
//!   موثق عيبًا لا مخفي. (UPD-08)

use std::path::Path;

/// مقابل `brave_component_updater::DATFileDataBuffer`
/// (`std::vector<unsigned char>` في الأصل).
pub type DatFileDataBuffer = Vec<u8>;

/// مقابل `GetDATFileData` الداخلي في الأصل: يملأ `buffer` إن وُجد
/// الملف وقُرئ، وإلا يتركه كما هو (فارغًا عند المستدعي).
fn get_dat_file_data(file_path: &Path, buffer: &mut DatFileDataBuffer) {
    if !file_path.exists() {
        // LOG(ERROR) << "GetDATFileData: the dat file is not found."
        // في الأصل (UPD-04).
        return;
    }

    match std::fs::read(file_path) {
        Ok(bytes) => *buffer = bytes,
        Err(_) => {
            // LOG(ERROR) << "GetDATFileData: cannot read dat file"
            // في الأصل (UPD-04).
        }
    }
}

/// مقابل `ReadDATFileData` في الأصل.
pub fn read_dat_file_data(dat_file_path: &Path) -> DatFileDataBuffer {
    // TRACE_EVENT_BEGIN/END("brave.adblock", "ReadDATFileData")
    // في الأصل (UPD-04).
    let mut buffer = DatFileDataBuffer::new();
    get_dat_file_data(dat_file_path, &mut buffer);
    buffer
}

/// مقابل `GetDATFileAsString` في الأصل: محتوى الملف نصًا، وفارغ
/// عند فشل القراءة أو فراغ الملف (الأصل يسجل خطأ في الحالتين
/// ويرجع المحتوى كما هو).
pub fn get_dat_file_as_string(file_path: &Path) -> String {
    // TRACE_EVENT_BEGIN/END("brave.adblock", "GetDATFileAsString")
    // في الأصل (UPD-04).
    let contents = std::fs::read_to_string(file_path).unwrap_or_default();
    if contents.is_empty() {
        // LOG(ERROR) << "GetDATFileAsString: cannot read dat file"
        // في الأصل، عند الفشل والفراغ معًا (UPD-04).
    }
    contents
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dat_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "onyx-rust-updater-dat-{}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn missing_file_returns_empty() {
        let path = temp_dat_path("missing.dat");
        let _ = std::fs::remove_file(&path);
        assert!(read_dat_file_data(&path).is_empty());
        assert_eq!(get_dat_file_as_string(&path), "");
    }

    #[test]
    fn reads_bytes_and_string() {
        let path = temp_dat_path("present.dat");
        std::fs::write(&path, b"dat-contents").unwrap();
        assert_eq!(read_dat_file_data(&path), b"dat-contents".to_vec());
        assert_eq!(get_dat_file_as_string(&path), "dat-contents");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn empty_file_returns_empty() {
        let path = temp_dat_path("empty.dat");
        std::fs::write(&path, b"").unwrap();
        assert!(read_dat_file_data(&path).is_empty());
        assert_eq!(get_dat_file_as_string(&path), "");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn directory_path_returns_empty() {
        // PathExists صحيح لمجلد، والقراءة تفشل: فارغ كما في فرع
        // الأصل الثاني.
        let path = std::env::temp_dir();
        assert!(read_dat_file_data(&path).is_empty());
        assert_eq!(get_dat_file_as_string(&path), "");
    }
}
