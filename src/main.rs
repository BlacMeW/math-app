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

mod calculus;
mod db;
mod generator;

use db::Db;
use generator::{Difficulty, Question, Topic};

#[derive(Clone)]
pub(crate) struct AppState {
    db: Arc<Db>,
}

#[derive(Deserialize)]
struct NewQuestionReq {
    difficulty: Option<String>,
    /// One of algebra, derivatives, limits, integrals; defaults to algebra.
    topic: Option<String>,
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
    /// Topic the question came from; defaults to algebra.
    topic: Option<String>,
    answer: i64,
    /// Correct value; graded server-side.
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
    let topic = match req.topic.as_deref() {
        Some(t) => match Topic::parse(t) {
            Some(t) => t,
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": "unknown topic"})),
                )
                    .into_response()
            }
        },
        None => Topic::Algebra,
    };
    let question = match topic {
        Topic::Algebra => generator::generate(difficulty),
        t => calculus::generate(t, difficulty),
    };
    Json(NewQuestionResp { question }).into_response()
}

async fn answer(State(state): State<AppState>, Json(req): Json<AnswerReq>) -> impl IntoResponse {
    let difficulty = match Difficulty::parse(&req.difficulty) {
        Some(d) => d,
        None => return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "unknown difficulty"}))).into_response(),
    };
    if req.correct_answer == 0 {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "missing correct_answer"}))).into_response();
    }
    let topic = req.topic.as_deref().unwrap_or("algebra");
    if Topic::parse(topic).is_none() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "unknown topic"}))).into_response();
    }
    if let Err(e) = state.db.record(difficulty, topic, &req.prompt, req.correct_answer, req.answer).await {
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

/// Bind to the first free port starting at 3000, so a stale instance
/// on 3000 doesn't block startup with AddrInUse.
async fn bind_listener() -> std::io::Result<tokio::net::TcpListener> {
    let mut port = 3000;
    loop {
        match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            Ok(listener) => return Ok(listener),
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && port < 3100 => port += 1,
            Err(e) => return Err(e),
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open("sqlite://./math-app.db?mode=rwc").await?;
    let state = AppState { db: Arc::new(db) };
    let app = router(state);
    let listener = bind_listener().await?;
    println!("Math practice app listening on http://localhost:{}", listener.local_addr()?.port());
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

    #[tokio::test]
    async fn calculus_topic_returns_matching_question() {
        let app = router(test_app().await);
        let res = app
            .oneshot(
                Request::post("/api/question")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"difficulty":"easy","topic":"limits"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(res.into_body(), 100_000).await.unwrap(),
        )
        .unwrap();
        assert_eq!(body["question"]["topic"], "limits");
        assert!(body["question"]["prompt"].as_str().unwrap().contains("lim"));
    }

    #[tokio::test]
    async fn unknown_topic_is_rejected() {
        let app = router(test_app().await);
        let res = app
            .oneshot(
                Request::post("/api/question")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"topic":"trigonometry"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }
}
