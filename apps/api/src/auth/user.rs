//! (Mine.) What "a user" looks like inside the API and what it looks like in a JSON response.

use serde::Serialize;
use uuid::Uuid;

/// The signed-in user, as handlers see it. Never holds the password hash.
/// `sqlx::FromRow` lets a query map a row straight into this struct by column name.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct SessionUser {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub timezone: String,
}

/// The user as the API sends it: { "id", "username", "displayName", "email" }.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicUser {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
}

impl From<&SessionUser> for PublicUser {
    fn from(u: &SessionUser) -> Self {
        PublicUser { id: u.id, username: u.username.clone(), display_name: u.display_name.clone(), email: u.email.clone() }
    }
}
