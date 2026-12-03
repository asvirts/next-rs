//! The dev reload script belongs to `cargo next dev` alone.

#[next_test::test]
async fn test_documents_load_no_dev_script() {
    let app = next_test::app!();
    let res = app.get("/").await;

    assert_eq!(res.status(), 200);
    assert!(res.html().select("script").is_empty(), "{}", res.text());
}
