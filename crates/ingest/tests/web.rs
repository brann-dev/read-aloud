//! Web pages, and links to them. The pages are served from this computer; no test reaches
//! further.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

use common::script;
use readaloud_ingest::{Document, IngestError, Kind, Reach, from_html, from_link, site_of};

const PROSE: [&str; 3] = [
    "The lighthouse at the end of the harbour was sold on a Tuesday, and nobody on the quay could say who had bought it, or why.",
    "Its keeper, who had lit the lamp every evening for thirty years, heard about it from the baker, as one hears about most things.",
    "By Friday the new owner had come, looked at the stairs, counted them twice, and gone back to the city without a word.",
];

/// A news page with everything around the article that such pages have.
fn news_page() -> String {
    format!(
        r##"<!DOCTYPE html><html lang="en-GB"><head><title>Lighthouse sold to a stranger | The Harbour Post</title>
        <meta property="og:site_name" content="The Harbour Post"><meta property="og:title" content="Lighthouse sold to a stranger">
        <meta name="author" content="By Ada Quay"><script>var tracking = "<p>no</p>";</script></head><body>
        <div id="cookie-banner"><p>We use cookies to make this site better, and to show you things you may like. By going on you agree.</p><button>Accept</button></div>
        <header><nav><ul><li><a href="/">Home</a></li><li><a href="/sport">Sport</a></li></ul></nav></header>
        <main><article><h1>Lighthouse sold to a stranger</h1><div class="share-buttons"><a href="#">Share on everything</a></div>
        <figure><img src="tower.jpg" alt="The tower"><figcaption>The tower in March. Photograph: A. Lens</figcaption></figure>
        <p>{}</p><p>{}</p><div class="ad-slot"><p>Advertisement: buy a boat today, and get the oars for nothing at all.</p></div>
        <div class="heading-box"><h2>An empty tower</h2></div><p>{}</p><blockquote><p>{}</p></blockquote>
        <aside class="related"><h3>Related</h3><ul><li><a href="/a">Boat found in a tree</a></li><li><a href="/b">Tree found in a boat</a></li></ul></aside>
        </article><section id="comments"><h2>Comments</h2><p>{}</p><p>I once bought a lighthouse, and let me tell you, it is nothing but stairs, stairs, stairs.</p></section></main>
        <footer><p>Copyright The Harbour Post. All rights reserved, and some that are not.</p></footer></body></html>"##,
        PROSE[0], PROSE[1], PROSE[2], PROSE[0], PROSE[1]
    )
}

fn assert_is_the_news(document: &Document) {
    assert_eq!(document.title, "Lighthouse sold to a stranger");
    assert_eq!(document.author.as_deref(), Some("Ada Quay"));
    assert_eq!(document.language.as_deref(), Some("en-GB"));
    assert_eq!(document.site.as_deref(), Some("The Harbour Post"));
    assert_eq!(document.kind, Kind::Web);
    assert_eq!(
        script(document),
        ["# Lighthouse sold to a stranger", PROSE[0], PROSE[1], "# An empty tower", PROSE[2], PROSE[0]]
    );
}

#[test]
fn the_article_is_read_without_what_stands_around_it() {
    assert_is_the_news(
        &from_html(&news_page(), "https://www.example.org/news/lighthouse").expect("an article"),
    );
}

#[test]
fn a_page_that_does_not_name_its_site_is_from_its_address() {
    let page = format!(
        "<title>A post</title><article><p>{}</p><p>{}</p><p>{}</p></article>",
        PROSE[0], PROSE[1], PROSE[2]
    );
    let document = from_html(&page, "https://www.example.org/post").expect("an article");
    assert_eq!(
        (document.title.as_str(), document.site.as_deref(), document.author),
        ("A post", Some("example.org"), None)
    );
}

#[test]
fn a_link_is_from_its_address_before_its_page_is_read() {
    assert_eq!(site_of(" https://www.example.org:8080/post?a=b ").as_deref(), Some("example.org"));
    assert_eq!(site_of("http://127.0.0.1/a").as_deref(), Some("127.0.0.1"));
    assert_eq!(site_of("not a link"), None);
}

#[test]
fn a_page_without_an_article_is_told() {
    let teaser = format!(
        r#"<title>The sale</title><script type="application/ld+json">{{"@type": "NewsArticle", "isAccessibleForFree": false}}</script>
        <article><p>{}</p><p>{}</p><p>Subscribe to go on reading. It costs less than a cup of coffee, and lasts for longer.</p></article>"#,
        PROSE[0], PROSE[1]
    );
    let sign_in = format!(
        r#"<title>Sign in</title><form><h1>Sign in</h1><input name="user"><input type="password" name="word"><p>{}</p><p>{}</p><p>{}</p></form>"#,
        PROSE[0], PROSE[1], PROSE[2]
    );
    let video = r#"<title>A film</title><meta property="og:type" content="video.other"><div id="player"></div><p>12 views</p>"#;
    let shell = r#"<title>App</title><div id="root"></div><noscript>You need to enable JavaScript to run this app.</noscript>"#;
    for page in [teaser.as_str(), &sign_in, video, shell, ""] {
        let read = from_html(page, "https://example.org/");
        assert!(matches!(read, Err(IngestError::NoArticle(_))), "{read:?}");
    }
}

/// What the test's server answers: a status line's number and words, headers, a body.
type Answer = (&'static str, String, Vec<u8>);

/// Serves on a port the system picks, and gives the address without a slash at its end.
fn serve(answer: impl Fn(&str) -> Answer + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on this computer");
    let port = listener.local_addr().expect("the port").port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = reply(stream, &answer);
        }
    });
    format!("http://127.0.0.1:{port}")
}

fn reply(stream: TcpStream, answer: &impl Fn(&str) -> Answer) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
    }
    let (status, headers, body) = answer(request.split(' ').nth(1).unwrap_or("/"));
    let mut stream = reader.into_inner();
    write!(
        stream,
        "HTTP/1.1 {status}\r\n{headers}Connection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)
}

fn html(body: impl Into<Vec<u8>>) -> Answer {
    ("200 OK", "Content-Type: text/html\r\n".into(), body.into())
}

#[test]
fn a_link_is_fetched_through_redirects_and_its_article_read() {
    let address = serve(|path| match path {
        "/short" => ("302 Found", "Location: /news\r\n".into(), Vec::new()),
        _ => html(news_page()),
    });
    assert_is_the_news(&from_link(&format!("{address}/short"), Reach::Anywhere).expect("an article"));
}

#[test]
fn a_page_in_an_old_encoding_is_read_as_the_server_says() {
    let address = serve(|_| {
        let page = format!(
            "<title>Caf\u{e9}</title><article><p>{}</p><p>{}</p><p>{} \u{201c}Caf\u{e9}\u{201d}.</p></article>",
            PROSE[0], PROSE[1], PROSE[2]
        );
        let bytes = page.chars().map(|sign| match sign {
            '\u{201c}' => 0x93,
            '\u{201d}' => 0x94,
            other => u8::try_from(u32::from(other)).expect("a Western letter"),
        });
        ("200 OK", "Content-Type: text/html; charset=ISO-8859-1\r\n".into(), bytes.collect())
    });
    let document = from_link(&address, Reach::Anywhere).expect("an article");
    assert_eq!(document.title, "Caf\u{e9}");
    assert!(script(&document).last().is_some_and(|last| last.ends_with("\u{201c}Caf\u{e9}\u{201d}.")));
}

#[test]
fn a_link_to_a_file_is_read_as_the_file() {
    let address = serve(|_| ("200 OK", "Content-Type: text/plain\r\n".into(), b"One.\n\nTwo.".to_vec()));
    let document = from_link(&format!("{address}/the%20lamp.txt?raw=1"), Reach::Anywhere).expect("a text");
    assert_eq!((document.title.as_str(), document.kind), ("the lamp", Kind::Text));
}

#[test]
fn addresses_of_this_computer_and_its_network_are_refused_to_strangers() {
    let served = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = served.clone();
    let address = serve(move |_| {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        html(news_page())
    });
    let port = address.rsplit(':').next().expect("a port");
    for host in ["127.0.0.1", "localhost", "[::1]", "[::ffff:127.0.0.1]", "2130706433", "0x7f.1", "0.0.0.0"] {
        let read = from_link(&format!("http://{host}:{port}/"), Reach::Public);
        assert!(matches!(read, Err(IngestError::Unreachable(_))), "{host}: {read:?}");
    }
    for address in ["http://192.168.0.1/", "http://10.0.0.1/", "http://169.254.169.254/latest/meta-data/"] {
        match from_link(address, Reach::Public) {
            Err(IngestError::Unreachable(detail)) => {
                assert!(detail.contains("not on the public internet"), "{detail}")
            }
            other => panic!("expected a refusal of {address}, got {other:?}"),
        }
    }
    assert_eq!(served.load(std::sync::atomic::Ordering::SeqCst), 0, "nothing was even connected to");
}

#[test]
fn only_web_addresses_are_fetched() {
    let away = serve(|_| ("302 Found", "Location: file:///etc/hostname\r\n".into(), Vec::new()));
    for address in
        ["file:///etc/hostname", "ftp://example.org/", "example.org", "", "javascript:alert(1)", &away]
    {
        let read = from_link(address, Reach::Anywhere);
        assert!(matches!(read, Err(IngestError::Unreachable(_))), "{address}: {read:?}");
    }
}

#[test]
fn a_page_that_cannot_be_reached_is_told() {
    let gone = serve(|_| ("404 Not Found", String::new(), b"<p>Gone</p>".to_vec()));
    let round = serve(|_| ("302 Found", "Location: /again\r\n".into(), Vec::new()));
    // A port that was free a moment ago, with nobody on it.
    let nobody =
        TcpListener::bind("127.0.0.1:0").and_then(|listener| listener.local_addr()).expect("a free port");
    for address in [gone, round, format!("http://{nobody}/")] {
        let read = from_link(&address, Reach::Anywhere);
        assert!(matches!(read, Err(IngestError::Unreachable(_))), "{address}: {read:?}");
    }
}

#[test]
fn an_answer_without_an_end_is_cut_off() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on this computer");
    let address = format!("http://{}/", listener.local_addr().expect("the port"));
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ =
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n");
            let chunk = vec![b'a'; 1 << 20];
            while stream.write_all(&chunk).is_ok() {}
        }
    });
    let read = from_link(&address, Reach::Anywhere);
    assert!(matches!(read, Err(IngestError::TooLarge(_))), "{read:?}");
}
