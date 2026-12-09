use crate::models::ZipItem;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

static PROFILE_LOCK: Mutex<()> = Mutex::new(());

pub fn profile_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".outlook_email_automator")
}

pub fn profile_file() -> PathBuf {
    profile_dir().join("profile.json")
}

pub fn load_profile() -> String {
    let _guard = PROFILE_LOCK.lock();
    let path = profile_file();
    fs::read_to_string(path).unwrap_or_default()
}

pub fn save_profile(json_str: &str) -> Result<(), String> {
    let _guard = PROFILE_LOCK.lock();
    let dir = profile_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = profile_file();
    let tmp = dir.join("profile.tmp");
    fs::write(&tmp, json_str.as_bytes()).map_err(|e| e.to_string())?;
    if target.exists() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn save_text_file(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content.as_bytes()).map_err(|e| e.to_string())
}

pub fn save_batch_zip(path: &Path, items: &[ZipItem]) -> Result<usize, String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    let mut zw = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut used_names: HashSet<String> = HashSet::new();
    let mut written = 0usize;

    for item in items {
        let trimmed = item
            .name
            .trim()
            .replace(['/', '\\', ':'], "_")
            .trim_start_matches('.')
            .to_string();
        let raw_name = if trimmed.is_empty() {
            "email.eml".to_string()
        } else {
            trimmed
        };

        let final_name = if !used_names.contains(&raw_name) {
            raw_name
        } else {
            let p = Path::new(&raw_name);
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("email");
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("eml");
            let mut idx = 2usize;
            loop {
                let candidate = format!("{stem}_{idx}.{ext}");
                if !used_names.contains(&candidate) {
                    break candidate;
                }
                idx += 1;
            }
        };

        used_names.insert(final_name.clone());
        zw.start_file(&final_name, opts).map_err(|e| e.to_string())?;
        zw.write_all(item.content.as_bytes())
            .map_err(|e| e.to_string())?;
        written += 1;
    }

    zw.finish().map_err(|e| e.to_string())?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use zip::ZipArchive;

    #[test]
    fn batch_zip_deduplicates_and_sanitizes_filenames() {
        let tmp = std::env::temp_dir().join("oea_test_batch_zip.zip");
        let items = vec![
            ZipItem {
                name: "a/b.eml".to_string(),
                content: "first".to_string(),
            },
            ZipItem {
                name: "a/b.eml".to_string(),
                content: "second".to_string(),
            },
            ZipItem {
                name: "   ".to_string(),
                content: "blank".to_string(),
            },
        ];

        let count = save_batch_zip(&tmp, &items).expect("zip should write");
        assert_eq!(count, 3);

        let f = File::open(&tmp).expect("open written zip");
        let mut archive = ZipArchive::new(f).expect("read zip archive");
        assert_eq!(archive.len(), 3);

        let mut names = Vec::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).expect("zip entry");
            let mut body = String::new();
            entry.read_to_string(&mut body).expect("read body");
            names.push((entry.name().to_string(), body));
        }

        assert!(names.contains(&("a_b.eml".to_string(), "first".to_string())));
        assert!(names.contains(&("a_b_2.eml".to_string(), "second".to_string())));
        assert!(names.contains(&("email.eml".to_string(), "blank".to_string())));

        let _ = fs::remove_file(&tmp);
    }
}
