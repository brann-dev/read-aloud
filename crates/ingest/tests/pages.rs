//! PDFs, drawn here sign by sign.

mod common;

use common::paper::{column, line, pdf, stream};
use common::{script, titles};
use readaloud_ingest::{Document, IngestError, Kind, from_bytes};

fn read(pages: &[String]) -> Document {
    from_bytes(pdf(pages, "", &[]), "lamp.pdf").expect("a readable PDF")
}

#[test]
fn pages_are_put_together_without_what_stands_on_every_one() {
    let page = |number: usize, body: String| {
        line("F1", 9.0, 60.0, 770.0, "The Harbour Post")
            + &line("F1", 9.0, 290.0, 30.0, &number.to_string())
            + &body
    };
    let pages = [
        page(
            1,
            line("F2", 18.0, 60.0, 720.0, "The Keeper's Lamp")
                + &line("F2", 12.0, 60.0, 680.0, "One evening")
                + &column(
                    60.0,
                    660.0,
                    &[
                        "The lighthouse at the end of the harbour was sold on a Tuesday, and nobody could say who had",
                        "bought it. The keeper, who had lit the lamp every evening for thirty years, heard about it from the ba-",
                        "ker, as one hears about most things.",
                        "   By Friday the new owner had come, looked at the stairs, counted them twice, and gone back to",
                        "the city. There was a \\001rst letter from him on Monday, which the keeper did not open, and then a",
                    ],
                ),
        ),
        page(2, column(60.0, 720.0, &["second, which he did.", "   It was short."])),
        page(
            3,
            line("F2", 12.0, 60.0, 720.0, "Another evening")
                + &column(
                    60.0,
                    700.0,
                    &[
                        "Nobody came to see the lamp that night, or on any of the nights that followed it, for a whole year.",
                    ],
                ),
        ),
    ];
    let document = read(&pages);
    assert_eq!(document.kind, Kind::Pdf);
    assert_eq!(
        (document.title.as_str(), document.author.as_deref()),
        ("The Keeper's Lamp", Some("Ada Quay"))
    );
    assert_eq!(titles(&document), ["One evening", "Another evening"]);
    assert_eq!(
        script(&document),
        [
            "# The Keeper's Lamp",
            "# One evening",
            "The lighthouse at the end of the harbour was sold on a Tuesday, and nobody could say who had bought it. The keeper, who had lit the lamp every evening for thirty years, heard about it from the baker, as one hears about most things.",
            "By Friday the new owner had come, looked at the stairs, counted them twice, and gone back to the city. There was a first letter from him on Monday, which the keeper did not open, and then a second, which he did.",
            "It was short.",
            "# Another evening",
            "Nobody came to see the lamp that night, or on any of the nights that followed it, for a whole year.",
        ]
    );
}

#[test]
fn two_columns_are_read_one_after_the_other_without_pictures_and_notes() {
    let left = [
        "The lighthouse at the end of the harbour was",
        "sold on a Tuesday, and nobody on the quay",
        "could say who had bought it, or what for. Its",
        "keeper heard about it from the baker, as one",
        "hears about most things in a town as small as",
        "this one. He said nothing, and went up to see",
    ];
    let right = [
        "to the lamp. By Friday the new owner had come",
        "and looked at the stairs, counted them twice,",
        "and gone back to the city without a word to",
        "anybody. The keeper lit the lamp that evening",
        "as well, since nobody had told him to stop, and",
        "since the ships had not been told either.",
    ];
    let page = line("F2", 18.0, 120.0, 740.0, "The Keeper's Lamp and Those Who Saw It")
        + &column(50.0, 700.0, &left)
        // A drawing with its labels, and the caption under it.
        + &line("F1", 6.0, 330.0, 700.0, "0.5")
        + &line("F1", 6.0, 380.0, 690.0, "height")
        + &line("F1", 8.0, 320.0, 670.0, "Figure 1. The tower, and the height of its stairs.")
        + &column(320.0, 640.0, &right)
        + &line("F1", 5.0, 50.0, 604.0, "1")
        + &line("F1", 8.0, 53.0, 600.0, "The sale was in the paper, on the last page of it.");
    assert_eq!(
        script(&read(&[page])),
        [
            "# The Keeper's Lamp and Those Who Saw It",
            "The lighthouse at the end of the harbour was sold on a Tuesday, and nobody on the quay could say who had bought it, or what for. Its keeper heard about it from the baker, as one hears about most things in a town as small as this one. He said nothing, and went up to see to the lamp. By Friday the new owner had come and looked at the stairs, counted them twice, and gone back to the city without a word to anybody. The keeper lit the lamp that evening as well, since nobody had told him to stop, and since the ships had not been told either.",
        ]
    );
}

#[test]
fn a_note_goes_whole_over_the_page_and_small_print_among_small_print_stays() {
    let text = [
        "The lighthouse at the end of the harbour was sold on a Tuesday, and nobody on the quay could say who",
        "had bought it, or what for. Its keeper heard about it from the baker, as one hears about most things in",
        "a town as small as this one. He said nothing, and went up to see to the lamp, as on every evening for",
        "thirty years.",
    ];
    let small = |up: f64, text: &str| line("F1", 8.0, 60.0, up, text);
    let first = column(60.0, 700.0, &text)
        + &small(
            640.0,
            "This notice is set in smaller letters than the rest of the page, and it has more than twenty words in it so",
        )
        + &small(630.0, "that nobody could take it for a label.")
        + &small(610.0, "This short one stands beside it.")
        + &column(60.0, 580.0, &text)
        + &line("F1", 5.0, 60.0, 144.0, "2")
        + &line(
            "F1",
            8.0,
            64.0,
            140.0,
            "The sale was in the paper, on the last page of it, where nobody looked, and where the",
        );
    let second = column(60.0, 640.0, &text)
        + &small(
            140.0,
            "keeper found it a year later, wrapped around a fish that he had bought at the harbour for his supper.",
        );
    let read = script(&read(&[first, second]));
    assert_eq!(read.len(), 5, "{read:#?}");
    assert!(read[1].ends_with("for a label.") && read[2] == "This short one stands beside it.");
    assert!(!read.iter().any(|text| text.contains("fish") || text.contains("The sale")));
}

#[test]
fn a_line_of_small_capitals_is_not_small_print() {
    let capitals = line("F1", 11.0, 60.0, 700.0, "J")
        + &line("F1", 8.0, 66.0, 700.0, "USTICE")
        + &line("F1", 11.0, 100.0, 700.0, "Q")
        + &line("F1", 8.0, 109.0, 700.0, "UAY AND HIS CLERK")
        + &line("F1", 11.0, 196.0, 700.0, "wrote it.");
    let below = "The lighthouse at the end of the harbour was sold on a Tuesday, and nobody could say why.";
    let page = capitals + &line("F1", 11.0, 60.0, 660.0, below) + &line("F1", 11.0, 60.0, 620.0, below);
    assert_eq!(script(&read(&[page]))[0], "JUSTICE QUAY AND HIS CLERK wrote it.");
}

#[test]
fn a_pdf_of_pictures_is_told_from_an_empty_one() {
    let picture = stream(
        "/Type/XObject/Subtype/Image/Width 1/Height 1/ColorSpace/DeviceGray/BitsPerComponent 8",
        b"\x7f",
    );
    let scan = from_bytes(pdf(&["600 0 0 800 0 0 cm /X0 Do".to_string()], "", &[picture]), "scan.pdf");
    assert!(matches!(scan, Err(IngestError::OnlyPictures(_))), "{scan:?}");
    assert_eq!(from_bytes(pdf(&[String::new()], "", &[]), "empty.pdf"), Err(IngestError::Empty));
}

#[test]
fn a_pdf_that_asks_for_a_password_is_protected() {
    let lock =
        format!("/ID[<00><00>]/Encrypt<</Filter/Standard/V 1/R 2/P -4/O<{0}>/U<{0}>>>", "41".repeat(32));
    let locked = from_bytes(pdf(&[line("F1", 10.0, 60.0, 700.0, "Text")], &lock, &[]), "a.pdf");
    assert!(matches!(locked, Err(IngestError::Protected(_))), "{locked:?}");
}

#[test]
fn a_damaged_pdf_says_so() {
    let damaged = from_bytes(b"%PDF-1.7\nand nothing of it left".to_vec(), "a.pdf");
    assert!(matches!(damaged, Err(IngestError::Damaged(_))), "{damaged:?}");
}
