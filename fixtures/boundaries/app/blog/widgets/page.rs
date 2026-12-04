use next::{View, rsx};

use crate::failures::Gauge;

/// Two failing widgets in one region: the first in document order wins.
pub fn page() -> impl View {
    rsx! {
        main {
            Gauge { reading: "" }
            Gauge { reading: "offline" }
        }
    }
}
