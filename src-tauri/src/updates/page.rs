//! The page with the installers, in the person's own browser.

use std::io;
#[cfg(target_os = "linux")]
use std::process::Command;
use std::process::Stdio;

use crate::contract::Problem;

/// Always the newest that was published.
const PAGE: &str = "https://github.com/brann-dev/read-aloud/releases/latest";

pub fn open_page() -> Result<(), Problem> {
    let mut last = None;
    for mut command in open::commands(PAGE) {
        #[cfg(target_os = "linux")]
        outside_the_image(&mut command);
        match command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(mut child) => {
                // It may stay for as long as the browser does.
                let waits = std::thread::Builder::new().name("browser".to_string());
                let _ = waits.spawn(move || child.wait());
                return Ok(());
            }
            Err(error) => last = Some(error),
        }
    }
    Err(Problem::other(last.unwrap_or_else(|| io::Error::other("there is no way to open a page"))))
}

/// An AppImage points its program at the libraries it carries. A browser started from it would
/// take those too, and fall over them.
#[cfg(target_os = "linux")]
fn outside_the_image(command: &mut Command) {
    let Some(image) = std::env::var("APPDIR").ok().filter(|image| !image.is_empty()) else { return };
    for (name, value) in std::env::vars_os() {
        let Some(value) = value.to_str().filter(|value| value.contains(&image)) else { continue };
        match without(value, &image) {
            Some(rest) => command.env(name, rest),
            None => command.env_remove(name),
        };
    }
}

/// A list of folders without those of the image. `None` when no other is left.
#[cfg(target_os = "linux")]
fn without(value: &str, image: &str) -> Option<String> {
    let rest: Vec<&str> =
        value.split(':').filter(|folder| !folder.is_empty() && !folder.starts_with(image)).collect();
    if rest.is_empty() { None } else { Some(rest.join(":")) }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_not_given_the_image_s_own_folders() {
        let image = "/tmp/.mount_ReadAl";
        let path = "/tmp/.mount_ReadAl/usr/bin:/usr/local/bin:/usr/bin:";
        assert_eq!(without(path, image).as_deref(), Some("/usr/local/bin:/usr/bin"));
        assert_eq!(without("/tmp/.mount_ReadAl/usr/lib:", image), None);
    }
}
