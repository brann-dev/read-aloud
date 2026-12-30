//! `read-aloud-voices`: speaks for the app, which starts it and talks to it over its standard input and
//! output ([`readaloud_helper::protocol`]). It is of no use to a person.
//!
//! ```text
//! read-aloud-voices --library FOLDER --voices FOLDER
//! read-aloud-voices --version
//! ```

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use readaloud_helper::engine;
use readaloud_helper::serve::serve;

struct Folders {
    library: PathBuf,
    voices: PathBuf,
}

fn folders(mut words: impl Iterator<Item = std::ffi::OsString>) -> Option<Folders> {
    let (mut library, mut voices) = (None, None);
    while let Some(word) = words.next() {
        match word.to_str()? {
            "--library" => library = words.next().map(PathBuf::from),
            "--voices" => voices = words.next().map(PathBuf::from),
            _ => return None,
        }
    }
    Some(Folders { library: library?, voices: voices? })
}

fn main() -> ExitCode {
    let mut words = std::env::args_os().skip(1);
    if words.len() == 1 && words.next().is_some_and(|word| word == "--version") {
        println!("read-aloud-voices {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let Some(folders) = folders(std::env::args_os().skip(1)) else {
        eprintln!(
            "read-aloud-voices is a part of Read Aloud, which starts it: --library FOLDER --voices FOLDER"
        );
        return ExitCode::from(2);
    };
    // Taken before the library is loaded, and with it whatever prints: from then on standard output is
    // another name for standard error, and only this is the way to the app.
    let told = match private_output() {
        Ok(told) => told,
        Err(error) => {
            eprintln!("read-aloud-voices has no output: {error}");
            return ExitCode::FAILURE;
        }
    };
    let speaks = engine::real(&folders.library);
    if let Some(Err(error)) = &speaks {
        eprintln!("the voice library in {}: {error}", folders.library.display());
    }
    let name = matches!(speaks, Some(Ok(_))).then_some(engine::NAME);
    let served = serve(std::io::stdin(), told, name, speaks, &folders.voices, |how| {
        if let Err(error) = &how {
            eprintln!("the app says what cannot be understood: {error}");
        }
        engine::leave(if how.is_ok() { 0 } else { 1 })
    });
    if let Err(error) = served {
        eprintln!("the app hears nothing any more: {error}");
    }
    engine::leave(1)
}

/// A handle of its own to what is standard output now.
fn private_output() -> std::io::Result<std::fs::File> {
    #[cfg(unix)]
    let handle = std::os::fd::AsFd::as_fd(&std::io::stdout()).try_clone_to_owned()?;
    #[cfg(windows)]
    let handle = std::os::windows::io::AsHandle::as_handle(&std::io::stdout()).try_clone_to_owned()?;
    Ok(std::fs::File::from(handle))
}
