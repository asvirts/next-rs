//! PROTOTYPE, throwaway: "How RSX reads in practice" (asvirts/next-rs#9).
//! Placeholder server action so LikeButton has something to call.
//! Its real declaration shape (attribute name, file placement, errors) belongs to
//! the "Server actions" ticket.

use next::prelude::*;

#[server]
pub async fn like_post(post_id: u64) -> Result<u32> {
    let likes = crate::db::increment_likes(post_id).await?;
    revalidate_path(Route::BlogPost { slug: crate::db::slug_of(post_id).await? });
    Ok(likes)
}
