//! A file as a page sends it: its bytes are the body of the call, and its name is in a
//! header, percent-encoded because a header can only hold ASCII.

use percent_encoding::percent_decode;
use tauri::http::HeaderMap;
use tauri::ipc::InvokeBody;

use crate::contract::Problem;

const NAME: &str = "name";

/// A body of another sort is refused and not read all the same. Tauri falls back to sending
/// JSON without a word when its own way to the page is closed to it, and then every byte of a
/// file is a number written out: this is how that is noticed.
pub fn file(body: &InvokeBody, headers: &HeaderMap) -> Result<(String, Vec<u8>), Problem> {
    let InvokeBody::Raw(bytes) = body else {
        return Err(Problem::other("the file came as JSON and not as its bytes"));
    };
    Ok((name(headers)?, bytes.clone()))
}

/// The file's name, also when a phone sends one.
pub fn name(headers: &HeaderMap) -> Result<String, Problem> {
    let name = headers.get(NAME).ok_or_else(|| Problem::other("the file came without a name"))?;
    let name = percent_decode(name.as_bytes()).decode_utf8_lossy();
    if name.trim().is_empty() {
        return Err(Problem::other("the file's name is empty"));
    }
    Ok(name.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::http::HeaderValue;

    fn named(name: &'static str) -> HeaderMap {
        HeaderMap::from_iter([(tauri::http::HeaderName::from_static(NAME), HeaderValue::from_static(name))])
    }

    #[test]
    fn a_file_is_its_bytes_and_the_name_in_the_header() {
        let sent = file(&InvokeBody::Raw(vec![0, 159, 255]), &named("%C3%9Cn%C3%AF%201%25.pdf"));
        assert_eq!(sent, Ok(("\u{dc}n\u{ef} 1%.pdf".to_string(), vec![0, 159, 255])));
        let empty = file(&InvokeBody::Raw(Vec::new()), &named("a.txt"));
        assert_eq!(empty, Ok(("a.txt".to_string(), Vec::new())), "an empty file is a file");
    }

    #[test]
    fn a_file_that_comes_as_json_is_refused() {
        let numbers = InvokeBody::Json(serde_json::json!([0, 159, 255]));
        assert!(file(&numbers, &named("a.pdf")).unwrap_err().detail.contains("JSON"));
    }

    #[test]
    fn a_file_without_a_name_is_refused() {
        assert!(file(&InvokeBody::Raw(vec![1]), &HeaderMap::new()).is_err());
        assert!(file(&InvokeBody::Raw(vec![1]), &named("%20")).is_err());
    }
}
