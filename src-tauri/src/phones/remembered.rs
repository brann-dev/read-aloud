//! What is kept of the phones between runs, in one small file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::secret::Digest;
use crate::contract::{Phone, PhoneKind};
use crate::settings::{SaveError, read_json, save_json};

/// Names a phone for as long as it may come in, and is not given to another.
pub type PhoneId = u32;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Remembered {
    /// Phones may come in, also after the next start.
    pub on: bool,
    /// Where they knocked the last time: a page that a phone has kept leads there.
    pub port: Option<u16>,
    last_id: PhoneId,
    phones: Vec<Known>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Known {
    id: PhoneId,
    kind: PhoneKind,
    paired_at: i64,
    /// The digest of the secret that the phone has, and that is nowhere on this computer.
    digest: String,
}

impl Remembered {
    /// A file that is missing or broken lets nobody in, and is off.
    pub fn read(path: &Path) -> Self {
        read_json(path)
    }

    pub fn save(&self, path: &Path) -> Result<(), SaveError> {
        save_json(path, self)
    }

    pub fn let_in(&mut self, kind: PhoneKind, paired_at: i64, secret: &str) -> PhoneId {
        self.last_id += 1;
        let digest = Digest::of(secret).written();
        self.phones.push(Known { id: self.last_id, kind, paired_at, digest });
        self.last_id
    }

    /// Which phone has this secret. All of them are looked at, whichever it is.
    pub fn whose(&self, secret: &str) -> Option<PhoneId> {
        self.phones.iter().fold(None, |found, phone| {
            let is_its = Digest::read(&phone.digest).is_some_and(|digest| digest.is_of(secret));
            if is_its { Some(phone.id) } else { found }
        })
    }

    pub fn knows(&self, id: PhoneId) -> bool {
        self.phones.iter().any(|phone| phone.id == id)
    }

    pub fn forget(&mut self, id: PhoneId) {
        self.phones.retain(|phone| phone.id != id);
    }

    /// As the window shows them: the last one first.
    pub fn list(&self) -> Vec<Phone> {
        let phone = |phone: &Known| Phone { id: phone.id, kind: phone.kind, paired_at: phone.paired_at };
        self.phones.iter().rev().map(phone).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn a_phone_is_known_by_its_secret_until_it_is_forgotten() {
        let folder = Folder::new("remembered");
        let path = folder.path().join("deeper").join("phones.json");
        let mut remembered = Remembered::read(&path);
        assert_eq!(remembered, Remembered::default());
        assert!(!remembered.on, "off until somebody turns it on");

        let first = remembered.let_in(PhoneKind::Iphone, 1, "first secret");
        let second = remembered.let_in(PhoneKind::Android, 2, "second secret");
        remembered.on = true;
        remembered.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("first secret"), "{written}");

        let mut remembered = Remembered::read(&path);
        assert!(remembered.on);
        assert_eq!(remembered.whose("first secret"), Some(first));
        assert_eq!(remembered.whose("second secret"), Some(second));
        assert_eq!((remembered.whose(""), remembered.whose("third")), (None, None));
        assert_eq!(remembered.list().iter().map(|phone| phone.id).collect::<Vec<_>>(), [second, first]);

        remembered.forget(second);
        assert_eq!(remembered.whose("second secret"), None);
        assert!(remembered.knows(first) && !remembered.knows(second));
        assert_eq!(remembered.let_in(PhoneKind::Ipad, 3, "third"), 3, "a number is not given twice");
    }

    #[test]
    fn a_broken_file_lets_nobody_in() {
        let folder = Folder::new("remembered-broken");
        let path = folder.path().join("phones.json");
        for broken in ["{ not json", r#"{"on": true, "phones": [{"id": 1}]}"#] {
            std::fs::write(&path, broken).unwrap();
            assert_eq!(Remembered::read(&path), Remembered::default());
        }
        let odd = r#"{"on": true, "phones": [{"id": 1, "kind": "ipad", "pairedAt": 1, "digest": ""}]}"#;
        std::fs::write(&path, odd).unwrap();
        assert_eq!(Remembered::read(&path).whose(""), None);
    }
}
