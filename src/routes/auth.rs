use axum::{
    extract::{Extension, Json},
    http::StatusCode,
    response::IntoResponse,
};
use sqlx::query_as;
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use argon2::password_hash::{SaltString, PasswordHash, rand_core::OsRng};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde::Serialize;

use crate::{
    db::DbPool,
    models::user::{SignupPayload, SigninPayload, User},
};

pub async fn hello() -> impl IntoResponse {
    "Hello from backend"
}

pub async fn signup(
    Extension(pool): Extension<DbPool>,
    Json(payload): Json<SignupPayload>,
) -> impl IntoResponse {
    // Buat salt dan hash password
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();

    let password_hash = match argon2.hash_password(payload.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to hash password").into_response(),
    };

    // Simpan user ke database
    let result = sqlx::query_as!(
        User,
        r#"INSERT INTO users (username, email, password_hash) VALUES ($1, $2, $3) RETURNING id, username, email, password_hash"#,
        payload.username,
        payload.email,
        password_hash
    )
    .fetch_one(&pool)
    .await;

    match result {
        Ok(user) => (StatusCode::CREATED, Json(user)).into_response(),
        Err(e) => {
    eprintln!("❌ Error inserting user: {:?}", e); // cetak ke terminal
    (StatusCode::INTERNAL_SERVER_ERROR, "Error creating user").into_response()
}

    }
}

#[derive(Serialize)]
struct TokenResponse {
    token: String,
}

pub async fn signin(
    Extension(pool): Extension<DbPool>,
    Json(payload): Json<SigninPayload>,
) -> impl IntoResponse {
    let result = sqlx::query_as!(
        User,
        r#"
        SELECT id, username, email, password_hash FROM users WHERE email = $1
        "#,
        payload.email
    )
    .fetch_one(&pool)
    .await;

    match result {
        Ok(user) => {
            let parsed_hash = PasswordHash::new(&user.password_hash);
            let argon2 = Argon2::default();

            let is_valid = parsed_hash
                .map(|hash| argon2.verify_password(payload.password.as_bytes(), &hash).is_ok())
                .unwrap_or(false);

            if !is_valid {
                return (StatusCode::UNAUTHORIZED, "Invalid credentials").into_response();
            }

            let token = encode(
                &Header::default(),
                &user,
                &EncodingKey::from_secret(b"secretkey123"),
            )
            .unwrap();

            (StatusCode::OK, Json(TokenResponse { token })).into_response()
        }
        Err(_) => (StatusCode::UNAUTHORIZED, "Invalid credentials").into_response(),
    }
}
