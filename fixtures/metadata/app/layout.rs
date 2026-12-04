use next::metadata::{Author, OpenGraph, Robots, Title};
use next::{Children, Metadata, View, rsx};

/// The site-wide defaults every page starts from.
pub fn metadata() -> Metadata {
    Metadata {
        metadata_base: Some("https://acme.test".into()),
        title: Some(Title::template("%s | Acme", "Acme")),
        description: Some("Acme makes things.".into()),
        application_name: Some("Acme".into()),
        keywords: Some(vec!["acme".into(), "things".into()]),
        authors: Some(vec![Author {
            name: Some("Ada".into()),
            url: Some("https://ada.test".into()),
        }]),
        robots: Some(Robots {
            index: Some(true),
            follow: Some(true),
        }),
        open_graph: Some(OpenGraph {
            site_name: Some("Acme".into()),
            kind: Some("website".into()),
            ..Default::default()
        }),
        other: Some(vec![("theme".into(), "dark".into())]),
        ..Default::default()
    }
}

/// No `title` or `meta` of its own: the framework writes them.
pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            head {}
            body {
                header { "Acme" }
                {children}
            }
        }
    }
}
