use axum::{
    extract::{Extension, Json},
    http::StatusCode,
    response::IntoResponse,
};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use argon2::password_hash::{SaltString, PasswordHash, rand_core::OsRng};
use jsonwebtoken::{encode, EncodingKey, Header};
use serde::{Serialize, Deserialize};
use std::env;
use chrono::{Utc, Duration};

use crate::{
    db::DbPool,
    models::user::{SignupPayload, SigninPayload, User},
};

// JWT Claims structure - HARUS sama dengan yang di utils/jwt.rs
#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: i32,    // user_id
    exp: usize,  // expiration time
}

#[derive(Serialize)]
struct TokenResponse {
    token: String,
    user_id: i32,
    message: String,
}

pub async fn hello() -> impl IntoResponse {
    "Hello from backend"
}

pub async fn signup(
    Extension(pool): Extension<DbPool>,
    Json(payload): Json<SignupPayload>,
) -> impl IntoResponse {
    println!("=== SIGNUP DEBUG ===");
    println!("Username: {}", payload.username);
    println!("Email: {}", payload.email);
    
    // Buat salt dan hash password
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();

    let password_hash = match argon2.hash_password(payload.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(e) => {
            println!("Password hash error: {:?}", e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to hash password").into_response();
        }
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
        Ok(user) => {
            println!("User created successfully: ID={}", user.id);
            (StatusCode::CREATED, Json(user)).into_response()
        },
        Err(e) => {
            eprintln!("❌ Error inserting user: {:?}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Error creating user").into_response()
        }
    }
}

pub async fn signin(
    Extension(pool): Extension<DbPool>,
    Json(payload): Json<SigninPayload>,
) -> impl IntoResponse {
    println!("=== SIGNIN DEBUG ===");
    println!("Email: {}", payload.email);
    
    // Ambil JWT_SECRET dari environment
    let jwt_secret = match env::var("JWT_SECRET") {
        Ok(secret) => {
            println!("JWT_SECRET loaded: {}", secret);
            secret
        },
        Err(_) => {
            println!("JWT_SECRET not found!");
            return (StatusCode::INTERNAL_SERVER_ERROR, "JWT configuration error").into_response();
        }
    };
    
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
            println!("User found: ID={}, Email={}", user.id, user.email);
            
            let parsed_hash = PasswordHash::new(&user.password_hash);
            let argon2 = Argon2::default();

            let is_valid = parsed_hash
                .map(|hash| argon2.verify_password(payload.password.as_bytes(), &hash).is_ok())
                .unwrap_or(false);

            if !is_valid {
                println!("Invalid password for user: {}", user.email);
                return (StatusCode::UNAUTHORIZED, "Invalid credentials").into_response();
            }

            println!("Password valid for user: {}", user.email);

            // Create JWT claims dengan struktur yang benar
            let exp = (Utc::now() + Duration::hours(24)).timestamp() as usize;
            let claims = Claims {
                sub: user.id,  // user_id
                exp,
            };

            println!("Creating JWT with claims: {:?}", claims);

            // Create token menggunakan JWT_SECRET dari environment
            let token = match encode(
                &Header::default(),
                &claims,
                &EncodingKey::from_secret(jwt_secret.as_bytes()),
            ) {
                Ok(token) => {
                    println!("JWT created successfully: {}", token);
                    token
                },
                Err(e) => {
                    println!("JWT creation error: {:?}", e);
                    return (StatusCode::INTERNAL_SERVER_ERROR, "Token creation failed").into_response();
                }
            };

            (StatusCode::OK, Json(TokenResponse { 
                token,
                user_id: user.id,
                message: "Login successful".to_string(),
            })).into_response()
        }
        Err(e) => {
            println!("User not found or database error: {:?}", e);
            (StatusCode::UNAUTHORIZED, "Invalid credentials").into_response()
        }
    }
}