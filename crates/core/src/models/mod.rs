//! The files a voice needs, and getting them onto this computer.
//!
//! Every file is named here with the address of one exact version of it, its size and
//! its SHA-256. A download carries on from where it stopped, and a file only gets its
//! real name once all of it is there and the SHA-256 is right.

mod fetch;

use std::path::{Path, PathBuf};

pub use fetch::{FetchError, Go, fetch, fetch_all};
use fetch::{part_path, sha256_of};

/// One file to download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Where it is kept, relative to the folder the files go into.
    pub file: String,
    pub url: String,
    /// In hexadecimal, lower case.
    pub sha256: String,
    pub bytes: u64,
}

impl Asset {
    /// Where this file is kept under `root`.
    pub fn path(&self, root: &Path) -> PathBuf {
        self.file.split('/').fold(root.to_path_buf(), |path, part| path.join(part))
    }

    /// True when a file of the right size is in place. The SHA-256 was checked when it
    /// was downloaded; this is the quick look made at every start.
    pub fn is_present(&self, root: &Path) -> bool {
        std::fs::metadata(self.path(root)).is_ok_and(|found| found.is_file() && found.len() == self.bytes)
    }

    /// How much of it is here: all of it, or what a download that was broken off has left.
    pub fn arrived(&self, root: &Path) -> u64 {
        if self.is_present(root) {
            return self.bytes;
        }
        std::fs::metadata(part_path(&self.path(root))).map_or(0, |part| part.len().min(self.bytes))
    }
}

/// Of `assets`, those that are not in place under `root`.
pub fn missing<'a>(assets: &'a [Asset], root: &Path) -> Vec<&'a Asset> {
    assets.iter().filter(|asset| !asset.is_present(root)).collect()
}

/// Removes those of the files that are here and are not what they should be, and says whether there
/// were any. For when one of them cannot be opened, which can have other reasons, such as too little
/// memory: a file that is right is not to be downloaded once more for that.
pub fn throw_away_damaged(assets: &[Asset], root: &Path) -> bool {
    let is_damaged = |asset: &&Asset| {
        asset.is_present(root) && !sha256_of(&asset.path(root)).is_ok_and(|found| found == asset.sha256)
    };
    let thrown = |asset: &&Asset| std::fs::remove_file(asset.path(root)).is_ok();
    assets.iter().filter(is_damaged).filter(thrown).count() > 0
}

/// Gives back the room that these files take, with what there is of those that are not whole.
pub fn remove(assets: &[Asset], root: &Path) -> std::io::Result<()> {
    for asset in assets {
        let place = asset.path(root);
        for path in [part_path(&place), place] {
            match std::fs::remove_file(path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
    }
    Ok(())
}

const KOKORO_REPOSITORY: &str = "https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX-timestamped/resolve/dd4401a9add81ac692d20e240d22ec9dda82cc29";

/// The folder, under the files' root, that [`kokoro`]'s files go into.
pub const KOKORO_FOLDER: &str = "kokoro-82m-v1.0";
/// The model files' names in that folder: the 8-bit one, and the one with all of its 32 bits.
pub const KOKORO_MODEL: &str = "model_quantized.onnx";
pub const KOKORO_FULL_MODEL: &str = "model.onnx";

const KOKORO_VOICES: &[(&str, &str)] = &[
    ("af_heart", "d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b"),
    ("bf_emma", "669fe0647f9dd04fcab92f1439a40eeb4c8b4ab1f82e4996fe3d918ce4a63b73"),
    ("am_michael", "1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1"),
    ("af_bella", "f69d836209b78eb8c66e75e3cda491e26ea838a3674257e9d4e5703cbaf55c8b"),
    ("bm_george", "c4b235a4c1f2cd3b939fed08b899ce9385638b763f7b73a59616c4fc9bd6c9bc"),
    ("af_nicole", "cd2191ab31b914ed7b318416b0e4440fdf392ddad9106a060819aa600a64f59a"),
    ("am_fenrir", "c27989f741f7ee34d273a39d8a595cc0837d35f5ced9a29b7cc162614616df43"),
    ("bf_isabella", "3754352c4aaa46d17f27654ab7518d65b62ad6163a0f55a5f4330c2da2c4e94f"),
    ("am_puck", "fcf73c989033e9233e0b98713eca600c8c74dcc1614b37009d5450ff4a2274a0"),
    ("bm_fable", "f889083196807b4adb15e9204252165f503b8d33d3982e681c52443c49d798f1"),
    ("af_sarah", "4409fbc125afabacc615d94db5398d847006a737b0247d6892b7a9a0007a2f0a"),
    ("bm_lewis", "b8f671cef828c30e66fdf0b0756a76bba58f6bb3398cbbf27058642acbcedb97"),
];

/// Kokoro-82M v1.0 with its durations output, 8-bit weights, and twelve English voices:
/// 98.6 MB in all. Apache-2.0.
pub fn kokoro() -> Vec<Asset> {
    let sha256 = "c0c02b3299fd97c34ea92a98e6d41eaa1a739c8f77bf685aac34bd7b34c1132c";
    let mut assets = vec![kokoro_model(KOKORO_MODEL, sha256, 92_361_055)];
    assets.extend(KOKORO_VOICES.iter().map(|(voice, sha256)| Asset {
        file: format!("{KOKORO_FOLDER}/voices/{voice}.bin"),
        url: format!("{KOKORO_REPOSITORY}/voices/{voice}.bin"),
        sha256: (*sha256).to_string(),
        bytes: 522_240,
    }));
    assets
}

/// The same with weights of 32 bits, as it was trained: 326 MB. It has no voices with it, being for
/// those that [`kokoro`] brings. Apache-2.0.
pub fn kokoro_full() -> Vec<Asset> {
    let sha256 = "651ea8291843a92276a4a003581a215cb07d15e47dde6fcfb1b768f9a1682054";
    vec![kokoro_model(KOKORO_FULL_MODEL, sha256, 325_532_171)]
}

fn kokoro_model(name: &str, sha256: &str, bytes: u64) -> Asset {
    Asset {
        file: format!("{KOKORO_FOLDER}/{name}"),
        url: format!("{KOKORO_REPOSITORY}/onnx/{name}"),
        sha256: sha256.to_string(),
        bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::kokoro::catalogue;

    #[test]
    fn every_voice_in_the_catalogue_is_downloaded_and_nothing_else() {
        let downloaded: Vec<String> = kokoro()
            .iter()
            .filter_map(|asset| {
                asset.file.strip_prefix(&format!("{KOKORO_FOLDER}/voices/")).map(str::to_string)
            })
            .collect();
        let offered: Vec<String> = catalogue().map(|voice| format!("{}.bin", voice.id)).collect();
        assert_eq!(downloaded, offered);
    }

    #[test]
    fn every_asset_is_pinned() {
        for asset in kokoro().into_iter().chain(kokoro_full()) {
            assert!(asset.url.starts_with("https://"), "{}", asset.url);
            assert!(
                asset.url.contains("/resolve/dd4401a9add81ac692d20e240d22ec9dda82cc29/"),
                "{}",
                asset.url
            );
            assert_eq!(asset.sha256.len(), 64, "{}", asset.file);
            assert!(asset.sha256.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
            assert!(asset.bytes > 0);
        }
    }

    #[test]
    fn a_file_of_another_size_is_not_present() {
        let root = std::env::temp_dir().join(format!("readaloud-present-{}", std::process::id()));
        let asset = Asset { file: "a/b.bin".into(), url: String::new(), sha256: String::new(), bytes: 3 };
        assert!(!asset.is_present(&root));
        std::fs::create_dir_all(root.join("a")).expect("a folder in the temporary folder");
        std::fs::write(asset.path(&root), b"12").expect("a file");
        assert!(!asset.is_present(&root));
        std::fs::write(asset.path(&root), b"123").expect("a file");
        assert!(asset.is_present(&root));
        assert!(missing(std::slice::from_ref(&asset), &root).is_empty());
        std::fs::remove_dir_all(&root).expect("removing the test folder");
    }

    #[test]
    fn of_files_that_are_here_only_the_damaged_ones_are_thrown_away() {
        let root = std::env::temp_dir().join(format!("readaloud-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("a folder in the temporary folder");
        // The SHA-256 of "abc", from the standard's own example.
        let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_string();
        let asset = |file: &str| Asset {
            file: file.to_string(),
            url: String::new(),
            sha256: sha256.clone(),
            bytes: 3,
        };
        let assets = ["right.bin", "wrong.bin", "none.bin"].map(asset);
        std::fs::write(assets[0].path(&root), b"abc").expect("a file");
        assert!(!throw_away_damaged(&assets, &root));
        std::fs::write(assets[1].path(&root), b"abd").expect("a file");
        assert!(throw_away_damaged(&assets, &root));
        assert_eq!(assets.each_ref().map(|asset| asset.is_present(&root)), [true, false, false]);
        std::fs::remove_dir_all(&root).expect("removing the test folder");
    }

    #[test]
    fn what_was_broken_off_counts_as_far_as_it_came_and_goes_with_the_rest() {
        let root = std::env::temp_dir().join(format!("readaloud-remove-{}", std::process::id()));
        let asset = |file: &str| Asset {
            file: file.to_string(),
            url: String::new(),
            sha256: String::new(),
            bytes: 3,
        };
        let (whole, begun, other) = (asset("a/whole.bin"), asset("a/begun.bin"), asset("a/other.bin"));
        std::fs::create_dir_all(root.join("a")).expect("a folder in the temporary folder");
        std::fs::write(whole.path(&root), b"123").expect("a file");
        std::fs::write(root.join("a/begun.bin.part"), b"12").expect("a file");
        std::fs::write(other.path(&root), b"123").expect("a file");
        assert_eq!([&whole, &begun, &asset("a/none.bin")].map(|asset| asset.arrived(&root)), [3, 2, 0]);

        let both = [whole, begun];
        remove(&both, &root).expect("they can be removed");
        assert_eq!(both.map(|asset| asset.arrived(&root)), [0, 0]);
        assert_eq!(std::fs::read_dir(root.join("a")).expect("the folder").count(), 1, "the other stays");
        std::fs::remove_dir_all(&root).expect("removing the test folder");
        remove(&[other], &root).expect("what is not there is as good as removed");
    }
}
