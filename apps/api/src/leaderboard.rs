use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;

use crate::{error::AppError, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_leaderboard))
}

#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    #[schema(example = 1)]
    rank: i32,
    #[schema(example = "Ali")]
    display_name: String,
    #[schema(example = 12)]
    current_streak: i32,
    #[schema(example = 21)]
    best_streak: i32,
    #[schema(example = 90)]
    consistency: i32,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct LeaderboardResponse {
    leaderboard: Vec<Entry>,
}

/// The leaderboard
///
/// Public. The top 50 live streaks among people who opted in. Ties on streak are broken by
/// days logged in the last 30; exact ties share a rank.
#[utoipa::path(get, path = "/api/leaderboard", tag = "leaderboard", responses(
    (status = 200, description = "Top 50, best first", body = LeaderboardResponse),
))]
pub(crate) async fn get_leaderboard(State(state): State<AppState>) -> Result<Json<LeaderboardResponse>, AppError> {
    let leaderboard = sqlx::query_as::<_, Entry>(
        "select rank() over (order by s.current_streak desc, s.days_logged30 desc)::int as rank,
                u.display_name, s.current_streak, s.best_streak, s.consistency
           from user_streaks s
           join users u on u.id = s.user_id
          where u.show_on_leaderboard and s.current_streak > 0
          order by rank, u.display_name
          limit 50",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(LeaderboardResponse { leaderboard }))
}