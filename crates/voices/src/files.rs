//! The voice files: which there are, and where they are fetched from.
//!
//! They were made for audio.cpp by its own makers, out of the originals and with 8 bits for most numbers.
//! Each is named by the version of its repository, and a file under a name and a version does not change
//! there. Should they go away one day, the first two are small enough to lie with a release of the app; the
//! third is over the 2 GiB that GitHub takes.

use readaloud_core::models::Asset;

use crate::EngineKind;

/// A voice file that can be fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownFile {
    pub engine: EngineKind,
    pub asset: Asset,
    /// Memory that is needed on the card, for the voice file and the work, in the MB that a [`Card`] tells
    /// (1,048,576 bytes): the most that was seen over some ten minutes of speech, and a little more.
    ///
    /// [`Card`]: crate::Card
    pub card_mb: u64,
}

/// Ming 3.0 TTS 0.5B by inclusionAI (MIT).
pub fn ming() -> KnownFile {
    known(
        EngineKind::Ming,
        "Ming-3.0-TTS-0.5B-GGUF/resolve/2eb8d37c7f10672e69c8aa33091baa04c461b66c",
        "ming-3.0-tts-0.5b-q8_0.gguf",
        "fcf2aa25e8e9cf2065a936e506581735c64d6255fb7869f09fbb61a2dde09aa1",
        1_742_280_896,
        2_200,
    )
}

/// Qwen3-TTS 0.6B Base by Alibaba's Qwen team (Apache-2.0).
pub fn qwen_small() -> KnownFile {
    known(
        EngineKind::Qwen,
        "audio.cpp-gguf/resolve/0dc9c9307387635eb7731ae879671026c6994824/Qwen3-TTS-12Hz-0.6B-Base-GGUF",
        "qwen3-tts-12hz-0.6b-base-q8_0.gguf",
        "c7d0e6c9485a25ae1f6a4c0796f0023230a0051c44cbd2bd05d73770f2cce637",
        1_991_217_728,
        3_600,
    )
}

/// Qwen3-TTS 1.7B Base by Alibaba's Qwen team (Apache-2.0).
pub fn qwen_large() -> KnownFile {
    known(
        EngineKind::Qwen,
        "audio.cpp-gguf/resolve/0dc9c9307387635eb7731ae879671026c6994824/Qwen3-TTS-12Hz-1.7B-Base-GGUF",
        "qwen3-tts-12hz-1.7b-base-q8_0_v2.gguf",
        "92641a8022d521efd79a5db45e952589b3f2b781680f9abfcf26f075d37b86c6",
        2_695_186_240,
        4_500,
    )
}

fn known(engine: EngineKind, place: &str, file: &str, sha256: &str, bytes: u64, card_mb: u64) -> KnownFile {
    let url = format!("https://huggingface.co/audio-cpp/{place}/{file}");
    KnownFile { engine, asset: Asset { file: file.into(), url, sha256: sha256.into(), bytes }, card_mb }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_named_by_a_version_that_stays() {
        for KnownFile { asset, card_mb, .. } in [ming(), qwen_small(), qwen_large()] {
            let version = asset.url.split("/resolve/").nth(1).and_then(|rest| rest.split('/').next());
            assert!(version.is_some_and(|version| version.len() == 40), "{}", asset.url);
            assert!(asset.url.ends_with(&format!("/{}", asset.file)));
            assert_eq!(asset.sha256.len(), 64, "{}", asset.file);
            assert!(!asset.file.contains('/'), "the helper opens files of its folder only");
            assert!(card_mb << 20 > asset.bytes, "{} has to fit on the card", asset.file);
        }
    }
}
