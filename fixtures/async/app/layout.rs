use next::{Children, View, rsx};

/// The slowest part of the home page: 30ms.
pub async fn layout(children: Children) -> impl View {
    crate::sleep_ms(30).await;
    rsx! {
        html { lang: "en",
            head {
                title { "Async" }
            }
            body {
                header { "root layout" }
                {children}
                footer { "end" }
            }
        }
    }
}
