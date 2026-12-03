use next::{Children, View, rsx};

pub fn layout(children: Children) -> next::Result<impl View> {
    let width: u8 = "300".parse()?;
    Ok(rsx! { div { class: "broken", data_width: width, {children} } })
}
