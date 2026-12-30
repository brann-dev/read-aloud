//! Showing what was made in the system's own file window, marked in the folder it is in: from
//! there a person copies it to a phone or a stick.
//!
//! Each system is asked in its own way, with what is on it already.

use std::path::Path;

use crate::contract::{Problem, ProblemKind};

pub fn show(path: &Path) -> Result<(), Problem> {
    // A file window that is asked for what is not there opens somewhere else, or says nothing.
    if let Err(error) = std::fs::symlink_metadata(path) {
        let detail = format!("{}: {error}", path.display());
        return Err(Problem { kind: ProblemKind::FolderGone, detail });
    }
    mark(path).map_err(Problem::other)
}

#[cfg(windows)]
fn mark(path: &Path) -> std::io::Result<()> {
    use std::ffi::OsString;
    use std::os::windows::process::CommandExt as _;
    use std::path::PathBuf;
    use std::process::Command;

    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    // As it stands, since Explorer reads its arguments in a way of its own. No path has quotes in
    // it there.
    let mut select = OsString::from("/select,\"");
    select.push(path);
    select.push("\"");
    // What it ends with means nothing: it is 1 when all went well.
    Command::new(windows.join("explorer.exe")).raw_arg(select).spawn().map(drop)
}

#[cfg(target_os = "macos")]
fn mark(path: &Path) -> std::io::Result<()> {
    let ended = std::process::Command::new("/usr/bin/open").arg("-R").arg(path).status()?;
    if ended.success() { Ok(()) } else { Err(std::io::Error::other(format!("open ended with {ended}"))) }
}

/// Through the desktop's own agreement on it, which the file windows of GNOME, KDE and most
/// others keep. Where none does, the folder is opened and nothing is marked in it.
#[cfg(not(any(windows, target_os = "macos")))]
fn mark(path: &Path) -> Result<(), gio::glib::Error> {
    use gio::glib::prelude::*;
    use gio::prelude::*;

    const ANSWER_WITHIN_MS: i32 = 5000;
    const NAME: &str = "org.freedesktop.FileManager1";
    let address = gio::File::for_path(path).uri();
    let asked = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(
            Some(NAME),
            "/org/freedesktop/FileManager1",
            NAME,
            "ShowItems",
            Some(&(vec![address.as_str()], "").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            ANSWER_WITHIN_MS,
            gio::Cancellable::NONE,
        )
    });
    if asked.is_ok() {
        return Ok(());
    }
    let folder = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
    let address = gio::File::for_path(folder).uri();
    gio::AppInfo::launch_default_for_uri(&address, gio::AppLaunchContext::NONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_there_any_more_is_said_and_no_window_opens() {
        let gone = std::env::temp_dir().join("readaloud-nothing-of-this-name");
        assert_eq!(show(&gone).unwrap_err().kind, ProblemKind::FolderGone);
    }
}
