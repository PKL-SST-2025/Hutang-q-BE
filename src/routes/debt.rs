// routes/debt.rs - Enhanced with chart data endpoints
use axum::{
    extract::{Json, Extension, Path, Query},
    http::{StatusCode, HeaderMap},
    response::Json as ResponseJson,
};
use crate::models::debt::{CreateDebt, Debt};
use crate::utils::jwt::decode_jwt;
use sqlx::PgPool;
use serde_json::json;
use serde::{Deserialize, Serialize};
use chrono::{Utc, Duration, Datelike};

// Stats struct untuk response - UPDATED dengan field yang lebih jelas
#[derive(Serialize, Debug)]
pub struct DebtStats {
    pub utang: i64,      // Total utang yang belum dibayar (unchecked)
    pub piutang: i64,    // Total piutang yang belum diterima (unchecked)
    pub total: i64,      // Net total (piutang - utang)
}

#[derive(Serialize, Debug)]
pub struct YearlyActivityData {
    pub year: String,
    pub utang: i64,
    pub piutang: i64,
}

// Weekly Activity Data
#[derive(Serialize, Debug)]
pub struct WeeklyActivityData {
    pub day: String,
    pub utang: i64,
    pub piutang: i64,
    pub date: String,
}

// Balance History Data
#[derive(Serialize, Debug)]
pub struct BalanceHistoryData {
    pub month: String,
    pub balance: i64,
    pub utang_total: i64,
    pub piutang_total: i64,
    pub year: i32,
}

// Query parameters for chart data
#[derive(Deserialize, Debug)]
pub struct ChartQuery {
    pub days: Option<i32>,  // For weekly activity (default: 7)
    pub months: Option<i32>, // For balance history (default: 6)
}

// Helper function untuk extract bearer token dari headers
fn extract_bearer_token(headers: &HeaderMap) -> Option<String> {
    headers.get("authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|auth_header| {
            if auth_header.starts_with("Bearer ") {
                Some(auth_header[7..].to_string())
            } else {
                None
            }
        })
}

pub async fn get_yearly_activity(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
    Query(params): Query<ChartQuery>,
) -> Result<ResponseJson<Vec<YearlyActivityData>>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("GET /api/debts/yearly-activity called");
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    let years = params.months.unwrap_or(3); // Use months param for years count
    let mut activity_data = Vec::new();
    let current_year = Utc::now().year();

    // Get data for the last N years
    for i in (0..years).rev() {
        let target_year = current_year - i;

        // Get utang for this year
        let utang_total = sqlx::query_scalar::<_, Option<i64>>(
            r#"
            SELECT COALESCE(SUM(amount), 0)::bigint
            FROM debts 
            WHERE user_id = $1 AND type = 'Utang' 
            AND EXTRACT(YEAR FROM date) = $2
            "#
        )
        .bind(user_id)
        .bind(target_year)
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            println!("Database error getting yearly utang: {:?}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ResponseJson(json!({"error": "Failed to fetch yearly activity"}))
            )
        })?
        .unwrap_or(0);

        // Get piutang for this year
        let piutang_total = sqlx::query_scalar::<_, Option<i64>>(
            r#"
            SELECT COALESCE(SUM(amount), 0)::bigint
            FROM debts 
            WHERE user_id = $1 AND type = 'Meminjamkan' 
            AND EXTRACT(YEAR FROM date) = $2
            "#
        )
        .bind(user_id)
        .bind(target_year)
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            println!("Database error getting yearly piutang: {:?}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ResponseJson(json!({"error": "Failed to fetch yearly activity"}))
            )
        })?
        .unwrap_or(0);

        activity_data.push(YearlyActivityData {
            year: target_year.to_string(),
            utang: utang_total,
            piutang: piutang_total,
        });
    }

    println!("Yearly activity data generated: {} years", activity_data.len());
    Ok(ResponseJson(activity_data))
}

// Validation helper
fn validate_debt_type(debt_type: &str) -> Result<(), &'static str> {
    match debt_type {
        "Utang" | "Meminjamkan" => Ok(()),
        _ => Err("Type must be 'Utang' or 'Meminjamkan'")
    }
}

fn validate_amount(amount: i32) -> Result<(), &'static str> {
    if amount > 0 {
        Ok(())
    } else {
        Err("Amount must be greater than 0")
    }
}

// CREATE: Menambah debt baru
pub async fn create_debt(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
    Json(payload): Json<CreateDebt>,
) -> Result<ResponseJson<Debt>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("POST /api/debts called with payload: {:?}", payload);
    
    // Validation
    if let Err(msg) = validate_debt_type(&payload.type_) {
        return Err((
            StatusCode::BAD_REQUEST,
            ResponseJson(json!({"error": msg}))
        ));
    }
    
    if let Err(msg) = validate_amount(payload.amount) {
        return Err((
            StatusCode::BAD_REQUEST,
            ResponseJson(json!({"error": msg}))
        ));
    }
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing or invalid authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|e| {
        println!("JWT decode error: {:?}", e);
        (
            StatusCode::UNAUTHORIZED,
            ResponseJson(json!({"error": "Invalid token"}))
        )
    })?;

    let debt = sqlx::query_as::<_, Debt>(
        r#"
        INSERT INTO debts (user_id, name, type, method, date, amount)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING *
        "#
    )
    .bind(user_id)
    .bind(payload.name)
    .bind(payload.type_)
    .bind(payload.method)
    .bind(payload.date)
    .bind(payload.amount)
    .fetch_one(&pool)
    .await
    .map_err(|e| {
        println!("Database error: {:?}", e);
        match e {
            sqlx::Error::Database(db_err) => {
                if db_err.constraint().is_some() {
                    (
                        StatusCode::BAD_REQUEST,
                        ResponseJson(json!({"error": "Data constraint violation"}))
                    )
                } else {
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        ResponseJson(json!({"error": "Database error"}))
                    )
                }
            }
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ResponseJson(json!({"error": "Internal server error"}))
            )
        }
    })?;

    println!("Debt created successfully: {:?}", debt);
    Ok(ResponseJson(debt))
}

// READ: Mengambil semua debts
pub async fn get_debts(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
) -> Result<ResponseJson<Vec<Debt>>, (StatusCode, ResponseJson<serde_json::Value>)> {
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    let debts = sqlx::query_as::<_, Debt>(
        r#"
        SELECT * FROM debts WHERE user_id = $1 ORDER BY date DESC
        "#
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        println!("Database error getting debts: {:?}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ResponseJson(json!({"error": "Failed to fetch debts"}))
        )
    })?;

    Ok(ResponseJson(debts))
}

// NEW: READ RECENT: Mengambil 5 transaksi terbaru untuk dashboard
pub async fn get_recent_debts(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
) -> Result<ResponseJson<Vec<Debt>>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("GET /api/debts/recent called");
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    let recent_debts = sqlx::query_as::<_, Debt>(
        r#"
        SELECT * FROM debts 
        WHERE user_id = $1 
        ORDER BY created_at DESC, date DESC 
        LIMIT 5
        "#
    )
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        println!("Database error getting recent debts: {:?}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ResponseJson(json!({"error": "Failed to fetch recent debts"}))
        )
    })?;

    println!("Recent debts fetched successfully: {} items", recent_debts.len());
    Ok(ResponseJson(recent_debts))
}

// NEW: Weekly Activity Chart Data
pub async fn get_weekly_activity(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
    Query(params): Query<ChartQuery>,
) -> Result<ResponseJson<Vec<WeeklyActivityData>>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("GET /api/debts/weekly-activity called");
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    let days = params.days.unwrap_or(7);
    let mut activity_data = Vec::new();

    // Get data for the last N days
    for i in (0..days).rev() {
        let target_date = Utc::now().naive_utc().date() - Duration::days(i as i64);
        let day_name = match target_date.weekday() {
            chrono::Weekday::Mon => "Mon",
            chrono::Weekday::Tue => "Tue", 
            chrono::Weekday::Wed => "Wed",
            chrono::Weekday::Thu => "Thu",
            chrono::Weekday::Fri => "Fri",
            chrono::Weekday::Sat => "Sat",
            chrono::Weekday::Sun => "Sun",
        }.to_string();

        // Get utang for this day
        let utang_total = sqlx::query_scalar::<_, Option<i64>>(
            r#"
            SELECT COALESCE(SUM(amount), 0)::bigint
            FROM debts 
            WHERE user_id = $1 AND type = 'Utang' AND DATE(date) = $2
            "#
        )
        .bind(user_id)
        .bind(target_date)
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            println!("Database error getting weekly utang: {:?}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ResponseJson(json!({"error": "Failed to fetch weekly activity"}))
            )
        })?
        .unwrap_or(0);

        // Get piutang for this day
        let piutang_total = sqlx::query_scalar::<_, Option<i64>>(
            r#"
            SELECT COALESCE(SUM(amount), 0)::bigint
            FROM debts 
            WHERE user_id = $1 AND type = 'Meminjamkan' AND DATE(date) = $2
            "#
        )
        .bind(user_id)
        .bind(target_date)
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            println!("Database error getting weekly piutang: {:?}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ResponseJson(json!({"error": "Failed to fetch weekly activity"}))
            )
        })?
        .unwrap_or(0);

        activity_data.push(WeeklyActivityData {
            day: day_name,
            utang: utang_total,
            piutang: piutang_total,
            date: target_date.to_string(),
        });
    }

    println!("Weekly activity data generated: {} days", activity_data.len());
    Ok(ResponseJson(activity_data))
}

// NEW: Balance History Chart Data
pub async fn get_balance_history(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
    Query(params): Query<ChartQuery>,
) -> Result<ResponseJson<Vec<BalanceHistoryData>>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("GET /api/debts/balance-history called");
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    let months = params.months.unwrap_or(6);
    let mut balance_data = Vec::new();

    // Get data for the last N months
    for i in (0..months).rev() {
        let target_date = Utc::now().naive_utc().date();
        let target_month = target_date.month0() as i32 - i;
        let (year, month) = if target_month < 0 {
            (target_date.year() - 1, (target_month + 12) as u32)
        } else {
            (target_date.year(), target_month as u32)
        };

        let month_name = match month {
            0 => "Jan", 1 => "Feb", 2 => "Mar", 3 => "Apr",
            4 => "May", 5 => "Jun", 6 => "Jul", 7 => "Aug", 
            8 => "Sep", 9 => "Oct", 10 => "Nov", 11 => "Dec",
            _ => "Unknown"
        }.to_string();

        // Get cumulative utang up to end of this month (unchecked only)
        let utang_total = sqlx::query_scalar::<_, Option<i64>>(
            r#"
            SELECT COALESCE(SUM(amount), 0)::bigint
            FROM debts 
            WHERE user_id = $1 AND type = 'Utang' AND is_checked = false
            AND EXTRACT(YEAR FROM date) <= $2 
            AND EXTRACT(MONTH FROM date) <= $3
            "#
        )
        .bind(user_id)
        .bind(year)
        .bind((month + 1) as i32)
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            println!("Database error getting balance history utang: {:?}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ResponseJson(json!({"error": "Failed to fetch balance history"}))
            )
        })?
        .unwrap_or(0);

        // Get cumulative piutang up to end of this month (unchecked only)
        let piutang_total = sqlx::query_scalar::<_, Option<i64>>(
            r#"
            SELECT COALESCE(SUM(amount), 0)::bigint
            FROM debts 
            WHERE user_id = $1 AND type = 'Meminjamkan' AND is_checked = false
            AND EXTRACT(YEAR FROM date) <= $2 
            AND EXTRACT(MONTH FROM date) <= $3
            "#
        )
        .bind(user_id)
        .bind(year)
        .bind((month + 1) as i32)
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            println!("Database error getting balance history piutang: {:?}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ResponseJson(json!({"error": "Failed to fetch balance history"}))
            )
        })?
        .unwrap_or(0);

        let balance = piutang_total - utang_total;

        balance_data.push(BalanceHistoryData {
            month: month_name,
            balance,
            utang_total,
            piutang_total,
            year,
        });
    }

    println!("Balance history data generated: {} months", balance_data.len());
    Ok(ResponseJson(balance_data))
}

// DELETE: Menghapus debt
pub async fn delete_debt(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
    Path(debt_id): Path<i32>,
) -> Result<ResponseJson<serde_json::Value>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("DELETE /api/debts/{} called", debt_id);
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    // Cek apakah debt exists dan belong to user
    let existing_debt = sqlx::query_as::<_, Debt>(
        "SELECT * FROM debts WHERE id = $1 AND user_id = $2"
    )
    .bind(debt_id)
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        println!("Database error checking debt: {:?}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ResponseJson(json!({"error": "Database error"}))
        )
    })?;

    if existing_debt.is_none() {
        return Err((
            StatusCode::NOT_FOUND,
            ResponseJson(json!({"error": "Debt not found or you don't have permission"}))
        ));
    }

    // Delete debt
    let result = sqlx::query(
        "DELETE FROM debts WHERE id = $1 AND user_id = $2"
    )
    .bind(debt_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .map_err(|e| {
        println!("Database error deleting debt: {:?}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ResponseJson(json!({"error": "Failed to delete debt"}))
        )
    })?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            ResponseJson(json!({"error": "Debt not found"}))
        ));
    }

    println!("Debt {} deleted successfully", debt_id);
    Ok(ResponseJson(json!({
        "message": "Debt deleted successfully",
        "id": debt_id
    })))
}

// TOGGLE: Mengubah status is_checked debt
pub async fn toggle_debt(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
    Path(debt_id): Path<i32>,
) -> Result<ResponseJson<Debt>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("PUT /api/debts/{}/toggle called", debt_id);
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    // Toggle is_checked status
    let updated_debt = sqlx::query_as::<_, Debt>(
        r#"
        UPDATE debts 
        SET is_checked = NOT is_checked
        WHERE id = $1 AND user_id = $2
        RETURNING *
        "#
    )
    .bind(debt_id)
    .bind(user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        println!("Database error toggling debt: {:?}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ResponseJson(json!({"error": "Failed to update debt status"}))
        )
    })?;

    match updated_debt {
        Some(debt) => {
            println!("Debt {} status toggled to: {}", debt_id, debt.is_checked);
            Ok(ResponseJson(debt))
        }
        None => Err((
            StatusCode::NOT_FOUND,
            ResponseJson(json!({"error": "Debt not found or you don't have permission"}))
        ))
    }
}

// STATS: Mengambil statistik debt (utang, piutang, total) - FIXED IMPLEMENTATION
pub async fn get_debt_stats(
    Extension(pool): Extension<PgPool>,
    headers: HeaderMap,
) -> Result<ResponseJson<DebtStats>, (StatusCode, ResponseJson<serde_json::Value>)> {
    println!("GET /api/debts/stats called");
    
    let token = extract_bearer_token(&headers).ok_or((
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Missing authorization header"}))
    ))?;
    
    let user_id = decode_jwt(&token).map_err(|_| (
        StatusCode::UNAUTHORIZED,
        ResponseJson(json!({"error": "Invalid token"}))
    ))?;

    // FIXED: Use separate queries with explicit type handling
    let utang_total = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(SUM(amount), 0)::bigint 
        FROM debts 
        WHERE user_id = $1 AND type = 'Utang' AND is_checked = false
        "#
    )
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| {
        println!("Database error getting utang stats: {:?}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ResponseJson(json!({"error": "Failed to fetch utang statistics"}))
        )
    })?;

    let piutang_total = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT COALESCE(SUM(amount), 0)::bigint 
        FROM debts 
        WHERE user_id = $1 AND type = 'Meminjamkan' AND is_checked = false
        "#
    )
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| {
        println!("Database error getting piutang stats: {:?}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ResponseJson(json!({"error": "Failed to fetch piutang statistics"}))
        )
    })?;

    // Calculate net total (piutang - utang)
    let total = piutang_total - utang_total;

    let stats = DebtStats {
        utang: utang_total,
        piutang: piutang_total,
        total,
    };

    println!("Stats calculated successfully: {:?}", stats);
    Ok(ResponseJson(stats))
}