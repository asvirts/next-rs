//! The parsed document's normalised `Display` works with `insta` snapshots.

#[next_test::test]
async fn the_home_page_matches_its_snapshot() {
    let app = next_test::app!();
    insta::assert_snapshot!(app.get("/").await.html());
}
