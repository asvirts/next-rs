//! The name of the user middleware handed on.

use crate::User;

pub async fn get() -> next::Result<String> {
    let user = next::request_ext::<User>().await?;
    Ok(user.map_or_else(|| "nobody".to_owned(), |user| user.name))
}
