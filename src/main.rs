mod db;
mod models;
mod routes;
mod utils;

use axum::{
    extract::Extension,
    routing::{post, get, put, delete},
    Router,
};
use dotenvy::dotenv;
use tower_http::cors::{CorsLayer, Any};
use sqlx::postgres::PgPoolOptions;
use std::{env, net::SocketAddr};
use tower_http::services::{ServeDir, ServeFile};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();
    
    let database_url = env::var("DATABASE_URL")?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;
    
    let serve_dir = ServeDir::new("../fe/dist")
        .not_found_service(ServeFile::new("../fe/dist/index.html"));
    
    let app = Router::new()
        // Auth routes
        .route("/api/hello", get(routes::auth::hello))
        .route("/api/signup", post(routes::auth::signup))
        .route("/api/signin", post(routes::auth::signin))
        
        // User settings routes (menggunakan JWT auth)
        .route("/api/user/settings", get(routes::usersettings::get_user_settings))
        .route("/api/user/settings", put(routes::usersettings::update_user_settings))
        
        // Admin routes atau self-management (menggunakan path parameter)
        .route("/api/admin/user/:id", put(routes::usersettings::update_user))
        .route("/api/admin/user/:id", delete(routes::usersettings::delete_user))
        
        // Debt routes (CRUD for debts) - ENHANCED with chart endpoints
        .route("/api/debts", post(routes::debt::create_debt))
        .route("/api/debts", get(routes::debt::get_debts))
        .route("/api/debts/stats", get(routes::debt::get_debt_stats))        // Stats endpoint
        .route("/api/debts/recent", get(routes::debt::get_recent_debts))     // Recent transactions
        .route("/api/debts/weekly-activity", get(routes::debt::get_weekly_activity)) // NEW: Weekly activity chart
        .route("/api/debts/yearly-activity", get(routes::debt::get_yearly_activity)) // NEW: Yearly activity chart
        .route("/api/debts/balance-history", get(routes::debt::get_balance_history)) // NEW: Balance history chart
        .route("/api/debts/:id", delete(routes::debt::delete_debt))          // Delete debt
        .route("/api/debts/:id/toggle", put(routes::debt::toggle_debt))      // Toggle debt status
        
        .layer(Extension(pool.clone()))
        .nest_service("/", serve_dir)
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );
    
    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚀 Listening on http://{}", addr);
    axum::serve(tokio::net::TcpListener::bind(addr).await?, app).await?;
    Ok(())
}