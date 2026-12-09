use laravel::prelude::*;
use serde_json::json;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    // laravel-rust 0.3.0 answers unknown API URIs with a JSON 404
    // itself; the old explicit fallback is removed per the upgrade guide.
}
