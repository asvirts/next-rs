use next::{View, rsx};

pub fn page(params: super::Params) -> impl View {
    rsx! { h1 { {params.slug} } }
}
