//! What the app remembers between runs besides the library. One small file.

use std::path::{Path, PathBuf};

use readaloud_core::levels::STANDARD;
use readaloud_core::speech::Speed;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub voice: String,
    #[serde(deserialize_with = "speed_or_normal")]
    pub speed: Speed,
    /// Where a document was last saved as files. `None` until a folder was chosen.
    pub save_folder: Option<PathBuf>,
    /// The level of voice quality that was chosen, by its id.
    pub quality: String,
}

/// A speed this version does not have must not take the voice down with it.
fn speed_or_normal<'de, D: Deserializer<'de>>(from: D) -> Result<Speed, D::Error> {
    Ok(Speed::try_from(f64::deserialize(from)?).unwrap_or_default())
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            voice: "af_heart".to_string(),
            speed: Speed::NORMAL,
            save_folder: None,
            quality: STANDARD.to_string(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the settings could not be saved to {path}: {source}")]
pub struct SaveError {
    path: PathBuf,
    source: std::io::Error,
}

impl Settings {
    pub fn read(path: &Path) -> Self {
        read_json(path)
    }

    pub fn save(&self, path: &Path) -> Result<(), SaveError> {
        save_json(path, self)
    }
}

/// A file that is missing or cannot be read as what it should be gives the defaults: the app
/// must start either way.
pub fn read_json<T: Default + DeserializeOwned>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Written whole to a second file that then takes the first one's place, so that a crash in
/// the middle leaves what was there before.
pub fn save_json(path: &Path, value: &impl Serialize) -> Result<(), SaveError> {
    let failed = |source| SaveError { path: path.to_path_buf(), source };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|error| failed(error.into()))?;
    let beside = path.with_extension("json.new");
    std::fs::write(&beside, text).map_err(failed)?;
    std::fs::rename(&beside, path).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn what_is_saved_is_read_back() {
        let folder = Folder::new("settings-round");
        let path = folder.path().join("deeper").join("settings.json");
        let settings = Settings {
            voice: "bf_emma".to_string(),
            speed: Speed::try_from(1.2).unwrap(),
            save_folder: Some(folder.path().to_path_buf()),
            quality: "better".to_string(),
        };
        settings.save(&path).expect("saved");
        assert_eq!(Settings::read(&path), settings);
    }

    #[test]
    fn a_missing_or_broken_file_gives_the_defaults() {
        let folder = Folder::new("settings-broken");
        let path = folder.path().join("deeper").join("settings.json");
        assert_eq!(Settings::read(&path), Settings::default());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::read(&path), Settings::default());
        std::fs::write(&path, "{}").unwrap();
        assert_eq!(Settings::read(&path), Settings::default());
        std::fs::write(&path, r#"{"voice": "bf_emma"}"#).unwrap();
        assert_eq!(Settings::read(&path).voice, "bf_emma", "a file from before there were speeds");
        std::fs::write(&path, r#"{"voice": "bf_emma", "speed": 4}"#).unwrap();
        let read = Settings::read(&path);
        assert_eq!((read.voice.as_str(), read.speed), ("bf_emma", Speed::NORMAL));
    }
}
