//! [`Query`]: a URL's decoded query string.

use std::fmt;

use serde::de::{self, DeserializeOwned, IntoDeserializer as _};

use crate::route::form_encode;

/// A URL's query string, decoded as the browser's `URLSearchParams` decodes
/// it: `+` is a space and `%XX` escapes are decoded. Keys may repeat, and
/// their order is kept.
///
/// [`next::search_params()`](crate::search_params) returns the request's.
/// `Display` writes it back encoded, without the `?`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Query {
    pairs: Vec<(String, String)>,
}

impl Query {
    /// The first value of `key`, as `URLSearchParams.get` gives it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Every value of `key`, in order.
    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        self.pairs
            .iter()
            .filter(move |(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Whether `key` appears at all, with any value or none.
    pub fn has(&self, key: &str) -> bool {
        self.pairs.iter().any(|(k, _)| k == key)
    }

    /// Every key and value, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.pairs.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Whether the query has no keys.
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// The query as a `T`, such as a struct of a page's filters. A field
    /// gets its key's first value, parsed as the field's type; a `Vec` field
    /// gets every value; an `Option` field is `None` when its key is
    /// missing. Keys the type doesn't name are skipped, unless it denies
    /// unknown fields.
    pub fn parse<T: DeserializeOwned>(&self) -> Result<T, QueryError> {
        T::deserialize(de::value::MapDeserializer::new(
            self.grouped()
                .into_iter()
                .map(|(key, values)| (key, Values(values))),
        ))
    }

    /// Each key once, in order of first appearance, with its values.
    fn grouped(&self) -> Vec<(&str, Vec<&str>)> {
        let mut grouped: Vec<(&str, Vec<&str>)> = Vec::new();
        for (key, value) in &self.pairs {
            match grouped.iter_mut().find(|(k, _)| k == key) {
                Some((_, values)) => values.push(value),
                None => grouped.push((key, vec![value])),
            }
        }
        grouped
    }
}

/// Parses a query string, with or without its leading `?`, as
/// `URLSearchParams` does: empty pairs are skipped, and a pair without `=`
/// has an empty value.
impl From<&str> for Query {
    fn from(query: &str) -> Self {
        let query = query.strip_prefix('?').unwrap_or(query);
        let pairs = query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                (form_decode(key), form_decode(value))
            })
            .collect();
        Self { pairs }
    }
}

impl<'a> IntoIterator for &'a Query {
    type Item = (&'a str, &'a str);
    type IntoIter = Box<dyn Iterator<Item = (&'a str, &'a str)> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        for (i, (key, value)) in self.pairs.iter().enumerate() {
            if i > 0 {
                out.push('&');
            }
            form_encode(&mut out, key);
            out.push('=');
            form_encode(&mut out, value);
        }
        f.write_str(&out)
    }
}

/// Decodes one key or value of a query string: `+` is a space, and `%XX`
/// escapes are decoded. A `%` that doesn't start an escape is kept, and
/// bytes that aren't UTF-8 become `U+FFFD`, as `URLSearchParams` does.
fn form_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if bytes
                .get(i + 1..i + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)) =>
            {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).expect("hex digits are ASCII");
                out.push(u8::from_str_radix(hex, 16).expect("two hex digits fit a byte"));
                i += 2;
            }
            byte => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Why [`Query::parse`] couldn't make its type from the query: a missing
/// key, or a value that doesn't parse as its field's type.
pub type QueryError = de::value::Error;

/// `fn deserialize_*(self, visitor)`s that deserialize a key's first value,
/// for a field that holds one.
macro_rules! from_first_value {
    ($($method:ident)*) => {
        $(
            fn $method<V: de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, QueryError> {
                self.first()?.$method(visitor)
            }
        )*
    };
}

/// The values of one key, deserialized as a field of [`Query::parse`]'s
/// type.
struct Values<'a>(Vec<&'a str>);

impl<'de, 'a> de::IntoDeserializer<'de, QueryError> for Values<'a> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de, 'a> de::Deserializer<'de> for Values<'a> {
    type Error = QueryError;

    fn deserialize_any<V: de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, QueryError> {
        match self.0.as_slice() {
            [one] => visitor.visit_str(one),
            _ => self.deserialize_seq(visitor),
        }
    }

    fn deserialize_seq<V: de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, QueryError> {
        visitor.visit_seq(de::value::SeqDeserializer::new(
            self.0.into_iter().map(Value),
        ))
    }

    fn deserialize_option<V: de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, QueryError> {
        // The key is there, so the field is `Some`.
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: de::Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_tuple<V: de::Visitor<'de>>(
        self,
        _: usize,
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: de::Visitor<'de>>(
        self,
        _: &'static str,
        _: usize,
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_unit_struct<V: de::Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        self.first()?.deserialize_unit_struct(name, visitor)
    }

    fn deserialize_enum<V: de::Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        self.first()?.deserialize_enum(name, variants, visitor)
    }

    fn deserialize_struct<V: de::Visitor<'de>>(
        self,
        name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        self.first()?.deserialize_struct(name, fields, visitor)
    }

    from_first_value! {
        deserialize_bool deserialize_i8 deserialize_i16 deserialize_i32 deserialize_i64
        deserialize_i128 deserialize_u8 deserialize_u16 deserialize_u32 deserialize_u64
        deserialize_u128 deserialize_f32 deserialize_f64 deserialize_char deserialize_str
        deserialize_string deserialize_bytes deserialize_byte_buf deserialize_unit
        deserialize_identifier deserialize_ignored_any deserialize_map
    }
}

impl<'a> Values<'a> {
    /// The key's first value.
    fn first(self) -> Result<Value<'a>, QueryError> {
        self.0
            .into_iter()
            .next()
            .map(Value)
            .ok_or_else(|| de::Error::custom("a key with no value"))
    }
}

/// One value of a key, deserialized as a scalar: parsed with `FromStr` for
/// numbers, `bool` and `char`, as a string otherwise.
struct Value<'a>(&'a str);

impl<'de, 'a> de::IntoDeserializer<'de, QueryError> for Value<'a> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

macro_rules! parse_scalar {
    ($($method:ident => $visit:ident: $ty:ty,)*) => {
        $(
            fn $method<V: de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, QueryError> {
                match self.0.parse::<$ty>() {
                    Ok(value) => visitor.$visit(value),
                    Err(_) => Err(de::Error::invalid_value(de::Unexpected::Str(self.0), &visitor)),
                }
            }
        )*
    };
}

impl<'de, 'a> de::Deserializer<'de> for Value<'a> {
    type Error = QueryError;

    fn deserialize_any<V: de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, QueryError> {
        visitor.visit_str(self.0)
    }

    parse_scalar! {
        deserialize_bool => visit_bool: bool,
        deserialize_i8 => visit_i8: i8,
        deserialize_i16 => visit_i16: i16,
        deserialize_i32 => visit_i32: i32,
        deserialize_i64 => visit_i64: i64,
        deserialize_i128 => visit_i128: i128,
        deserialize_u8 => visit_u8: u8,
        deserialize_u16 => visit_u16: u16,
        deserialize_u32 => visit_u32: u32,
        deserialize_u64 => visit_u64: u64,
        deserialize_u128 => visit_u128: u128,
        deserialize_f32 => visit_f32: f32,
        deserialize_f64 => visit_f64: f64,
        deserialize_char => visit_char: char,
    }

    fn deserialize_option<V: de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, QueryError> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: de::Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: de::Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, QueryError> {
        self.0
            .into_deserializer()
            .deserialize_enum(name, variants, visitor)
    }

    serde::forward_to_deserialize_any! {
        str string bytes byte_buf unit unit_struct seq tuple tuple_struct map struct
        identifier ignored_any
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Deserialize;

    use super::Query;

    #[test]
    fn decodes_as_url_search_params_does() {
        let query = Query::from("q=a+b%21&empty=&bare&&caf%C3%A9=cr%C3%AApe&pct=100%&bad=%FF");
        assert_eq!(query.get("q"), Some("a b!"));
        assert_eq!(query.get("empty"), Some(""));
        assert_eq!(query.get("bare"), Some(""));
        assert_eq!(query.get("café"), Some("crêpe"));
        assert_eq!(query.get("pct"), Some("100%"));
        assert_eq!(query.get("bad"), Some("\u{FFFD}"));
        assert_eq!(query.get("missing"), None);
        assert!(query.has("bare"));
        assert!(!query.has("missing"));
        assert_eq!(Query::from("?a=1").get("a"), Some("1"));
        assert!(Query::from("").is_empty());
    }

    #[test]
    fn repeated_keys_keep_their_order() {
        let query = Query::from("tag=b&x=1&tag=a");
        assert_eq!(query.get("tag"), Some("b"));
        assert_eq!(query.get_all("tag").collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(
            query.iter().collect::<Vec<_>>(),
            [("tag", "b"), ("x", "1"), ("tag", "a")]
        );
        assert_eq!((&query).into_iter().count(), 3);
    }

    #[test]
    fn displays_encoded_as_a_form_would_write_it() {
        assert_eq!(
            Query::from("q=a+b%21&caf%C3%A9=1&x").to_string(),
            "q=a+b%21&caf%C3%A9=1&x="
        );
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct Filters {
        q: String,
        #[serde(default)]
        tag: Vec<String>,
        page: Option<u32>,
        sort: Option<Sort>,
        exact: Option<bool>,
    }

    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Sort {
        New,
        Top,
    }

    #[test]
    fn parses_into_a_struct_with_repeated_and_optional_keys() {
        let filters: Filters = Query::from("q=rust+web&tag=a&tag=b&page=2&sort=top&other=1")
            .parse()
            .unwrap();
        assert_eq!(
            filters,
            Filters {
                q: "rust web".into(),
                tag: vec!["a".into(), "b".into()],
                page: Some(2),
                sort: Some(Sort::Top),
                exact: None,
            }
        );

        let filters: Filters = Query::from("q=x&tag=only&exact=true").parse().unwrap();
        assert_eq!(filters.tag, ["only"]);
        assert_eq!(filters.page, None);
        assert_eq!(filters.exact, Some(true));
        let _ = Sort::New;
    }

    #[test]
    fn a_missing_key_or_a_bad_value_is_an_error() {
        let err = Query::from("tag=a").parse::<Filters>().unwrap_err();
        assert!(err.to_string().contains("missing field `q`"), "{err}");
        let err = Query::from("q=x&page=two").parse::<Filters>().unwrap_err();
        assert!(err.to_string().contains("\"two\""), "{err}");
    }

    #[test]
    fn parses_into_a_map() {
        let map: BTreeMap<String, String> = Query::from("a=1&b=2").parse().unwrap();
        assert_eq!(map["a"], "1");
        let map: BTreeMap<String, Vec<String>> = Query::from("a=1&a=2").parse().unwrap();
        assert_eq!(map["a"], ["1", "2"]);
    }
}
