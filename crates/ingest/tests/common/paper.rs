//! Makes small PDFs. Also used by the tests inside the crate, so it knows nothing of it.

/// A PDF of these pages, each a program that draws it, 600 points wide and 800 high. The
/// fonts are `F1`, a plain one, and `F2`, a bold one, neither of them in the file; in `F1`
/// the character 1 is the ligature of f and i. `more` are objects from number 10 on.
pub fn pdf(pages: &[String], trailer: &str, more: &[Vec<u8>]) -> Vec<u8> {
    let first_page = 10 + more.len();
    let kids: String = (0..pages.len()).map(|number| format!("{} 0 R ", first_page + 2 * number)).collect();
    let mut objects: Vec<(usize, Vec<u8>)> = vec![
        (1, b"<</Type/Catalog/Pages 2 0 R>>".to_vec()),
        (2, format!("<</Type/Pages/Count {}/Kids[{kids}]>>", pages.len()).into_bytes()),
        (
            3,
            b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding<</BaseEncoding/WinAnsiEncoding/Differences[1/fi]>>>>".to_vec(),
        ),
        (4, b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica-Bold/Encoding/WinAnsiEncoding>>".to_vec()),
        (5, b"<</Title(The Keeper's Lamp)/Author(Ada Quay)>>".to_vec()),
    ];
    objects.extend(more.iter().enumerate().map(|(at, object)| (10 + at, object.clone())));
    for (number, page) in pages.iter().enumerate() {
        let at = first_page + 2 * number;
        let resources = "<</Font<</F1 3 0 R/F2 4 0 R>>/XObject<</X0 10 0 R>>>>";
        let object = format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Resources{resources}/Contents {} 0 R>>",
            at + 1
        );
        objects.push((at, object.into_bytes()));
        objects.push((at + 1, stream("", page.as_bytes())));
    }
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut places = std::collections::BTreeMap::new();
    for (number, object) in objects {
        places.insert(number, file.len());
        file.extend(format!("{number} 0 obj\n").bytes());
        file.extend(object);
        file.extend(b"\nendobj\n");
    }
    let table = file.len();
    file.extend(b"xref\n");
    for (number, place) in &places {
        file.extend(format!("{number} 1\n{place:010} 00000 n \n").bytes());
    }
    let size = places.keys().last().map_or(0, |last| last + 1);
    file.extend(
        format!("trailer\n<</Size {size}/Root 1 0 R/Info 5 0 R{trailer}>>\nstartxref\n{table}\n%%EOF\n")
            .bytes(),
    );
    file
}

/// An object that is a stream, with these entries besides its length.
pub fn stream(entries: &str, content: &[u8]) -> Vec<u8> {
    let mut object = format!("<<{entries}/Length {}>>\nstream\n", content.len()).into_bytes();
    object.extend(content);
    object.extend(b"\nendstream");
    object
}

/// One line of text on a page; `up` counts from the bottom, as PDF does.
pub fn line(font: &str, size: f64, left: f64, up: f64, text: &str) -> String {
    format!("BT /{font} {size} Tf {left} {up} Td ({text}) Tj ET\n")
}

/// Lines of a column, 12 points apart, the first at `up`.
pub fn column(left: f64, up: f64, lines: &[&str]) -> String {
    lines
        .iter()
        .zip(0..)
        .map(|(text, number)| line("F1", 10.0, left, up - 12.0 * f64::from(number), text))
        .collect()
}
