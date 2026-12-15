//! (Yours, after profile.) The daily log under /api/checkins. Spec arrives with step 7.

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
