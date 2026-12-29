//! The article on a web page, without what stands around it.
//!
//! `dom_smoothie`, a port of the Readability that Firefox's reader view uses, finds the part
//! of the page that is the article. Here the page is first freed of what Readability is
//! known to let through when an article is short, and what comes out is judged: Readability
//! always finds something, also on a page to sign in at.

use std::collections::HashSet;

use dom_query::{Document as Page, NodeRef};
use dom_smoothie::{Config, Readability};
use url::Url;

use super::{Source, blocks, name, parse};
use crate::limits::ARTICLE_ELEMENTS;
use crate::outline::{Piece, title, without_empty_headings};
use crate::{Block, Chapter, Document, IngestError, Kind, clean};

/// Less prose than this is a notice, a teaser or a form, and not an article.
const SHORTEST_ARTICLE: usize = 250;
/// A page that says it is behind a paywall, is a video or asks for a password must have more
/// than this to be taken for an article: the first lines are often given away.
const SHORTEST_BEHIND_A_DOOR: usize = 1500;

/// Parts of a page that are not the article, by the names in wide use. They go only when
/// they are small beside a page (see [`remove`]).
const AROUND_THE_ARTICLE: &str = "\
    #comments, .comments, .comments-area, .comment-list, .commentlist, #disqus_thread, #respond, \
    [id*=cookie], [class*=cookie], [id*=consent], [class*=consent], [class*=gdpr], .cc-window, \
    .share, .sharing, .share-bar, .share-tools, .social-links, .social-share, .addtoany_share_save_container, \
    .related, .related-articles, .related-content, .related-links, .related-posts, .recommended, .recirculation, \
    .more-stories, .read-more, .read-next, .most-read, .most-popular, .trending, \
    .newsletter, .newsletter-signup, .subscribe, .signup, .paywall-prompt, \
    .ad, .ads, .ad-slot, .ad-unit, .ad-wrapper, .ad-container, [class*=advert], .sponsored, [id^=google_ads], [data-ad], \
    .mw-editsection, .author-bio, .about-the-author, .breadcrumb, .breadcrumbs, .pagination, .skip-link";

/// Finds and reads the article of a page. `address` is where the page was, if it was anywhere.
pub fn read(html: &str, address: Option<&Url>) -> Result<Document, IngestError> {
    let page = parse(html, Source::Web)?;
    let behind_a_door = is_behind_a_door(&page);
    remove_what_is_around(&page);
    free_headings(&page);
    let config = Config { keep_classes: true, max_elements_to_parse: ARTICLE_ELEMENTS, ..Config::default() };
    let extracted = Readability::with_document(page, address.map(Url::as_str), Some(config))
        .and_then(Readability::extract)
        .map_err(|error| match error {
            dom_smoothie::ReadabilityError::TooManyElements(..) => IngestError::TooLarge(error.to_string()),
            _ => IngestError::NoArticle(error.to_string()),
        })?;
    let pieces = blocks::read(&extracted.root(), Source::Web, &HashSet::new()).pieces;
    let pieces = without_empty_headings(without_references(pieces));

    let prose = prose(&pieces);
    let shortest = if behind_a_door.is_some() { SHORTEST_BEHIND_A_DOOR } else { SHORTEST_ARTICLE };
    if prose < shortest {
        let why = behind_a_door.unwrap_or("the page has too little text in sentences");
        return Err(IngestError::NoArticle(format!("{why}: {prose} characters of prose")));
    }

    let stated = clean::tidy(&extracted.metadata.title);
    let name =
        [stated, title(&pieces).unwrap_or("").to_string()].into_iter().find(|title| clean::has_words(title));
    let site = extracted.metadata.site_name.as_deref().map(clean::tidy).filter(|site| clean::has_words(site));
    Ok(Document {
        title: name.clone().or_else(|| host(address)).unwrap_or_default(),
        author: extracted.metadata.byline.as_deref().and_then(author),
        language: extracted.metadata.lang.as_deref().and_then(crate::language),
        site: site.or_else(|| host(address)),
        kind: Kind::Web,
        chapters: one_chapter(name, pieces),
    })
}

/// Everything on a saved page that holds no article: a file someone chose is read anyway.
pub fn read_whole_page(html: &str) -> Result<Document, IngestError> {
    let page = parse(html, Source::Web)?;
    let stated = clean::tidy(&page.select("head title").text());
    let language = page.select("html").attr("lang").as_deref().and_then(crate::language);
    let pieces = blocks::read(&page.root(), Source::Web, &HashSet::new()).pieces;
    let title = if clean::has_words(&stated) { stated } else { title(&pieces).unwrap_or("").to_string() };
    let chapters = one_chapter(None, pieces);
    Ok(Document { title, author: None, language, site: None, kind: Kind::Web, chapters })
}

/// An article is one chapter. Its title is read first, as a person would: Readability takes
/// the heading out of the text when it is the title.
fn one_chapter(title: Option<String>, pieces: Vec<Piece>) -> Vec<Chapter> {
    let mut blocks: Vec<Block> = pieces.into_iter().map(Block::from).collect();
    if let Some(title) = &title
        && !blocks.iter().take(3).any(|block| matches!(block, Block::Heading(text) if text == title))
    {
        blocks.insert(0, Block::Heading(title.clone()));
    }
    vec![Chapter { title, blocks }]
}

/// The characters in paragraphs that are sentences, and not words of a menu or a form.
fn prose(pieces: &[Piece]) -> usize {
    pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Paragraph(text) => Some(text.chars().count()),
            Piece::Heading { .. } => None,
        })
        .filter(|length| *length >= 60)
        .sum()
}

/// Why a page may show a stranger only the beginning of what is on it.
fn is_behind_a_door(page: &Page) -> Option<&'static str> {
    let about_itself: String = page
        .select("script[type=\"application/ld+json\"]")
        .text()
        .split_whitespace()
        .collect::<String>()
        .to_lowercase();
    let closed = ["false", "\"false\""]
        .iter()
        .any(|no| about_itself.contains(&format!("\"isaccessibleforfree\":{no}")));
    if closed {
        return Some("the page says it is behind a paywall");
    }
    let kind = page.select("meta[property=\"og:type\"]").attr("content").unwrap_or_default();
    if kind.starts_with("video") {
        return Some("the page is a video");
    }
    page.select("input[type=password]").exists().then_some("the page asks for a password")
}

fn remove_what_is_around(page: &Page) {
    // Found by names alone, a part can hold the article itself: a recipe in a box called
    // "chocolate-cookies". So nothing large goes, and no part that has the page's heading.
    let Some(found) = page.try_select(AROUND_THE_ARTICLE) else { return };
    for part in found.nodes() {
        let holds_the_page = matches!(name(part).as_str(), "html" | "body" | "main" | "article" | "h1");
        if !holds_the_page && (is_comments(part) || is_small(part)) {
            part.remove_from_parent();
        }
    }
}

fn is_comments(part: &NodeRef) -> bool {
    let id = part.id_attr().unwrap_or_default().to_ascii_lowercase();
    matches!(id.as_str(), "comments" | "disqus_thread" | "respond")
}

fn is_small(part: &NodeRef) -> bool {
    let mut length = 0;
    part.descendants_it().all(|inside| {
        if inside.is_text() {
            length += inside.text().trim().len();
        }
        length < 3000 && name(&inside) != "h1"
    })
}

/// Takes headings out of boxes they are alone in. Readability throws away a box with so few
/// words in it, and an article loses half its headings.
fn free_headings(page: &Page) {
    for heading in page.select("h1, h2, h3, h4, h5, h6").nodes() {
        for _ in 0..3 {
            let Some(around) =
                heading.parent().filter(|parent| matches!(name(parent).as_str(), "div" | "span" | "header"))
            else {
                break;
            };
            let is_alone = around.element_children().len() == 1 && around.immediate_text().trim().is_empty();
            if !is_alone {
                break;
            }
            heading.unwrap_node();
        }
    }
}

/// Takes out the lists at the end of an article that lead elsewhere: sources, further
/// reading, links. They are told by their headings, and only when no other heading follows
/// and there is text before them.
fn without_references(mut pieces: Vec<Piece>) -> Vec<Piece> {
    while let Some(at) = pieces.iter().rposition(|piece| matches!(piece, Piece::Heading { .. })) {
        let label = pieces[at].text().trim_end_matches(':').to_lowercase();
        let leads_elsewhere = matches!(
            label.as_str(),
            "bibliography"
                | "citations"
                | "external links"
                | "footnotes"
                | "further reading"
                | "literature"
                | "notes"
                | "notes and references"
                | "references"
                | "related articles"
                | "related posts"
                | "see also"
                | "sources"
                | "works cited"
        );
        if !leads_elsewhere || !pieces[..at].iter().any(|piece| matches!(piece, Piece::Paragraph(_))) {
            break;
        }
        pieces.truncate(at);
    }
    pieces
}

/// The author as a page states it, without the "By" in front. A page's author is often an
/// address of a profile, or the word "by" with the name elsewhere: no name is better.
fn author(stated: &str) -> Option<String> {
    let mut name = clean::tidy(stated);
    for by in ["By ", "by ", "BY ", "Written by ", "written by "] {
        if let Some(rest) = name.strip_prefix(by) {
            name = rest.to_string();
            break;
        }
    }
    let is_name = clean::has_words(&name)
        && name.chars().count() <= 120
        && !name.contains("://")
        && !name.eq_ignore_ascii_case("by")
        && !name.to_lowercase().starts_with("about the author");
    is_name.then_some(name)
}

pub fn host(address: Option<&Url>) -> Option<String> {
    let host = address?.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_author_is_a_name_or_nothing() {
        assert_eq!(author(" By  Ada Lovelace ").as_deref(), Some("Ada Lovelace"));
        assert_eq!(author("by"), None);
        assert_eq!(author("https://example.org/people/ada"), None);
        assert_eq!(author("Byron"), Some("Byron".to_string()));
    }

    #[test]
    fn lists_of_sources_at_the_end_go() {
        let heading = |text: &str| Piece::Heading { level: 2, text: text.to_string() };
        let paragraph = |text: &str| Piece::Paragraph(text.to_string());
        let river = || vec![heading("Sources"), paragraph("The river rises in the hills.")];
        let mut pieces = river();
        pieces.extend([
            heading("See also"),
            paragraph("Other rivers."),
            heading("References:"),
            paragraph("A book."),
        ]);
        assert_eq!(without_references(pieces), river(), "a heading of the text itself stays");
    }

    #[test]
    fn a_heading_alone_in_its_box_is_taken_out_of_it() {
        let page = parse("<div><p>One</p><div class=\"box\"><div><h2>Two</h2></div></div><div>Not <h3>alone</h3></div></div>", Source::Web).expect("small");
        free_headings(&page);
        assert_eq!(
            page.select("body").inner_html().as_ref(),
            "<div><p>One</p><h2>Two</h2><div>Not <h3>alone</h3></div></div>"
        );
    }

    #[test]
    fn a_large_part_is_not_taken_for_a_banner() {
        let page = parse(
            &format!("<div class=\"chocolate-cookies\"><p>{}</p></div><div class=\"cookie-banner\"><p>We use cookies.</p></div>", "Bake. ".repeat(800)),
            Source::Web,
        )
        .expect("small");
        remove_what_is_around(&page);
        let left = page.root().text();
        assert!(left.contains("Bake.") && !left.contains("We use"));
    }
}
