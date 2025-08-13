// routes/usersettings.rs

use axum::{
    extract::{Path, Json, Extension},
    http::StatusCode,
};
use axum_extra::extract::TypedHeader;
use axum_extra::headers::{Authorization, authorization::Bearer};
use serde_json::json;
use sqlx::PgPool;
use bcrypt;

use crate::utils::jwt::decode_jwt;
use crate::models::usersettings::{UpdateUserSettings, UserDataResponse};

pub async fn get_user_settings(
    Extension(pool): Extension<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<UserDataResponse>, (StatusCode, String)> {
    // Debug: Print the received token
    println!("Received token: {}", auth.token());
    
    // Decode JWT token untuk mendapatkan user_id
    let user_id = match decode_jwt(auth.token()) {
        Ok(user_id) => {
            println!("Successfully decoded token, user_id: {}", user_id);
            user_id
        },
        Err(err) => {
            println!("JWT decode error: {:?}", err);
            println!("Token that failed: {}", auth.token());
            return Err((StatusCode::UNAUTHORIZED, format!("Invalid token: {}", err)));
        }
    };

    println!("Fetching user settings for user_id: {}", user_id);

    let row = sqlx::query_as!(
        UserDataResponse,
        r#"
        SELECT
            full_name,
            email,
            date_of_birth,
            address,
            city,
            postal_code,
            country
        FROM users
        WHERE id = $1
        "#,
        user_id
    )
    .fetch_one(&pool)
    .await
    .map_err(|err| {
        println!("Database error: {:?}", err);
        match err {
            sqlx::Error::RowNotFound => {
                (StatusCode::NOT_FOUND, "User not found".to_string())
            }
            _ => {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Database error: {}", err),
                )
            }
        }
    })?;

    Ok(Json(row))
}

pub async fn update_user(
    Path(id): Path<i32>,
    Extension(pool): Extension<PgPool>,
    Json(payload): Json<UpdateUserSettings>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    println!("Updating user with ID: {}", id);
    
    let mut tx = pool.begin().await.map_err(|e| {
        println!("Transaction begin error: {:?}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, format!("DB transaction error: {}", e))
    })?;

    // Hash password jika ada
    let password_hash = if let Some(pass) = &payload.password {
        Some(bcrypt::hash(pass, bcrypt::DEFAULT_COST).map_err(|e| {
            println!("Password hash error: {:?}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Password hash error: {}", e))
        })?)
    } else {
        None
    };

    // Update basic user information
    sqlx::query(
        r#"
        UPDATE users
        SET full_name = COALESCE($1, full_name),
            date_of_birth = COALESCE($2, date_of_birth),
            address = COALESCE($3, address),
            city = COALESCE($4, city),
            postal_code = COALESCE($5, postal_code),
            country = COALESCE($6, country)
        WHERE id = $7
        "#
    )
    .bind(&payload.full_name)
    .bind(&payload.date_of_birth)
    .bind(&payload.address)
    .bind(&payload.city)
    .bind(&payload.postal_code)
    .bind(&payload.country)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        println!("Update settings error: {:?}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, format!("Update settings failed: {}", e))
    })?;

    // Update email and password if provided
    if payload.email.is_some() || password_hash.is_some() {
        sqlx::query(
            r#"
            UPDATE users
            SET email = COALESCE($1, email),
                password_hash = COALESCE($2, password_hash)
            WHERE id = $3
            "#
        )
        .bind(&payload.email)
        .bind(&password_hash)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            println!("Update credentials error: {:?}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Update credentials failed: {}", e))
        })?;
    }

    tx.commit().await.map_err(|e| {
        println!("Transaction commit error: {:?}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, format!("Transaction commit error: {}", e))
    })?;

    Ok(Json(json!({
        "status": "success",
        "message": "User settings updated successfully"
    })))
}

pub async fn delete_user(
    Path(id): Path<i32>,
    Extension(pool): Extension<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    // Verify JWT token
    let user_id = match decode_jwt(auth.token()) {
        Ok(user_id) => user_id,
        Err(_) => return Err((StatusCode::UNAUTHORIZED, "Invalid token".to_string())),
    };

    // Ensure user can only delete their own account or implement admin check
    if user_id != id {
        return Err((StatusCode::FORBIDDEN, "Cannot delete other user's account".to_string()));
    }

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|e| {
            println!("Delete user error: {:?}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Delete user failed: {}", e))
        })?;

    Ok(Json(json!({ 
        "status": "success",
        "message": "User deleted successfully" 
    })))
}

pub async fn update_user_settings(
    Extension(pool): Extension<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Json(payload): Json<UpdateUserSettings>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    // Decode JWT untuk mendapatkan user_id
    let user_id = match decode_jwt(auth.token()) {
        Ok(user_id) => user_id,
        Err(err) => {
            println!("JWT decode error: {:?}", err);
            return Err((StatusCode::UNAUTHORIZED, "Invalid token".to_string()));
        }
    };

    println!("Updating user settings for user_id: {}", user_id);

    let mut tx = pool.begin().await.map_err(|e| {
        println!("Transaction begin error: {:?}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, format!("DB transaction error: {}", e))
    })?;

    // Hash password jika ada
    let password_hash = if let Some(pass) = &payload.password {
        Some(bcrypt::hash(pass, bcrypt::DEFAULT_COST).map_err(|e| {
            println!("Password hash error: {:?}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, format!("Password hash error: {}", e))
        })?)
    } else {
        None
    };

    sqlx::query(
        r#"
        UPDATE users
        SET 
            full_name = COALESCE($1, full_name),
            date_of_birth = COALESCE($2, date_of_birth),
            address = COALESCE($3, address),
            city = COALESCE($4, city),
            postal_code = COALESCE($5, postal_code),
            country = COALESCE($6, country),
            email = COALESCE($7, email),
            password_hash = COALESCE($8, password_hash)
        WHERE id = $9
        "#
    )
    .bind(&payload.full_name)
    .bind(&payload.date_of_birth)
    .bind(&payload.address)
    .bind(&payload.city)
    .bind(&payload.postal_code)
    .bind(&payload.country)
    .bind(&payload.email)
    .bind(&password_hash) // Sekarang menggunakan hashed password
    .bind(user_id) // Sekarang user_id sudah didefinisikan
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        println!("Update failed: {:?}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, format!("Update failed: {}", e))
    })?;

    tx.commit().await.map_err(|e| {
        println!("Transaction commit error: {:?}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, format!("Transaction commit error: {}", e))
    })?;

    Ok(Json(json!({
        "status": "success",
        "message": "User settings updated successfully"
    })))
}