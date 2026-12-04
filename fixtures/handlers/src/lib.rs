//! A fixture app whose route.rs files answer raw HTTP: every signature,
//! return type, body read, method and outcome a route handler has.

next::app!();

/// An item, as `/api/items/[id]` and the echo handlers send and take it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub id: String,
    pub count: u32,
}
