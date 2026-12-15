//! (Yours, after auth.) GET/PUT /api/profile — the saved calculator inputs. Spec arrives with step 6.

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
}
