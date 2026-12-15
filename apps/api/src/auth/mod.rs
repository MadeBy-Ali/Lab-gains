//! Accounts and sign-in. Kept in its own module so it can become a shared Lab login service later.
//!
//! Yours to write (each has a test file in tests/ that says exactly what it must do):
//!   step 1  password.rs   hash and check passwords (argon2id)
//!   step 2  sessions.rs   create, find and delete sessions
//!   step 3  routes.rs     POST /api/auth/register
//!   step 4  extractor.rs  CurrentUser, plus GET /me and POST /logout in routes.rs
//!   step 5  routes.rs     POST /api/auth/login

pub mod extractor;
pub mod password;
pub mod routes;
pub mod sessions;
pub mod user;
