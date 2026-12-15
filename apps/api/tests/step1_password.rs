//! STEP 1 — src/auth/password.rs
//! Hash passwords with argon2id. Never store or log the plain password.
//! Run: cargo test --test step1_password

use gains_api::auth::password::{hash_password, verify_password};

#[test]
fn produces_an_argon2id_hash_not_the_password() {
    let hash = hash_password("correct horse battery").unwrap();
    assert!(hash.starts_with("$argon2id$"), "got: {hash}");
    assert!(!hash.contains("correct horse battery"));
}

#[test]
fn salts_every_hash_so_the_same_password_hashes_differently() {
    let a = hash_password("same password").unwrap();
    let b = hash_password("same password").unwrap();
    assert_ne!(a, b);
}

#[test]
fn accepts_the_right_password_and_rejects_a_wrong_one() {
    let hash = hash_password("correct horse battery").unwrap();
    assert!(verify_password(&hash, "correct horse battery"));
    assert!(!verify_password(&hash, "Correct horse battery"));
    assert!(!verify_password(&hash, ""));
}

#[test]
fn a_broken_hash_is_false_not_a_panic() {
    assert!(!verify_password("not-a-hash", "anything"));
}
