use axum::{Json, Router, extract::State, routing::get};
use chrono::NaiveDate;
use serde::Serialize;

use crate::{auth::extractor::CurrentUser, error::AppError, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_stats))
}

#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Stats {
    /// Your today, in your timezone.
    today: NaiveDate,
    #[schema(example = 12)]
    current_streak: i32,
    #[schema(example = 21)]
    best_streak: i32,
    #[schema(example = 64)]
    total_days: i32,
    #[schema(example = 27)]
    days_logged30: i32,
    /// daysLogged30 out of 30, as a whole percent.
    #[schema(example = 90)]
    consistency: i32,
    logged_today: bool,
    last_logged: Option<NaiveDate>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct StatsResponse {
    stats: Stats,
}

/// Your streaks and consistency
#[utoipa::path(get, path = "/api/stats", tag = "stats", security(("session" = [])), responses(
    (status = 200, description = "Your numbers", body = StatsResponse),
    (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
))]
pub(crate) async fn get_stats(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<StatsResponse>, AppError> {
        let stats = sqlx::query_as::<_, Stats>(
        "select today, current_streak, best_streak, total_days, days_logged30, consistency,
                last_logged is not distinct from today as logged_today, last_logged
           from user_streaks where user_id = $1",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(StatsResponse { stats }))
}