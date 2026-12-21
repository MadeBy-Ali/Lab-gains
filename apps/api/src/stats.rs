use axum::{Json, Router, extract::State, routing::get};
use chrono::NaiveDate;
use serde::Serialize;

use crate::{auth::extractor::CurrentUser, checkins::user_today, error::AppError, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_stats))
}

#[derive(Serialize, utoipa::ToSchema)]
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

#[derive(sqlx::FromRow)]
struct Row {
    current_streak: i32,
    best_streak: i32,
    total_days: i32,
    days_logged30: i32,
    last_logged: Option<NaiveDate>,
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
    let today = user_today(&user.timezone);

    let row = sqlx::query_as::<_, Row>(
        "with days as (
           select day from checkins where user_id = $1 and day <= $2
         ),
         runs as (
           select max(day) as last_day, count(*)::int as len
             from (select day, day - (row_number() over (order by day))::int as grp from days) d
            group by grp
         )
         select
           coalesce((select len from runs where last_day >= $2 - 1), 0)        as current_streak,
           coalesce((select max(len) from runs), 0)                             as best_streak,
           (select count(*) from days)::int                                     as total_days,
           (select count(*) from days where day > $2 - 30)::int                 as days_logged30,
           (select max(day) from days)                                          as last_logged",
    )
    .bind(user.id)
    .bind(today)
    .fetch_one(&state.db)
    .await?;

    let consistency = (f64::from(row.days_logged30) * 100.0 / 30.0).round() as i32;

    Ok(Json(StatsResponse {
        stats: Stats {
            today,
            current_streak: row.current_streak,
            best_streak: row.best_streak,
            total_days: row.total_days,
            days_logged30: row.days_logged30,
            consistency,
            logged_today: row.last_logged == Some(today),
            last_logged: row.last_logged,
        },
    }))
}