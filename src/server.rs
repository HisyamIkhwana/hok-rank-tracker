use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::assets;
use crate::model::{save_state, PublicState, SharedState};

pub const PORT: u16 = 3030;
pub const URL: &str = "http://127.0.0.1:3030";

#[derive(Clone)]
struct ServerState {
    shared: SharedState,
}

#[derive(Deserialize)]
struct ResultInput {
    win: bool,
    delta: i32,
}

#[derive(Deserialize)]
struct PeakInput {
    /// Either a signed delta to add, or an absolute `points` value.
    #[serde(default)]
    delta: Option<i32>,
    #[serde(default)]
    points: Option<i64>,
}

#[derive(Deserialize)]
struct ModeInput {
    mode: String,
}

pub fn start(shared: SharedState) {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("failed to build tokio runtime");
        runtime.block_on(async move {
            let state = ServerState { shared };
            let app = Router::new()
                .route("/", get(overlay))
                .route("/api/state", get(get_state))
                .route("/api/result", post(post_result))
                .route("/api/reset", post(reset_state))
                .route("/api/peak", post(post_peak))
                .route("/api/mode", post(post_mode))
                .route("/assets/ranks/{slug}", get(badge))
                .with_state(state);

            let addr = format!("127.0.0.1:{}", PORT);
            let listener = tokio::net::TcpListener::bind(&addr)
                .await
                .expect("failed to bind local server");
            axum::serve(listener, app).await.expect("server failed");
        });
    });
}

fn no_store() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers
}

async fn overlay() -> impl IntoResponse {
    let mut headers = no_store();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    (headers, include_str!("../overlay/index.html"))
}

async fn get_state(State(server): State<ServerState>) -> impl IntoResponse {
    let snapshot: PublicState = server.shared.read().unwrap().public();
    (no_store(), Json(snapshot))
}

async fn post_result(
    State(server): State<ServerState>,
    Json(input): Json<ResultInput>,
) -> impl IntoResponse {
    let snapshot = {
        let mut state = server.shared.write().unwrap();
        state.apply(input.win, input.delta);
        save_state(&state);
        state.public()
    };
    (no_store(), Json(snapshot))
}

async fn reset_state(State(server): State<ServerState>) -> impl IntoResponse {
    let snapshot = {
        let mut state = server.shared.write().unwrap();
        state.reset_stats();
        save_state(&state);
        state.public()
    };
    (no_store(), Json(snapshot))
}

async fn post_peak(
    State(server): State<ServerState>,
    Json(input): Json<PeakInput>,
) -> impl IntoResponse {
    let snapshot = {
        let mut state = server.shared.write().unwrap();
        if let Some(points) = input.points {
            state.set_peak_points(points);
        } else if let Some(delta) = input.delta {
            state.apply_peak(delta);
        }
        save_state(&state);
        state.public()
    };
    (no_store(), Json(snapshot))
}

async fn post_mode(
    State(server): State<ServerState>,
    Json(input): Json<ModeInput>,
) -> impl IntoResponse {
    let snapshot = {
        let mut state = server.shared.write().unwrap();
        state.set_mode(&input.mode);
        save_state(&state);
        state.public()
    };
    (no_store(), Json(snapshot))
}

async fn badge(Path(slug): Path<String>) -> impl IntoResponse {
    match assets::badge_png(&slug) {
        Some(bytes) => {
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            );
            (headers, bytes).into_response()
        }
        None => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}
