use std::fmt::Display;

use axum::{Json,Router,extract::State, routing::get};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    auth::extractor::CurrentUser,
    error::{AppError, JsonBody},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_profile).put(put_profile))
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Sex {
    Male,
    Female,
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Experience {
    Beginner,
    Intermediate,
    Advanced   
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Units {
    Metric,
    Imperial   
}

impl Sex {
    fn as_str(&self) -> &'static str {
        match self {
            Sex::Male => "male",
            Sex::Female => "female",
        }
    }
}

impl Experience {
    fn as_str(&self) -> &'static str {
        match self {
            Experience::Beginner => "beginner",
            Experience::Intermediate => "intermediate",
            Experience::Advanced => "advanced",
        }
    }
}

impl Units {
    fn as_str(&self) -> &'static str {
        match self {
            Units::Metric => "metric",
            Units::Imperial => "imperial",
        }
    }
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all= "camelCase")]
pub(crate) struct ProfileInput {
    sex: Sex,
    #[schema(example = 26)]
    age: i32,
    #[schema(example = 62.0)]
    weight_kg: f64,
    #[schema(example = 170)]
    height_cm: i32,
    #[schema(example = 2)]
    activity: i32,
    experience: Experience,
    // 0 = gentle surplus, 1 = top of range
    #[schema(example = 0.5)]
    pace: f64,
    #[schema(example = 5.0)]
    goal_kg: f64,
    #[schema(example = 4)]
    meals: i32,
    units: Units,
}

#[derive(Serialize, sqlx::FromRow, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Profile {
    sex: String,
    age: i32,
    weight_kg: f64,
    height_cm: i32,
    activity: i32,
    experience: String,
    pace: f64,
    goal_kg: f64,
    meals: i32,
    units: String,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ProfileResponse {
    profile: Option<Profile>
}

pub(crate) fn in_range<T: PartialOrd + Display>(path: &str, value:
T, min: T, max: T) -> Result<(), AppError> {
    if value < min || value > max {
        return Err(AppError::invalid(path, &format!("must be between {min} and {max}" )))
    }
    Ok(())
}

#[utoipa::path(get, path = "/api/profile", tag = "profile",
security(("session" = [])), responses(
    (status = 200, description = "Your profile, or null if you haven't saved one", body = ProfileResponse),
    (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
))]
pub(crate) async fn get_profile(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<ProfileResponse>, AppError> {
    let profile = sqlx::query_as::<_,Profile> (
    "select sex, age, weight_kg, height_cm, activity, experience, pace, goal_kg, meals, units, updated_at from profiles where user_id = $1",)
        .bind(user.id)
        .fetch_optional(&state.db)
        .await?;
    Ok(Json(ProfileResponse {profile}))
    
}

#[utoipa::path(put, path = "/api/profile", tag = "profile",
security(("session" = [])), request_body = ProfileInput, responses(
    (status = 200, description = "Saved", body = ProfileResponse),
    (status = 400, description = "A value is outside the calculator's limits", body = crate::error::InvalidBody),
    (status = 401, description = "Not Signed In", body = crate::error::ErrorBody),
))]
pub(crate) async fn put_profile(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(body): JsonBody<ProfileInput>,
) -> Result<Json<ProfileResponse>, AppError> {
    in_range("age", body.age, 15, 80)?;
    in_range("weightKg", body.weight_kg, 35.0, 200.0)?;
    in_range("heightCm", body.height_cm, 130, 220)?;
    in_range("activity", body.activity, 0, 4)?;
    in_range("pace", body.pace, 0.0, 1.0)?;
    in_range("goalKg", body.goal_kg, 1.0, 20.0)?;
    in_range("meals", body.meals, 2, 6)?;

    let profile = sqlx::query_as::<_, Profile>(
        "insert into profiles (user_id, sex, age, weight_kg, height_cm, activity, experience, pace, goal_kg, meals, units)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         on conflict (user_id) do update set
           sex = excluded.sex, age = excluded.age, weight_kg = excluded.weight_kg, height_cm = excluded.height_cm,
           activity = excluded.activity, experience = excluded.experience, pace = excluded.pace,
           goal_kg = excluded.goal_kg, meals = excluded.meals, units = excluded.units, updated_at = now()
         returning sex, age, weight_kg, height_cm, activity, experience, pace, goal_kg, meals, units, updated_at",
    )
    .bind(user.id)
    .bind(body.sex.as_str())
    .bind(body.age)
    .bind(body.weight_kg)
    .bind(body.height_cm)
    .bind(body.activity)
    .bind(body.experience.as_str())
    .bind(body.pace)
    .bind(body.goal_kg)
    .bind(body.meals)
    .bind(body.units.as_str())
    .fetch_one(&state.db)
    .await?;
    Ok(Json(ProfileResponse { profile: Some(profile) }))
}
