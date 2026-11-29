//! Importing user extensions into the `extensions/` folder: unpacked folders,
//! `.zip` archives and Chrome `.crx` packages.

use std::path::{Path, PathBuf};

/// Copies or unpacks `src` into `dir` and returns the new extension folder.
pub fn import(src: &Path, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "extension".into());
    let dest = free_name(dir, &sanitize(&stem));

    if src.is_dir() {
        if !src.join("manifest.json").is_file() {
            return Err("В папке нет manifest.json — это не распакованное расширение".into());
        }
        copy_dir(src, &dest).map_err(|e| e.to_string())?;
        return Ok(dest);
    }

    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    let zip = strip_crx(&bytes).ok_or("Повреждённый файл .crx")?;
    if !zip.starts_with(b"PK") {
        return Err("Нужен файл .crx или .zip".into());
    }
    let tmp = dir.join(".import.zip");
    std::fs::write(&tmp, zip).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let res = unzip(&tmp, &dest);
    let _ = std::fs::remove_file(&tmp);
    if let Err(e) = res {
        let _ = std::fs::remove_dir_all(&dest);
        return Err(e);
    }
    // Archives often wrap everything in one top-level folder.
    if !dest.join("manifest.json").is_file() {
        let inner = std::fs::read_dir(&dest)
            .ok()
            .and_then(|rd| rd.flatten().map(|e| e.path()).find(|p| p.join("manifest.json").is_file()));
        match inner {
            Some(inner) => {
                let staged = dest.with_extension("staged");
                std::fs::rename(&inner, &staged).map_err(|e| e.to_string())?;
                let _ = std::fs::remove_dir_all(&dest);
                std::fs::rename(&staged, &dest).map_err(|e| e.to_string())?;
            }
            None => {
                let _ = std::fs::remove_dir_all(&dest);
                return Err("В архиве нет manifest.json".into());
            }
        }
    }
    Ok(dest)
}

/// A `.crx` is a ZIP with a signed header in front (CRX2 or CRX3). Plain data passes through.
pub fn strip_crx(b: &[u8]) -> Option<&[u8]> {
    if !b.starts_with(b"Cr24") {
        return Some(b);
    }
    let u32_at = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
    let start = match u32_at(4)? {
        3 => 12 + u32_at(8)?,
        2 => 16 + u32_at(8)? + u32_at(12)?,
        _ => return None,
    };
    b.get(start..)
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '.' { c } else { '_' })
        .collect();
    let s = s.trim_start_matches(['_', '.']).to_string();
    if s.is_empty() { "extension".into() } else { s }
}

fn free_name(dir: &Path, base: &str) -> PathBuf {
    (0..1000)
        .map(|i| dir.join(if i == 0 { base.to_string() } else { format!("{base}-{i}") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(base))
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else {
            std::fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

/// Unpacks with the `tar` built into Windows 10/11 (handles ZIP).
fn unzip(zip: &Path, dest: &Path) -> Result<(), String> {
    let mut cmd = std::process::Command::new("tar");
    cmd.arg("-xf").arg(zip).arg("-C").arg(dest);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let st = cmd.status().map_err(|e| format!("tar: {e}"))?;
    if st.success() { Ok(()) } else { Err("Не удалось распаковать архив".into()) }
}

/// Deletes an extension folder, refusing anything outside `dir`.
pub fn delete(dir: &Path, folder: &str) -> Result<(), String> {
    if folder.is_empty() || folder.contains(['/', '\\']) || folder.starts_with('.') {
        return Err("Неверное имя папки".into());
    }
    let p = dir.join(folder);
    if p.is_dir() { std::fs::remove_dir_all(p).map_err(|e| e.to_string()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_crx_headers() {
        let mut crx3 = b"Cr24".to_vec();
        crx3.extend(3u32.to_le_bytes());
        crx3.extend(4u32.to_le_bytes());
        crx3.extend(b"HDR!PK\x03\x04rest");
        assert_eq!(strip_crx(&crx3).unwrap(), b"PK\x03\x04rest");

        let mut crx2 = b"Cr24".to_vec();
        crx2.extend(2u32.to_le_bytes());
        crx2.extend(2u32.to_le_bytes());
        crx2.extend(1u32.to_le_bytes());
        crx2.extend(b"kksPKzip");
        assert_eq!(strip_crx(&crx2).unwrap(), b"PKzip");

        assert_eq!(strip_crx(b"PKplain").unwrap(), b"PKplain");
        assert!(strip_crx(b"Cr24\x09\x00\x00\x00").is_none());
    }

    #[test]
    fn imports_folder_and_rejects_bad_delete() {
        let base = std::env::temp_dir().join(format!("qb-ext-{}", std::process::id()));
        let src = base.join("src/My Ext");
        std::fs::create_dir_all(src.join("js")).unwrap();
        std::fs::write(src.join("manifest.json"), "{}").unwrap();
        std::fs::write(src.join("js/a.js"), "1").unwrap();
        let dir = base.join("extensions");
        let a = import(&src, &dir).unwrap();
        let b = import(&src, &dir).unwrap();
        assert_eq!(a.file_name().unwrap(), "My_Ext");
        assert_eq!(b.file_name().unwrap(), "My_Ext-1");
        assert!(a.join("js/a.js").is_file());
        assert!(delete(&dir, "../src").is_err());
        delete(&dir, "My_Ext").unwrap();
        assert!(!a.exists());
        let _ = std::fs::remove_dir_all(base);
    }
}
