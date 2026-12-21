use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, put},
};

use chrono::{Duration, NaiveDate, Utc};
use serde::{Serialize, Deserialize};

use crate::{
    auth::extractor::CurrentUser,
    error::{AppError, JsonBody},
    profile::in_range,
    state::AppState
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_checkins))
        .route("/{day}", put(
            put_checkin).delete(
                delete_checkin
        ))
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CheckinInput {
    #[schema(example = 62.5)]
    weight_kg: Option<f64>,
    #[schema(example = 2700)]
    calories: Option<i32>,
    #[schema(example = 130)]
    protein_g: Option<i32>,
    #[schema(example = "leg day")]
    note: Option<String>,
}

#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Checkin {
    day: NaiveDate,
    weight_kg: Option<f64>,
    calories: Option<i32>,
    protein_g: Option<i32>,
    note: Option<String>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CheckinResponse {
    checkin: Checkin,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CheckinList {
    checkins: Vec<Checkin>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub(crate) struct ListQuery {
    from: Option<String>,
    to: Option<String>,
}

pub(crate) fn user_today(timezone: &str) -> NaiveDate {
    let tz: chrono_tz::Tz = timezone.parse().unwrap_or(chrono_tz::Asia::Jakarta);
    Utc::now().with_timezone(&tz).date_naive()
}

fn parse_day(path: &str, value: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
    .map_err(|_| AppError::invalid(path, "use a date like 2026-12-15"))
}

#[utoipa::path(get, path = "/api/checkins", tag = "checkins", security(("session" = [])), params(ListQuery), responses (
    (status = 200, description = "Your days, oldest first", body = CheckinList),
    (status = 400, description = "Bad range", body = crate::error::InvalidBody),
    (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
))]
pub(crate) async fn list_checkins(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Query(q): Query<ListQuery>
) -> Result<Json<CheckinList>, AppError> {
    let to = match q.to {
        Some(s) => parse_day("to", &s)?,
        None => user_today(&user.timezone),
    };
    let from = match q.from {
        Some(s) => parse_day("from", &s)?,
        None => to - Duration::days(29),
    };
    if from > to {
        return Err(AppError::invalid("from", "must be on or before `to`"));
    }
    if (to - from).num_days() > 366 {
        return Err(AppError::invalid("to", "at most 366 days at a time"));
    }
    let checkins = sqlx::query_as::<_, Checkin>(
        "select day, weight_kg, calories, protein_g, note from checkins where user_id = $1 and day between $2 and $3 order by day",
    )
    .bind(user.id)
    .bind(from)
    .bind(to)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(CheckinList {checkins}))
}

/// Log a day (today or yesterday)
///
/// Replaces that day's entry. Only today or yesterday, in your own timezone, can be logged.
#[utoipa::path(put, path = "/api/checkins/{day}", tag = "checkins", security(("session" = [])),
    params(("day" = String, Path, description = "YYYY-MM-DD, today or yesterday")),
    request_body = CheckinInput,
    responses(
        (status = 200, description = "Logged", body = CheckinResponse),
        (status = 400, description = "Not today or yesterday, nothing to log, or a value out of range", body = crate::error::InvalidBody),
        (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
))]
pub(crate) async fn put_checkin(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(day): Path<String>,
    JsonBody(body): JsonBody<CheckinInput>,
) -> Result<Json<CheckinResponse>, AppError> {
    let day = parse_day("day", &day)?;
    let today = user_today(&user.timezone);
    if day != today && day != today - Duration::days(1) {
        return Err(AppError::invalid("day", "only today or yesterday can be logged"));
    }
    if body.weight_kg.is_none() && body.calories.is_none() && body.protein_g.is_none() && body.note.is_none() {
        return Err(AppError::invalid("body", "log at least one value"));
    }
    if let Some(w) = body.weight_kg {
        in_range("weightKg", w, 35.0, 200.0)?;
    }
    if let Some(c) = body.calories {
        in_range("calories", c, 0, 15000)?;
    }
    if let Some(p) = body.protein_g {
        in_range("proteinG", p, 0, 1000)?;
    }
    if let Some(n) = &body.note
        && n.chars().count() > 280
    {
        return Err(AppError::invalid("note", "at most 280 characters"));
    }

    let checkin = sqlx::query_as::<_, Checkin>(
        "insert into checkins (user_id, day, weight_kg, calories, protein_g, note)
         values ($1, $2, $3, $4, $5, $6)
         on conflict (user_id, day) do update set
           weight_kg = excluded.weight_kg, calories = excluded.calories,
           protein_g = excluded.protein_g, note = excluded.note, updated_at = now()
         returning day, weight_kg, calories, protein_g, note",
    )
    .bind(user.id)
    .bind(day)
    .bind(body.weight_kg)
    .bind(body.calories)
    .bind(body.protein_g)
    .bind(&body.note)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(CheckinResponse { checkin }))
}

/// Remove a day
#[utoipa::path(delete, path = "/api/checkins/{day}", tag = "checkins", security(("session" = [])),
    params(("day" = String, Path, description = "YYYY-MM-DD")),
    responses(
        (status = 204, description = "Removed (or was never there)"),
        (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
))]
pub(crate) async fn delete_checkin(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(day): Path<String>,
) -> Result<StatusCode, AppError> {
    let day = parse_day("day", &day)?;
    sqlx::query("delete from checkins where user_id = $1 and day = $2")
        .bind(user.id)
        .bind(day)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
