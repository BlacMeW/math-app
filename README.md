# Math App

Offline algebra & calculus practice web app for students, with a built-in **Nanbeige4.3-3B** offline LLM for AI-generated questions, hints, explanations, and an "Ask AI" chat.

- **Backend**: Rust + [axum](https://github.com/tokio-rs/axum) + [sqlx](https://github.com/launchbadge/sqlx) (SQLite)
- **AI**: [llama-cpp-2](https://github.com/utilityai/llama-cpp-2-rs) running Nanbeige4.3-3B (GGUF, Q4_K_M) **in-process**, fully offline
- **Frontend**: Single-file vanilla JS + [KaTeX](https://katex.org/) for visual math rendering (vendored, no CDN)
- **No internet required at runtime** — everything (model, math fonts, scripts) is local

## Features

| Feature | Description |
|---|---|
| 📚 12 topics × 3 difficulties | Algebra, Derivatives, Limits, Integrals, Linear Algebra, Vectors, Sequences, Optimization, Probability, Systems of equations, Trigonometry, Polynomials × easy / medium / hard |
| 🤖 AI question generation | Nanbeige4.3-3B generates questions; automatic rule-based fallback when the model is missing |
| ✅ Server-side grading | Answers are graded on the server (not manipulable from the browser) |
| 📊 Progress tracking | Stats (total, correct, streak) persisted in SQLite |
| 💡 Hints & explanations | Context-aware hints and worked explanations per question |
| 💬 "Ask AI" chat | Free-form math questions answered by the local model |
| ⚡ Streaming answers | Chat, hints and explanations stream token-by-token via SSE |
| 🖼️ Interactive plots | Zoom in/out/reset on generated graphs, rendered on canvas |
| 📈 Graphing calculator | Type any `f(x)` (GeoGebra-style) and see it plotted instantly — hover readout, drag to pan, scroll to zoom. Parsed by a small built-in expression parser; runs entirely in the browser |
| 💭 Quick-prompt bubbles | One-tap starter questions per topic (prediction-style bubbles) |
| 🎨 Redraw as a teacher | Tell the AI what's unclear and it redraws the visual explanation |
| 🔽 Model download guidance | In-app banner with download link + status endpoint |
| 🔢 Visual math rendering | LaTeX notation rendered visually with KaTeX, XSS-safe |
| 📴 Fully offline | No CDN, no telemetry; works on a disconnected machine |
| 👨‍🎓 Multiple student profiles | Create, rename and delete profiles; stats, review queue and past exams are tracked per profile. Requests carry an `X-Profile-Id` header (defaults to profile 1). |
| ⭐ Saved questions | Tap ☆ on any practice question to save it (tap again to remove). Per-profile saved list with topic/difficulty filters, 500-char notes (stored and shown verbatim, XSS-safe), and a "Practice saved" mode that re-practices saved questions with answers counting toward normal stats. The star and saved panel are hidden during exams. |

All question answers are **integers**, which keeps grading simple and unambiguous.

## Quick Start (အမြန်စတင်နည်း)

### Prerequisites

- **Rust** toolchain (edition 2021) — install via [rustup](https://rustup.rs/)
- **C/C++ build tools** for compiling llama.cpp from source:
  - macOS: `xcode-select --install`
  - Linux: `build-essential` + `cmake` (e.g. `sudo apt install build-essential cmake`)

### Clone & run

```bash
# 1. Clone the repo
git clone https://github.com/BlacMeW/math-app.git
cd math-app

# 2. Build (first build takes a few minutes — llama.cpp compiles from source)
cargo build --release

# 3. Run
./target/release/math-app

# 4. Open http://localhost:3000 in your browser
```

> **Note:** The app works immediately **without** the AI model — question
> generation falls back to the built-in rule-based generator. To enable the
> offline LLM, add the model file as described in [Model Setup](#model-setup).

The server binds the first free port starting at **3000** (tries 3000–3100). If 3000 is busy, check the startup log for the actual port.

## Model Setup

The offline AI features use **Nanbeige4.3-3B** quantized to **Q4_K_M GGUF** (~2.6 GB).

1. Download the **Q4_K_M** GGUF file from
   [huggingface.co/Nanbeige/Nanbeige4.3-3B-GGUF](https://huggingface.co/Nanbeige/Nanbeige4.3-3B-GGUF)
2. Save it in the project folder as:
   ```
   models/nanbeige4.3-3b-q4_k_m.gguf
   ```
   Or point to a custom location with the environment variable:
   ```bash
   export NANBEIGE_MODEL_PATH=/path/to/your/model.gguf
   ./target/release/math-app
   ```
3. Restart the app and refresh the page.

> [!NOTE]
> The `models/` directory is gitignored — the 2.6 GB model file is **never** committed.

### Checking model status

```bash
curl http://localhost:3000/api/llm/status
```

```json
{ "available": true, "model_path": ".../models/nanbeige4.3-3b-q4_k_m.gguf", "message": "..." }
```

If `available` is `false`, the app is running in rule-based fallback mode (still fully usable for practice). The in-app banner also shows download instructions.

> [!IMPORTANT]
> The model loads on a dedicated background worker thread. The first AI request
> may take a while (model load + first-token latency); subsequent requests are
> faster. If the load fails for any reason, requests transparently fall back to
> the rule-based generator.

## Running & Building

### Prerequisites

- **Rust** toolchain (edition 2021) — install via [rustup](https://rustup.rs/)
- **C/C++ build tools** for compiling llama.cpp:
  - macOS: `xcode-select --install` (clang is bundled with Xcode CLT)
  - Linux: `build-essential` + `cmake` (e.g. `sudo apt install build-essential cmake`)

### Commands

```bash
cargo build            # debug build
cargo build --release  # optimized build (recommended for daily use)
cargo run              # build + run (debug)
cargo test             # run the test suite
cargo fmt              # format code
cargo clippy           # lint
```

The SQLite database `math-app.db` is created automatically in the project root on first run (`mode=rwc`). Delete it to reset all progress.

## API Reference

All request/response bodies are JSON. Static frontend files are served from `static/`.

| Method | Endpoint | Body | Description |
|---|---|---|---|
| POST | `/api/question` | `{"difficulty": "easy\|medium\|hard", "topic": "<topic>"}` | Rule-based question generation (12 topics, see below) |
| POST | `/api/llm/question` | same as above | LLM-generated question; returns `{"question", "source": "llm"\|"fallback"}` |
| POST | `/api/llm/chat` | `{"prompt": "..."}` (max 2000 chars) | Free-form "Ask AI" chat; returns `{"answer", "source"}` |
| POST | `/api/llm/chat/stream` | `{"prompt": "..."}` | Same chat, streamed as SSE (`text/event-stream`) |
| GET | `/api/llm/status` | — | `{"available", "model_path", "message"}` |
| POST | `/api/llm/redraw` | `{"question" (≤2000 chars), "unclear" (≤500 chars), "topic?", "difficulty?"}` | Teacher-style visual redraw; returns `{"visual", "source": "llm"}` |
| POST | `/api/hint` | `{"prompt", "hint?", "topic?", "difficulty?"}` | Generate a hint for the current question |
| POST | `/api/hint/stream` | same as above | Hint streamed as SSE |
| POST | `/api/explain` | `{"prompt", "correct_answer"}` | Explanation with the correct answer |
| POST | `/api/explain/stream` | same as above | Explanation streamed as SSE |
| POST | `/api/answer` | `{"prompt", "user_answer", ...}` | Grade the answer, record to DB; returns `{"correct", "stats"}` |
| POST | `/api/plot` | plot request body | Generate plot data for graphing |
| GET | `/api/stats` | — | Aggregate progress statistics |
| GET | `/api/profiles` | — | List all student profiles |
| POST | `/api/profiles` | `{"name": "..."}` (1–30 chars) | Create a profile; returns 409 if the name already exists, 400 if `name` is missing |
| PATCH | `/api/profiles/{id}` | `{"name": "..."}` (1–30 chars) | Rename a profile; returns 409 on duplicate, 400 on missing name |
| DELETE | `/api/profiles/{id}` | — | Delete a profile; profile 1 cannot be deleted |
| POST | `/api/saved` | `{"topic", "difficulty", "prompt", "answer"}` | Toggle a question's saved state for the profile; returns `{"question", "saved"}` |
| GET | `/api/saved` | — (query: `topic?`, `difficulty?`) | List the profile's saved questions; returns `{"items": [{id, topic, difficulty, prompt, note}]}` |
| PATCH | `/api/saved/{id}` | `{"note"}` (≤500 chars, or `null` to clear) | Set/clear a saved question's note; returns 400 when too long, 404 when unknown |
| GET | `/api/saved/next` | — | Next saved question to re-practice; returns `{"question"}`, or 404 when nothing is saved |
| POST | `/api/saved/answer` | `{"id", "answer"}` | Grade a saved-practice answer and record it to stats; returns `{"correct", "stats"}` |

All data endpoints accept an optional `X-Profile-Id` request header to scope data to a specific profile. When the header is missing the request defaults to profile 1. A non-numeric value returns **400**; a numeric but unknown profile ID returns **404**.

Valid `topic` values (12): `algebra`, `derivatives`, `limits`, `integrals`, `linear_algebra`, `vectors`, `sequences`, `optimization`, `probability`, `systems`, `trig`, `polynomials`.

Defaults: `topic` = `algebra`, `difficulty` = `easy`. All answers are integers.

Example:

```bash
curl -s -X POST http://localhost:3000/api/llm/question \
  -H "Content-Type: application/json" \
  -d '{"difficulty":"medium","topic":"derivatives"}'
```

## Project Layout

```
math-app/
├── src/
│   ├── main.rs        # axum router, request handlers, server bootstrap
│   ├── llm.rs         # LlmClient — llama-cpp-2 worker thread, env config, fallback signaling
│   ├── generator.rs   # rule-based algebra question generator
│   ├── calculus.rs    # rule-based derivatives / limits / integrals generator (LaTeX prompts)
│   ├── topics.rs      # rule-based generators for the 8 extended topics
│   ├── solution.rs    # visual payloads (plot data) for solutions & redraws
│   ├── plot.rs        # plot/graph generation helpers
│   └── db.rs          # SQLite persistence (sqlx)
├── static/
│   ├── index.html     # single-file frontend (vanilla JS, XSS-safe math rendering)
│   └── katex/         # vendored KaTeX JS/CSS + woff2 fonts (offline)
├── models/            # GGUF model files (gitignored)
├── tests/             # integration tests
├── math-app.db        # SQLite database (gitignored, auto-created)
└── Cargo.toml
```

## Testing

```bash
cargo test
```

39 tests cover the rule-based generators (algebra + calculus + the 8 extended topics), visual payloads / redraw validation, grading logic, statistics, and API handlers. All tests must pass before merging changes.

> [!TIP]
> `cargo clippy` currently reports known dead-code warnings for
> `WorkerOutput` / `WorkerInput::Shutdown` in `src/llm.rs` — these are expected
> and part of the worker-thread lifecycle scaffolding.

## Development Guidelines

Conventions to keep the codebase healthy:

1. **Keep it offline.** No CDN links, no external HTTP calls at runtime. Any new asset (JS, CSS, fonts) must be vendored into `static/`.
2. **XSS-safe math rendering.** The frontend `setMath()` helper sets `textContent` first, then runs `renderMathInElement` with `throwOnError: false`. Never insert user/LLM-controlled strings via `innerHTML`.
3. **Integer answers only.** Grading is exact-match on integers. If you add question types, keep answers integer-valued.
4. **Preserve API contracts.** Existing request/response shapes are relied on by the frontend and tests — extend, don't break.
5. **Cache-bust static assets.** When changing files referenced by `index.html` (e.g. KaTeX paths), bump the `?v=N` query suffix so browsers pick up the new version.
6. **Fallback must always work.** Any new AI feature needs a rule-based fallback path so the app degrades gracefully when the model file is absent.
7. **Never commit model files or the database.** `models/` and `math-app.db*` are gitignored — keep them that way.
8. **Run `cargo test` and `cargo fmt`** before committing.

## Troubleshooting

| Problem | Fix |
|---|---|
| Port 3000 already in use | The app auto-increments up to 3100; check the startup log line for the actual port. Kill stale servers with `lsof -ti:3000 | xargs kill` if desired. |
| UI doesn't reflect changes after an update | Hard-refresh the browser (`Cmd+Shift+R` on macOS, `Ctrl+Shift+R` on Linux) to bypass cached static files. |
| "Model not found" banner | See [Model Setup](#model-setup). Download the GGUF and restart the app. |
| AI answers always come from `fallback` | Model file missing or failed to load — check `/api/llm/status` and the server log. |
| First AI request is slow | Expected: the model loads lazily on a background thread; later requests are faster. |
| Build fails compiling llama.cpp | Install C/C++ toolchain (`xcode-select --install` on macOS, `build-essential` + `cmake` on Linux). |

## License

Personal/educational project. Check the Nanbeige4.3-3B model's own license on Hugging Face before redistributing the model file.
