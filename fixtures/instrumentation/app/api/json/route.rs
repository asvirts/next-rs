//! A route handler whose `Json` fails to serialize: JSON object keys must
//! be strings.

use std::collections::BTreeMap;

pub fn get() -> next::Json<BTreeMap<Vec<u8>, u8>> {
    next::Json(BTreeMap::from([(vec![1], 1)]))
}
