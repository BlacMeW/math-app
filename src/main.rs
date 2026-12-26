use std::sync::Arc;

use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tower_http::services::ServeDir;

mod db;
mod generator;

use db::Db;
use generator::{Difficulty, Question};

#[derive(Clone)]
pub(crate) struct AppState {
    db: Arc<Db>,
}

#[derive(Deserialize)]
struct NewQuestionReq {
    difficulty: Option<String>,
}

#[derive(Serialize)]
struct NewQuestionResp {
    question: Question,
}

#[derive(Deserialize)]
struct AnswerReq {
    /// The equation the student was solving (echoed back for the log).
    prompt: String,
    difficulty: String,
    answer: i64,
    /// Correct value of x; graded server-side.
    correct_answer: i64,
}

#[derive(Serialize)]
struct AnswerResp {
    correct: bool,
    stats: db::Stats,
}

async fn new_question(
    State(_state): State<AppState>,
    Json(req): Json<NewQuestionReq>,
) -> impl IntoResponse {
    let difficulty = req
        .difficulty
        .as_deref()
        .and_then(Difficulty::parse)
        .unwrap_or(Difficulty::Easy);
    Json(NewQuestionResp {
        question: generator::generate(difficulty),
    })
}

async fn answer(State(state): State<AppState>, Json(req): Json<AnswerReq>) -> impl IntoResponse {
    let difficulty = match Difficulty::parse(&req.difficulty) {
        Some(d) => d,
        None => return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "unknown difficulty"}))).into_response(),
    };
    if req.correct_answer == 0 {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "missing correct_answer"}))).into_response();
    }
    if let Err(e) = state.db.record(difficulty, &req.prompt, req.correct_answer, req.answer).await {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response();
    }
    match state.db.stats().await {
        Ok(stats) => Json(AnswerResp { correct: req.answer == req.correct_answer, stats }).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}

async fn stats(State(state): State<AppState>) -> impl IntoResponse {
    match state.db.stats().await {
        Ok(stats) => Json(stats).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/question", post(new_question))
        .route("/api/answer", post(answer))
        .route("/api/stats", get(stats))
        .fallback_service(ServeDir::new("static"))
        .with_state(state)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open("sqlite://./math-app.db?mode=rwc").await?;
    let state = AppState { db: Arc::new(db) };
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("Math practice app listening on http://localhost:3000");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    async fn test_app() -> AppState {
        let db = Db::open("sqlite::memory:").await.unwrap();
        AppState { db: Arc::new(db) }
    }

    #[tokio::test]
    async fn question_endpoint_returns_easy_equation() {
        let app = router(test_app().await);
        let res = app
            .oneshot(
                Request::post("/api/question")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"difficulty":"easy"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(res.into_body(), 100_000).await.unwrap(),
        )
        .unwrap();
        let prompt = body["question"]["prompt"].as_str().unwrap();
        assert!(prompt.contains('x'));
        assert_eq!(body["question"]["answer"].as_i64().unwrap() > 0, true);
    }

    #[tokio::test]
    async fn answer_is_graded_and_stored() {
        let app = router(test_app().await);
        let res = app
            .oneshot(
                Request::post("/api/answer")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"prompt":"3x = 12","difficulty":"easy","answer":4,"correct_answer":4}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(res.into_body(), 100_000).await.unwrap(),
        )
        .unwrap();
        assert_eq!(body["correct"], true);
        assert_eq!(body["stats"]["total"], 1);
        assert_eq!(body["stats"]["accuracy_pct"], 100.0);
    }

    #[tokio::test]
    async fn bad_difficulty_is_rejected() {
        let app = router(test_app().await);
        let res = app
            .oneshot(
                Request::post("/api/answer")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"prompt":"3x = 12","difficulty":"impossible","answer":4,"correct_answer":4}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }
}
