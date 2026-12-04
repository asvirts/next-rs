//! A fixture app with a `middleware.rs` and no `MATCHER`, so it runs on
//! every request but `public/` files and `/_next/…`: each of its four
//! outcomes, the errors it can return, what it can reach, and `req.kind()`.

next::app!();
