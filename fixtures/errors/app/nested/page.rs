use next::{View, rsx};

use crate::failures::Gauge;

pub fn page() -> impl View {
    rsx! {
        main {
            h1 { "Sensors" }
            section { Gauge { reading: "offline" } }
        }
    }
}
