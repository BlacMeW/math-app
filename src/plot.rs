//! Server-side Matplotlib plot rendering.
//!
//! Renders a [`VisualPayload`] to a PNG by invoking `scripts/plot.py` with
//! the project venv interpreter (`.venv/bin/python3`). PNGs are cached under
//! `target/plots/` keyed by the sha256 of the payload JSON, so repeat draws
//! are free. If Python/matplotlib is unavailable the route returns 503 and
//! the frontend falls back to its built-in canvas renderer.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use axum::{
    extract::{Json, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use std::hash::{Hash, Hasher};

use crate::{solution::VisualPayload, AppState};

/// Set once we've detected matplotlib is missing, so we can fast-fail.
static MATPLOTLIB_MISSING: AtomicBool = AtomicBool::new(false);

fn plots_dir() -> PathBuf {
    PathBuf::from("target/plots")
}

fn python_bin() -> PathBuf {
    PathBuf::from(".venv/bin/python3")
}

fn payload_hash(payload: &VisualPayload) -> String {
    // VisualPayload serializes deterministically (field order fixed), so the
    // JSON string is a stable cache key. FNV-1a via std's DefaultHasher keeps
    // us dependency-free.
    let json = serde_json::to_string(payload).unwrap_or_default();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    json.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Check venv python + matplotlib once at startup; log the result.
pub fn init() {
    let ok = Command::new(python_bin())
        .args(["-c", "import matplotlib"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("Plot renderer: matplotlib via .venv/bin/python3");
    } else {
        MATPLOTLIB_MISSING.store(true, Ordering::Relaxed);
        println!(
            "Plot renderer: unavailable (create venv + install matplotlib \
             to enable server-side plots: python3 -m venv .venv && \
             .venv/bin/pip install matplotlib)"
        );
    }
}

pub(crate) async fn plot(State(_state): State<AppState>, Json(payload): Json<VisualPayload>) -> Response {
    if MATPLOTLIB_MISSING.load(Ordering::Relaxed) {
        return (StatusCode::SERVICE_UNAVAILABLE, "matplotlib unavailable").into_response();
    }

    let hash = payload_hash(&payload);
    let png_path = plots_dir().join(format!("{hash}.png"));

    // Serve from cache when fresh enough (render < 2 min ago), to avoid
    // re-paying interpreter startup on resize-triggered redraws.
    let cached = std::fs::metadata(&png_path).ok().is_some_and(|m| {
        m.modified()
            .map(|t| {
                t.elapsed()
                    .map(|e| e.as_secs() < 120)
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    });

    if !cached {
        let json = match serde_json::to_string(&payload) {
            Ok(j) => j,
            Err(_) => {
                return (StatusCode::BAD_REQUEST, "invalid payload").into_response();
            }
        };
        if let Err(e) = std::fs::create_dir_all(plots_dir()) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("could not create plots dir: {e}"),
            )
                .into_response();
        }
        let out = Command::new(python_bin())
            .arg("scripts/plot.py")
            .arg(&json)
            .arg(&png_path)
            .output();
        match out {
            Ok(o) if o.status.success() => {}
            Ok(o) => {
                let stderr = String::from_utf8_lossy(&o.stderr);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("plot.py failed: {stderr}"),
                )
                    .into_response();
            }
            Err(e) => {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    format!("python unavailable: {e}"),
                )
                    .into_response();
            }
        }
    }

    match std::fs::read(&png_path) {
        Ok(bytes) => (
            [(header::CONTENT_TYPE, "image/png")],
            [(header::CACHE_CONTROL, "no-store")],
            bytes,
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("could not read png: {e}"),
        )
            .into_response(),
    }
}
