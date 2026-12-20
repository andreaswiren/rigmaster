use std::path::PathBuf;

/// Returns `%APPDATA%\Rigmaster`, creating it if necessary.
pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Rigmaster");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Returns all candidate Windows Documents directories (including OneDrive-redirected
/// `Dokument`/`Documents` via SHGetKnownFolderPath + fallback `%USERPROFILE%\Documents`).
pub fn documents_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    #[cfg(windows)]
    {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
        unsafe {
            if let Ok(pwstr) = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None) {
                if let Ok(s) = pwstr.to_string() {
                    let p = PathBuf::from(s);
                    if p.exists() {
                        dirs.push(p);
                    }
                }
                CoTaskMemFree(Some(pwstr.0 as *const _));
            }
        }
    }

    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for sub in ["Documents", "OneDrive\\Documents", "OneDrive\\Dokument"] {
            let p = profile.join(sub);
            if p.exists() && !dirs.iter().any(|d| d.eq_ignore_ascii_case(&p)) {
                dirs.push(p);
            }
        }
    }

    dirs
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &PathBuf) -> bool;
}
impl PathEqIgnoreCase for PathBuf {
    fn eq_ignore_ascii_case(&self, other: &PathBuf) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

/// Searches all Documents directories for the first existing relative path.
pub fn find_in_documents(rel: &str) -> Option<PathBuf> {
    for doc in documents_dirs() {
        let cand = doc.join(rel);
        if cand.exists() {
            return Some(cand);
        }
    }
    None
}

/// Returns the user's primary Windows Documents directory (respecting OneDrive Documents
/// redirection via `FOLDERID_Documents`, falling back to `%USERPROFILE%\Documents`).
pub fn primary_documents_dir() -> PathBuf {
    if let Some(first) = documents_dirs().into_iter().next() {
        return first;
    }
    std::env::var_os("USERPROFILE")
        .map(|u| PathBuf::from(u).join("Documents"))
        .unwrap_or_else(|| PathBuf::from("Documents"))
}

/// Returns `<Documents>\RigMaster` for daily & per-change full Rigmaster configuration snapshots,
/// creating it if necessary.
pub fn rigmaster_documents_dir() -> PathBuf {
    let dir = primary_documents_dir().join("RigMaster");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
