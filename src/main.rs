use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqlitePoolOptions, FromRow, SqlitePool};
use std::env;
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
}

#[derive(Debug, Serialize, FromRow)]
struct Equipment {
    id: i64,
    name: String,
    brand: Option<String>,
    serial_no: Option<String>,
    category: String,
    in_use: bool,
    purchasing_date: Option<String>,
    warranty_till_date: Option<String>,
    purchasing_shop: Option<String>,
    remarks: Option<String>,
}

#[derive(Debug, Serialize)]
struct EquipmentResponse {
    #[serde(flatten)]
    item: Equipment,
    warranty_status: &'static str,
    days_left: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct CreateEquipment {
    name: String,
    brand: Option<String>,
    serial_no: Option<String>,
    category: String,
    in_use: Option<bool>,
    purchasing_date: Option<String>,
    warranty_till_date: Option<String>, // YYYY-MM-DD
    purchasing_shop: Option<String>,
    remarks: Option<String>,
}

fn calc_warranty(till_str: &Option<String>) -> (&'static str, Option<i64>) {
    let Some(s) = till_str else {
        return ("unknown", None);
    };
    let Ok(till) = NaiveDate::parse_from_str(s, "%Y-%m-%d") else {
        return ("invalid_date", None);
    };
    let today = Utc::now().date_naive();
    let days = (till - today).num_days();
    let status = if days < 0 {
        "expired"
    } else if days <= 30 {
        "expiring_soon"
    } else {
        "active"
    };
    (status, Some(days))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    // 預設放在 /data/inventory.db（對應 Longhorn PVC 掛載點）
    let db_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite:///data/inventory.db?mode=rwc".to_string());

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await
        .expect("Failed to connect to SQLite");

    // 啟用 WAL 模式與自動建立資料表
    sqlx::query("PRAGMA journal_mode = WAL;")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS equipment (
            id                 INTEGER PRIMARY KEY AUTOINCREMENT,
            name               TEXT NOT NULL,
            brand              TEXT,
            serial_no          TEXT UNIQUE,
            category           TEXT NOT NULL,
            in_use             BOOLEAN NOT NULL DEFAULT 1,
            purchasing_date    TEXT,
            warranty_till_date TEXT,
            purchasing_shop    TEXT,
            remarks            TEXT
        );
        "#,
    )
    .execute(&pool)
    .await
    .expect("Failed to initialize schema");

    let state = AppState { pool };

    let app = Router::new()
        .route("/", get(|| async { Html(include_str!("index.html")) }))
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/equipment", get(list_equipment).post(create_equipment))
        .route("/api/equipment/{id}", get(get_equipment).delete(delete_equipment))
        .with_state(state);

    let addr = "0.0.0.0:3000";
    tracing::info!("Listening on http://{}", addr);
    let listener = TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn list_equipment(State(state): State<AppState>) -> impl IntoResponse {
    let rows = sqlx::query_as::<_, Equipment>("SELECT * FROM equipment ORDER BY id DESC")
        .fetch_all(&state.pool)
        .await;

    match rows {
        Ok(items) => {
            let res: Vec<EquipmentResponse> = items
                .into_iter()
                .map(|item| {
                    let (warranty_status, days_left) = calc_warranty(&item.warranty_till_date);
                    EquipmentResponse {
                        item,
                        warranty_status,
                        days_left,
                    }
                })
                .collect();
            (StatusCode::OK, Json(res)).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_equipment(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let row = sqlx::query_as::<_, Equipment>("SELECT * FROM equipment WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await;

    match row {
        Ok(Some(item)) => {
            let (warranty_status, days_left) = calc_warranty(&item.warranty_till_date);
            (
                StatusCode::OK,
                Json(EquipmentResponse {
                    item,
                    warranty_status,
                    days_left,
                }),
            )
                .into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn create_equipment(
    State(state): State<AppState>,
    Json(payload): Json<CreateEquipment>,
) -> impl IntoResponse {
    let res = sqlx::query(
        r#"
        INSERT INTO equipment (name, brand, serial_no, category, in_use, purchasing_date, warranty_till_date, purchasing_shop, remarks)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&payload.name)
    .bind(&payload.brand)
    .bind(&payload.serial_no)
    .bind(&payload.category)
    .bind(payload.in_use.unwrap_or(true))
    .bind(&payload.purchasing_date)
    .bind(&payload.warranty_till_date)
    .bind(&payload.purchasing_shop)
    .bind(&payload.remarks)
    .execute(&state.pool)
    .await;

    match res {
        Ok(done) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "id": done.last_insert_rowid() })),
        )
            .into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

async fn delete_equipment(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    match sqlx::query("DELETE FROM equipment WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await
    {
        Ok(done) if done.rows_affected() > 0 => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}