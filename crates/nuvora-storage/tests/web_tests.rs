//! Aperçu des liens web (étape 6b) : lecture de l'en-tête des pages, sans réseau.

use nuvora_storage::web::{decode, decode_entities, image_extension, parse_page, PageMetadata};
use url::Url;

fn base() -> Url {
    Url::parse("https://www.exemple.fr/articles/page.html").unwrap()
}

#[test]
fn open_graph_comes_before_the_title_tag() {
    let html = r#"<!doctype html><html><head>
        <title>Titre de l'onglet</title>
        <meta property="og:title" content="L&#39;article &amp; ses &eacute;l&eacute;ments">
        <meta name="twitter:image" content="/twitter.png">
        <meta property='og:image' content='../img/une.jpg'>
        <link rel="icon" href="/favicon-16.png" sizes="16x16">
        <link rel="icon" type="image/png" href="/favicon-32.png" sizes="32x32">
        <link rel="apple-touch-icon" href="https://cdn.exemple.fr/touch.png" sizes="180x180">
        </head><body><meta property="og:title" content="Ignoré"></body></html>"#;
    assert_eq!(
        parse_page(html, &base()),
        PageMetadata {
            title: Some("L'article & ses éléments".into()),
            image: Some("https://www.exemple.fr/img/une.jpg".into()),
            icon: Some("https://cdn.exemple.fr/touch.png".into()),
        }
    );
}

#[test]
fn the_title_tag_and_declared_icons_are_used_otherwise() {
    let html = "<head><!-- <title>commentaire</title> it's -->
        <script>var s = '<title>dans un script</title>';</script>
        <TITLE>\n  Un   titre\n  sur deux lignes </TITLE>
        <base href=\"https://autre.fr/dossier/\">
        <link rel=\"shortcut icon\" href=\"icone.ico\">
        <link rel=\"stylesheet\" href=\"style.css\">
        </head>";
    assert_eq!(
        parse_page(html, &base()),
        PageMetadata {
            title: Some("Un titre sur deux lignes".into()),
            image: None,
            icon: Some("https://autre.fr/dossier/icone.ico".into()),
        }
    );
    // Rien d'annoncé
    assert_eq!(parse_page("<html><body>Bonjour</body></html>", &base()), PageMetadata::default());
}

#[test]
fn pages_in_latin_1_are_decoded() {
    let body = b"<head><meta charset=\"ISO-8859-1\"><title>Caf\xe9 \x96 cr\xe8me</title></head>";
    let text = decode(body, "text/html");
    assert_eq!(parse_page(&text, &base()).title.as_deref(), Some("Café – crème"));
    // Encodage donné par le serveur
    assert!(decode(b"\xe9t\xe9", "text/html; charset=windows-1252").starts_with("été"));
    assert_eq!(decode("été".as_bytes(), "text/html; charset=utf-8"), "été");
}

#[test]
fn entities_are_decoded_but_stray_ampersands_kept() {
    assert_eq!(decode_entities("A &amp; B &lt;C&gt; &#x27;d&#39; &laquo;e&raquo; &nbsp;"), "A & B <C> 'd' «e» \u{a0}");
    assert_eq!(decode_entities("Tom & Jerry, R&D, &inconnu;"), "Tom & Jerry, R&D, &inconnu;");
    assert_eq!(decode_entities("?a=1&b=2"), "?a=1&b=2");
}

#[test]
fn images_are_recognised_by_their_content() {
    assert_eq!(image_extension(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x10\0\0\0\x10\x08\x06\0\0\0"), Some("png"));
    assert_eq!(image_extension(b"GIF89a\x10\0\x10\0\0\0\0"), Some("gif"));
    assert_eq!(image_extension(b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>"), Some("svg"));
    assert_eq!(image_extension(b"<!doctype html><html></html>"), None);
    assert_eq!(image_extension(b""), None);
}
