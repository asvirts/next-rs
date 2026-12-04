use next::{Children, View, rsx};

use crate::components::Stamp;

pub fn layout(children: Children) -> impl View {
    rsx! {
        html { lang: "en",
            head {
                title { "Late outcomes" }
            }
            body {
                header { "root layout" Stamp { ms: 10 } }
                {children}
                footer { "end" }
            }
        }
    }
}
