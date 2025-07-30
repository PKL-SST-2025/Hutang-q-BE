mod db;
mod models;
mod routes;
mod utils;

use axum::{
    extract::Extension,
    routing::{post, get},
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
        .route("/api/hello", get(routes::auth::hello))
        .route("/api/signup", post(routes::auth::signup))
        .route("/api/signin", post(routes::auth::signin))
        .layer(Extension(pool))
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