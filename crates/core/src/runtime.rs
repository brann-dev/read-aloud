//! ONNX Runtime, loaded from the library file that ships with the app.
//!
//! The library is Microsoft's own build, opened at run time. The builds that the `ort`
//! crate can link in by itself need Windows 11 or a Linux from 2024 on, which would leave
//! out the computers this app is for.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use ort::environment::Environment;

/// The version of ONNX Runtime the app ships and is tested with.
pub const ONNX_RUNTIME_VERSION: &str = "1.32.0";

/// Why ONNX Runtime could not be started.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("the ONNX Runtime library is not at {0}")]
    Missing(PathBuf),
    #[error("the ONNX Runtime library at {path} could not be loaded: {reason}")]
    Load { path: PathBuf, reason: String },
    #[error("ONNX Runtime did not start: {0}")]
    Start(String),
    #[error("ONNX Runtime was already loaded from {loaded}, and cannot also be loaded from {asked}")]
    AlreadyLoaded { loaded: PathBuf, asked: PathBuf },
}

/// A started ONNX Runtime. There is one for the whole program.
#[derive(Debug)]
pub struct OnnxRuntime {
    environment: Environment,
    library: PathBuf,
    speaking: Mutex<()>,
}

static RUNTIME: OnceLock<Result<OnnxRuntime, String>> = OnceLock::new();

impl OnnxRuntime {
    /// Loads the library and starts the runtime, or returns the one already started.
    /// A second call must name the same file: a program can hold only one.
    pub fn load(library: &Path) -> Result<&'static Self, RuntimeError> {
        if !library.is_file() {
            return Err(RuntimeError::Missing(library.to_path_buf()));
        }
        let started = RUNTIME.get_or_init(|| start(library).map_err(|error| error.to_string()));
        match started {
            Ok(runtime) if same_file(&runtime.library, library) => Ok(runtime),
            Ok(runtime) => Err(RuntimeError::AlreadyLoaded {
                loaded: runtime.library.clone(),
                asked: library.to_path_buf(),
            }),
            Err(reason) => Err(RuntimeError::Start(reason.clone())),
        }
    }

    /// The name the library file has on this operating system.
    pub fn library_file_name() -> &'static str {
        if cfg!(target_os = "windows") {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        }
    }

    pub(crate) fn environment(&self) -> &Environment {
        &self.environment
    }

    /// Held by an engine for as long as it speaks a sentence. There can be two, one for what is
    /// listened to and another for what is saved: both at once would share the same threads, and
    /// the one that somebody waits for would take twice as long.
    pub(crate) fn turn(&self) -> MutexGuard<'_, ()> {
        self.speaking.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn start(library: &Path) -> Result<OnnxRuntime, RuntimeError> {
    let builder = ort::init_from(library)
        .map_err(|error| RuntimeError::Load { path: library.to_path_buf(), reason: error.to_string() })?;
    let environment =
        builder.with_name("read-aloud").build().map_err(|error| RuntimeError::Start(error.to_string()))?;
    Ok(OnnxRuntime { environment, library: library.to_path_buf(), speaking: Mutex::new(()) })
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_library_is_named() {
        let path = Path::new("/nowhere/libonnxruntime.so");
        match OnnxRuntime::load(path) {
            Err(RuntimeError::Missing(named)) => assert_eq!(named, path),
            other => panic!("expected Missing, got {other:?}"),
        }
    }
}
