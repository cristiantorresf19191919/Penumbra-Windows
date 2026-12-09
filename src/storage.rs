use crate::model::Settings;
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn directory() -> PathBuf {
    directories::ProjectDirs::from("com", "CristianScript", "Penumbra")
        .map(|d| d.config_dir().to_owned())
        .unwrap_or_else(|| PathBuf::from("penumbra-data"))
}
pub fn load(path: &Path) -> Result<Settings, String> {
    if !path.exists() {
        return Ok(Settings::default());
    }
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let mut settings: Settings = serde_json::from_slice(&data)
        .map_err(|e| format!("Settings could not be read; original file retained: {e}"))?;
    if settings.schema > 1 {
        return Err("Settings are from a newer version. Update Penumbra first.".into());
    }
    settings.sanitize();
    Ok(settings)
}
pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut safe = settings.clone();
    safe.sanitize();
    let bytes = serde_json::to_vec_pretty(&safe).map_err(|e| e.to_string())?;
    let temp = path.with_extension("tmp");
    fs::write(&temp, bytes).map_err(|e| e.to_string())?;
    if path.exists() {
        fs::copy(path, path.with_extension("backup.json")).map_err(|e| e.to_string())?;
    }
    // Windows rename cannot replace an existing file. ReplaceFileW preserves atomicity.
    #[cfg(windows)]
    {
        super::platform::atomic_replace(&temp, path)?;
    }
    #[cfg(not(windows))]
    {
        fs::rename(&temp, path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
