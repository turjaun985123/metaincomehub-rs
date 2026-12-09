mod framing;
mod handle_inertia_requests;
mod telegram_gate;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use framing::telegram_framing;
pub use handle_inertia_requests::HandleInertiaRequests;
pub use telegram_gate::{ban_check, telegram_check};

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
