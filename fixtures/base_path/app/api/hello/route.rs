pub fn get(req: next::Request) -> String {
    format!("hello from {}", req.path())
}
