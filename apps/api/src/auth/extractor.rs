use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::cookie::CookieJar;

use super::{
    sessions::{SESSION_COOKIE, find_user_by_session},
    user::SessionUser,
};
use crate::{error::AppError, state::AppState};

pub struct CurrentUser(pub SessionUser);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let jar = 
        CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(SESSION_COOKIE)
            .map(|c| c.value().to_owned())
            .ok_or_else(AppError::unauthorized)?;
        let user = find_user_by_session(&state.db, &token)
            .await?
            .ok_or_else(AppError::unauthorized)?;
        Ok(CurrentUser(user))
    }
}
