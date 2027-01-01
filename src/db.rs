//! SQLite persistence for student progress.
//!
//! Uses sqlx with the bundled SQLite so no system C library is required.
//! A single table `attempts` stores every graded question.

use crate::generator::{Difficulty, Topic};
use serde::Serialize;

#[derive(Clone)]
pub struct Db(pub sqlx::SqlitePool);

/// Number of correct answers needed per day to hit the daily goal.
pub const DAILY_GOAL: u64 = 10;

#[derive(Debug, Serialize)]
pub struct DailyProgress {
    pub goal: u64,
    pub total: u64,
    pub correct: u64,
}

/// Attempts per day for one day of the 7-day activity chart.
#[derive(Debug, Serialize)]
pub struct DayActivity {
    pub day: String,
    pub total: u64,
    pub correct: u64,
}

#[derive(Debug, Serialize)]
pub struct Stats {
    pub total: u64,
    pub correct: u64,
    pub accuracy_pct: f64,
    pub streak: u64,
    pub by_difficulty: Vec<DifficultyStats>,
    pub by_topic: Vec<TopicStats>,
    pub recent: Vec<AttemptRow>,
    pub daily: DailyProgress,
    pub history: Vec<DayActivity>,
}

#[derive(Debug, Serialize)]
pub struct DifficultyStats {
    pub difficulty: Difficulty,
    pub total: u64,
    pub correct: u64,
    pub accuracy_pct: f64,
}

#[derive(Debug, Serialize)]
pub struct TopicStats {
    pub topic: String,
    pub total: u64,
    pub correct: u64,
    pub accuracy_pct: f64,
}

#[derive(Debug, Serialize)]
pub struct AttemptRow {
    pub id: i64,
    pub difficulty: String,
    pub topic: String,
    pub prompt: String,
    pub answer: i64,
    pub given: i64,
    pub correct: bool,
    pub created_at: String,
}

/// A card in the spaced-repetition review queue.
/// `box_level` maps to the `box` column (1-4); the Rust keyword `box`
/// cannot be used as a field name, so the SQL aliases it.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ReviewCard {
    pub id: i64,
    pub topic: String,
    pub difficulty: String,
    pub prompt: String,
    pub answer: i64,
    pub box_level: i64,
}

const REVIEW_SELECT: &str =
    "SELECT id, topic, difficulty, prompt, answer, box AS box_level FROM review_cards";

impl Db {
    /// Open (or create) the database file and run migrations.
    pub async fn open(url: &str) -> Result<Self, sqlx::Error> {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1) // one writer at a time keeps SQLite happy
            .connect(url)
            .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS attempts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                difficulty TEXT NOT NULL,
                prompt TEXT NOT NULL,
                answer INTEGER NOT NULL,
                given INTEGER NOT NULL,
                correct INTEGER NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            )",
        )
        .execute(&pool)
        .await?;
        // Idempotent migration: older databases lack the topic column.
        // Ignore the duplicate-column error so restarts are safe.
        if let Err(e) =
            sqlx::query("ALTER TABLE attempts ADD COLUMN topic TEXT NOT NULL DEFAULT 'algebra'")
                .execute(&pool)
                .await
        {
            let msg = e.to_string();
            if !msg.contains("duplicate column") {
                return Err(e);
            }
        }
        // New table for the spaced-repetition review queue.
        // CREATE TABLE IF NOT EXISTS keeps existing math-app.db files working.
        // UNIQUE(prompt, answer) stores the same prompt+answer only once.
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS review_cards (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                topic TEXT NOT NULL,
                difficulty TEXT NOT NULL,
                prompt TEXT NOT NULL,
                answer INTEGER NOT NULL,
                box INTEGER NOT NULL,
                due TEXT NOT NULL,
                UNIQUE (prompt, answer)
            )",
        )
        .execute(&pool)
        .await?;

        // Exam mode: one row per exam, one per question (lazy-generated).
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS exams (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                count INTEGER NOT NULL,
                minutes INTEGER NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                ends_at TEXT NOT NULL,
                next_difficulty TEXT NOT NULL DEFAULT 'medium'
            )",
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS exam_questions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                exam_id INTEGER NOT NULL REFERENCES exams(id),
                idx INTEGER NOT NULL,
                topic TEXT NOT NULL,
                difficulty TEXT,
                prompt TEXT,
                answer INTEGER,
                given INTEGER,
                correct INTEGER
            )",
        )
        .execute(&pool)
        .await?;
        Ok(Self(pool))
    }

    pub async fn record(
        &self,
        d: Difficulty,
        topic: &str,
        prompt: &str,
        answer: i64,
        given: i64,
        correct: bool,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO attempts (difficulty, topic, prompt, answer, given, correct)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(d_str(d))
        .bind(topic)
        .bind(prompt)
        .bind(answer)
        .bind(given)
        .bind(i64::from(correct))
        .execute(&self.0)
        .await?;
        Ok(())
    }

    /// Record a wrong answer: add the card, or reset an existing one to
    /// box 1, due now. The same prompt+answer is only stored once.
    pub async fn add_mistake(
        &self,
        topic: &str,
        difficulty: &str,
        prompt: &str,
        answer: i64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO review_cards (topic, difficulty, prompt, answer, box, due)
             VALUES (?, ?, ?, ?, 1, datetime('now'))
             ON CONFLICT(prompt, answer) DO UPDATE SET box = 1, due = datetime('now')",
        )
        .bind(topic)
        .bind(difficulty)
        .bind(prompt)
        .bind(answer)
        .execute(&self.0)
        .await?;
        Ok(())
    }

    /// The oldest card that is due now, if any.
    pub async fn review_next(&self) -> Result<Option<ReviewCard>, sqlx::Error> {
        let card = sqlx::query_as::<_, ReviewCard>(&format!(
            "{REVIEW_SELECT} WHERE due <= datetime('now')
             ORDER BY due ASC, id ASC LIMIT 1"
        ))
        .fetch_optional(&self.0)
        .await?;
        Ok(card)
    }

    /// How many cards are due now.
    pub async fn review_due_count(&self) -> Result<i64, sqlx::Error> {
        let count: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM review_cards WHERE due <= datetime('now')")
                .fetch_one(&self.0)
                .await?;
        Ok(count.0)
    }

    /// Fetch a review card by id; `None` if the id is unknown.
    pub async fn card_by_id(&self, id: i64) -> Result<Option<ReviewCard>, sqlx::Error> {
        let card = sqlx::query_as::<_, ReviewCard>(&format!("{REVIEW_SELECT} WHERE id = ?"))
            .bind(id)
            .fetch_optional(&self.0)
            .await?;
        Ok(card)
    }

    /// Grade a review answer. Returns `None` if the card id is unknown.
    /// Correct: up one box, due in 1/3/7 days for boxes 2/3/4; a correct
    /// answer in box 4 removes the card. Wrong: back to box 1, due now.
    pub async fn review_grade(
        &self,
        id: i64,
        correct: bool,
    ) -> Result<Option<ReviewCard>, sqlx::Error> {
        let card = sqlx::query_as::<_, ReviewCard>(&format!("{REVIEW_SELECT} WHERE id = ?"))
            .bind(id)
            .fetch_optional(&self.0)
            .await?;
        let Some(card) = card else {
            return Ok(None);
        };
        if correct {
            let next_box = card.box_level + 1;
            if next_box > 4 {
                sqlx::query("DELETE FROM review_cards WHERE id = ?")
                    .bind(id)
                    .execute(&self.0)
                    .await?;
            } else {
                // Boxes 2, 3, 4 become due after 1, 3, 7 days.
                let days = [1, 3, 7][next_box as usize - 2];
                sqlx::query(
                    "UPDATE review_cards SET box = ?, due = datetime('now', ?) WHERE id = ?",
                )
                .bind(next_box)
                .bind(format!("+{days} days"))
                .bind(id)
                .execute(&self.0)
                .await?;
            }
        } else {
            sqlx::query("UPDATE review_cards SET box = 1, due = datetime('now') WHERE id = ?")
                .bind(id)
                .execute(&self.0)
                .await?;
        }
        Ok(Some(card))
    }

    /// Correct answers recorded today (local day), for the daily goal bar.
    pub async fn daily_progress(&self) -> Result<DailyProgress, sqlx::Error> {
        let (total, correct) = sqlx::query_as::<_, (i64, i64)>(
            "SELECT COUNT(*), COALESCE(SUM(correct), 0) FROM attempts
             WHERE date(created_at, 'localtime') = date('now', 'localtime')",
        )
        .fetch_one(&self.0)
        .await?;
        Ok(DailyProgress {
            goal: DAILY_GOAL,
            total: total as u64,
            correct: correct as u64,
        })
    }

    /// Consecutive correct answers ending at the most recent attempt.
    pub async fn current_streak(&self) -> Result<u64, sqlx::Error> {
        let rows = sqlx::query_as::<_, (i64,)>("SELECT correct FROM attempts ORDER BY id DESC")
            .fetch_all(&self.0)
            .await?;
        let mut n = 0u64;
        for (c,) in rows {
            if c != 0 {
                n += 1;
            } else {
                break;
            }
        }
        Ok(n)
    }

    /// Attempts per day for the last 7 days (local), zero-filled, oldest first.
    pub async fn daily_activity(&self) -> Result<Vec<DayActivity>, sqlx::Error> {
        // All 7 day keys, oldest first, generated in SQL.
        let days: Vec<(String,)> = sqlx::query_as(
            "WITH RECURSIVE cnt(i) AS (
                SELECT 0 UNION ALL SELECT i + 1 FROM cnt WHERE i < 6
             )
             SELECT date('now', 'localtime', '-' || i || ' days') FROM cnt ORDER BY i DESC",
        )
        .fetch_all(&self.0)
        .await?;

        let counts = sqlx::query_as::<_, (String, i64, i64)>(
            "SELECT date(created_at, 'localtime'), COUNT(*), COALESCE(SUM(correct), 0)
             FROM attempts
             WHERE date(created_at, 'localtime') >= date('now', 'localtime', '-6 days')
             GROUP BY 1",
        )
        .fetch_all(&self.0)
        .await?;

        days.into_iter()
            .map(|(day,)| {
                let (total, correct) = counts
                    .iter()
                    .find(|(d, _, _)| *d == day)
                    .map(|(_, t, c)| (*t as u64, *c as u64))
                    .unwrap_or((0, 0));
                Ok(DayActivity {
                    day,
                    total,
                    correct,
                })
            })
            .collect()
    }

    pub async fn stats(&self) -> Result<Stats, sqlx::Error> {
        let (total, correct) = sqlx::query_as::<_, (i64, i64)>(
            "SELECT COUNT(*), COALESCE(SUM(correct), 0) FROM attempts",
        )
        .fetch_one(&self.0)
        .await?;

        let diff_rows = sqlx::query_as::<_, (String, i64, i64)>(
            "SELECT difficulty, COUNT(*), COALESCE(SUM(correct), 0)
             FROM attempts GROUP BY difficulty ORDER BY difficulty",
        )
        .fetch_all(&self.0)
        .await?;

        // Weakest topic first; ties broken by more attempts first.
        // GROUP BY only returns topics that actually have attempts.
        let topic_rows = sqlx::query_as::<_, (String, i64, i64)>(
            "SELECT topic, COUNT(*), COALESCE(SUM(correct), 0)
             FROM attempts GROUP BY topic
             ORDER BY CAST(SUM(correct) AS REAL) / COUNT(*) ASC, COUNT(*) DESC",
        )
        .fetch_all(&self.0)
        .await?;

        let recent_rows =
            sqlx::query_as::<_, (i64, String, String, String, i64, i64, i64, String)>(
                "SELECT id, difficulty, topic, prompt, answer, given, correct, created_at
             FROM attempts ORDER BY id DESC LIMIT 10",
            )
            .fetch_all(&self.0)
            .await?;

        let daily = self.daily_progress().await?;
        let streak = self.current_streak().await?;
        let history = self.daily_activity().await?;

        let total = total as u64;
        let correct = correct as u64;

        Ok(Stats {
            accuracy_pct: pct(correct, total),
            streak,
            by_difficulty: diff_rows
                .into_iter()
                .map(|(difficulty, total, correct)| DifficultyStats {
                    accuracy_pct: pct(correct as u64, total as u64),
                    correct: correct as u64,
                    difficulty: Difficulty::parse(&difficulty).unwrap_or(Difficulty::Easy),
                    total: total as u64,
                })
                .collect(),
            by_topic: topic_rows
                .into_iter()
                .map(|(topic, total, correct)| TopicStats {
                    accuracy_pct: pct(correct as u64, total as u64),
                    correct: correct as u64,
                    topic,
                    total: total as u64,
                })
                .collect(),
            correct,
            recent: recent_rows
                .into_iter()
                .map(
                    |(id, difficulty, topic, prompt, answer, given, correct, created_at)| {
                        AttemptRow {
                            answer,
                            correct: correct != 0,
                            created_at,
                            given,
                            id,
                            difficulty,
                            topic,
                            prompt,
                        }
                    },
                )
                .collect(),
            total,
            daily,
            history,
        })
    }

    // ---------- Exam mode ----------

    /// Create an exam: one question row per index, topics round-robin in the
    /// given order. Questions are generated lazily (difficulty is adaptive).
    /// `ends_at` is computed by SQL so the server clock decides the deadline.
    pub async fn create_exam(
        &self,
        topics: &[String],
        count: i64,
        minutes: i64,
    ) -> Result<i64, sqlx::Error> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO exams (count, minutes, ends_at)
             VALUES (?, ?, datetime('now', '+' || ? || ' minutes'))
             RETURNING id",
        )
        .bind(count)
        .bind(minutes)
        .bind(minutes)
        .fetch_one(&self.0)
        .await?;
        for idx in 0..count {
            sqlx::query(
                "INSERT INTO exam_questions (exam_id, idx, topic) VALUES (?, ?, ?)",
            )
            .bind(id)
            .bind(idx)
            .bind(&topics[(idx as usize) % topics.len()])
            .execute(&self.0)
            .await?;
        }
        Ok(id)
    }

    /// (count, ends_at, next_difficulty) for an exam; None if the exam is unknown.
    pub async fn exam_row(&self, id: i64) -> Result<Option<(i64, String, String)>, sqlx::Error> {
        let row = sqlx::query_as::<_, (i64, String, String)>(
            "SELECT count, ends_at, next_difficulty FROM exams WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.0)
        .await?;
        Ok(row)
    }

    /// Whether the exam's time is up (server clock decides).
    pub async fn exam_expired(&self, id: i64) -> Result<bool, sqlx::Error> {
        let expired: Option<bool> = sqlx::query_scalar(
            "SELECT datetime('now') > ends_at FROM exams WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.0)
        .await?;
        Ok(expired.unwrap_or(false))
    }

    /// The current unanswered question. If not yet generated, it is created
    /// now with the exam's adaptive difficulty. Never exposes the answer.
    pub async fn current_question(&self, exam_id: i64) -> Result<Option<ExamQ>, sqlx::Error> {
        let row: Option<(i64, String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT idx, topic, difficulty, prompt FROM exam_questions
             WHERE exam_id = ? AND correct IS NULL ORDER BY idx LIMIT 1",
        )
        .bind(exam_id)
        .fetch_optional(&self.0)
        .await?;
        let (idx, topic, difficulty, prompt) = match row {
            Some(r) => r,
            None => return Ok(None),
        };
        let prompt = match (prompt, difficulty) {
            (Some(p), Some(d)) => (d, p),
            _ => {
                let next = match self.exam_row(exam_id).await {
                    Ok(Some((_, _, nd))) => nd,
                    _ => "medium".to_string(),
                };
                let d = Difficulty::parse(&next).unwrap_or(Difficulty::Medium);
                let t = Topic::parse(&topic).unwrap_or(Topic::Algebra);
                let (q, _steps) = crate::rule_based_question_with_params(t, d);
                sqlx::query(
                    "UPDATE exam_questions SET difficulty = ?, prompt = ?, answer = ?
                     WHERE exam_id = ? AND idx = ?",
                )
                .bind(d_str(q.difficulty))
                .bind(&q.prompt)
                .bind(q.answer)
                .bind(exam_id)
                .bind(idx)
                .execute(&self.0)
                .await?;
                (d_str(q.difficulty).to_string(), q.prompt)
            }
        };
        Ok(Some(ExamQ {
            idx,
            topic,
            difficulty: prompt.0,
            prompt: prompt.1,
        }))
    }

    /// Grade an answer. Outcomes: exam unknown → Ok(None); already answered,
    /// not the current question → Ok(Some(Conflict)); otherwise graded.
    /// The caller must check expiry first (expired answers must be refused).
    pub async fn answer_question(
        &self,
        exam_id: i64,
        idx: i64,
        given: i64,
    ) -> Result<Option<AnswerOutcome>, sqlx::Error> {
        // Exam must exist.
        if self.exam_row(exam_id).await?.is_none() {
            return Ok(None);
        }
        // Current unanswered index.
        let current: Option<i64> = sqlx::query_scalar(
            "SELECT idx FROM exam_questions WHERE exam_id = ? AND correct IS NULL
             ORDER BY idx LIMIT 1",
        )
        .bind(exam_id)
        .fetch_optional(&self.0)
        .await?;
        match current {
            None => return Ok(Some(AnswerOutcome::Conflict)),
            Some(cur) if cur != idx => return Ok(Some(AnswerOutcome::Conflict)),
            Some(_) => {}
        }
        // Grade against the stored answer.
        let row: Option<(i64, String, String, String)> = sqlx::query_as(
            "SELECT answer, topic, difficulty, prompt FROM exam_questions
             WHERE exam_id = ? AND idx = ?",
        )
        .bind(exam_id)
        .bind(idx)
        .fetch_optional(&self.0)
        .await?;
        let (answer, topic, difficulty, prompt) = row.unwrap();
        let correct = given == answer;

        // Adaptive difficulty: correct steps up, wrong steps down, clamped.
        let (_, _, _prev) = self.exam_row(exam_id).await?.unwrap();
        let cur = Difficulty::parse(&difficulty).unwrap_or(Difficulty::Medium);
        let next = if correct {
            match cur {
                Difficulty::Easy => Difficulty::Medium,
                Difficulty::Medium => Difficulty::Hard,
                Difficulty::Hard => Difficulty::Hard,
            }
        } else {
            match cur {
                Difficulty::Easy => Difficulty::Easy,
                Difficulty::Medium => Difficulty::Easy,
                Difficulty::Hard => Difficulty::Medium,
            }
        };
        sqlx::query("UPDATE exams SET next_difficulty = ? WHERE id = ?")
            .bind(d_str(next))
            .bind(exam_id)
            .execute(&self.0)
            .await?;
        sqlx::query(
            "UPDATE exam_questions SET given = ?, correct = ? WHERE exam_id = ? AND idx = ?",
        )
        .bind(given)
        .bind(i64::from(correct))
        .bind(exam_id)
        .bind(idx)
        .execute(&self.0)
        .await?;

        // Done when nothing is left unanswered.
        let remaining: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM exam_questions WHERE exam_id = ? AND correct IS NULL",
        )
        .bind(exam_id)
        .fetch_one(&self.0)
        .await?;
        Ok(Some(AnswerOutcome::Graded(ExamGrade {
            correct,
            done: remaining == 0,
            topic,
            difficulty,
            prompt,
            answer,
        })))
    }

    /// Mark every unanswered question wrong (time is up).
    pub async fn finish_unanswered(&self, exam_id: i64) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE exam_questions SET correct = 0
             WHERE exam_id = ? AND correct IS NULL",
        )
        .bind(exam_id)
        .execute(&self.0)
        .await?;
        Ok(())
    }

    /// Report for a finished exam; Running while unanswered remain and time
    /// has not expired.
    pub async fn exam_report(&self, exam_id: i64) -> Result<ExamReportOutcome, sqlx::Error> {
        let rows: Vec<ExamItemRow> = sqlx::query_as(
            "SELECT idx, topic, prompt, given, answer, correct FROM exam_questions
             WHERE exam_id = ? ORDER BY idx",
        )
        .bind(exam_id)
        .fetch_all(&self.0)
        .await?;
        if rows.is_empty() {
            return Ok(ExamReportOutcome::NotFound);
        }
        let unanswered = rows.iter().filter(|r| r.correct.is_none()).count();
        let running = unanswered > 0 && !self.exam_expired(exam_id).await?;
        if running {
            return Ok(ExamReportOutcome::Running);
        }
        let total = rows.len() as u64;
        let answered = rows.iter().filter(|r| r.given.is_some()).count() as u64;
        let correct = rows
            .iter()
            .filter(|r| r.correct == Some(1))
            .count() as u64;
        let mut by_topic: Vec<TopicStat> = Vec::new();
        for r in &rows {
            match by_topic.iter_mut().find(|t| t.topic == r.topic) {
                Some(t) => {
                    t.total += 1;
                    t.correct += u64::from(r.correct == Some(1));
                }
                None => by_topic.push(TopicStat {
                    topic: r.topic.clone(),
                    total: 1,
                    correct: u64::from(r.correct == Some(1)),
                }),
            }
        }
        let items = rows
            .into_iter()
            .map(|r| ExamItem {
                idx: r.idx,
                topic: r.topic,
                prompt: r.prompt,
                given: r.given,
                answer: r.answer,
                correct: r.correct.map(|c| c != 0),
            })
            .collect();
        Ok(ExamReportOutcome::Over(ExamReport {
            total,
            answered,
            correct,
            score_pct: pct(correct, total),
            by_topic,
            items,
        }))
    }

    /// Last 10 finished exams, newest first.
    pub async fn recent_exams(&self) -> Result<Vec<ExamSummary>, sqlx::Error> {
        let rows = sqlx::query_as::<_, ExamSummary>(
            "SELECT e.id, e.count, e.created_at, e.ends_at,
                    (SELECT COUNT(*) FROM exam_questions q
                     WHERE q.exam_id = e.id AND q.correct = 1) AS correct,
                    (SELECT COUNT(*) FROM exam_questions q WHERE q.exam_id = e.id) AS total
             FROM exams e
             WHERE (NOT EXISTS (
                       SELECT 1 FROM exam_questions q
                       WHERE q.exam_id = e.id AND q.correct IS NULL))
                OR e.ends_at <= datetime('now')
             ORDER BY e.id DESC LIMIT 10",
        )
        .fetch_all(&self.0)
        .await?;
        Ok(rows)
    }
}

/// A generated exam question without the answer.
#[derive(Debug, Serialize)]
pub struct ExamQ {
    pub idx: i64,
    pub topic: String,
    pub difficulty: String,
    pub prompt: String,
}

/// Result of grading one exam answer.
pub struct ExamGrade {
    pub correct: bool,
    pub done: bool,
    pub topic: String,
    pub difficulty: String,
    pub prompt: String,
    pub answer: i64,
}

/// Outcome of [Db::answer_question] for an existing exam.
pub enum AnswerOutcome {
    /// Index already answered or not the current question → 409.
    Conflict,
    Graded(ExamGrade),
}

#[derive(sqlx::FromRow)]
struct ExamItemRow {
    idx: i64,
    topic: String,
    prompt: Option<String>,
    given: Option<i64>,
    answer: Option<i64>,
    correct: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ExamItem {
    pub idx: i64,
    pub topic: String,
    pub prompt: Option<String>,
    pub given: Option<i64>,
    pub answer: Option<i64>,
    pub correct: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct TopicStat {
    pub topic: String,
    pub total: u64,
    pub correct: u64,
}

#[derive(Debug, Serialize)]
pub struct ExamReport {
    pub total: u64,
    pub answered: u64,
    pub correct: u64,
    pub score_pct: f64,
    pub by_topic: Vec<TopicStat>,
    pub items: Vec<ExamItem>,
}

pub enum ExamReportOutcome {
    /// Unknown exam id → 404.
    NotFound,
    /// Unanswered remain and time not up → 409.
    Running,
    Over(ExamReport),
}

#[derive(sqlx::FromRow, Debug, Serialize)]
pub struct ExamSummary {
    pub id: i64,
    pub count: i64,
    pub created_at: String,
    pub ends_at: String,
    pub correct: i64,
    pub total: i64,
}

fn pct(correct: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        (correct as f64 / total as f64 * 1000.0).round() / 10.0
    }
}

fn d_str(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "easy",
        Difficulty::Medium => "medium",
        Difficulty::Hard => "hard",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn daily_progress_counts_today() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        db.record(Difficulty::Easy, "algebra", "3x = 12", 4, 4, true)
            .await
            .unwrap();
        db.record(Difficulty::Easy, "algebra", "2x = 8", 4, 5, false)
            .await
            .unwrap();
        let daily = db.daily_progress().await.unwrap();
        assert_eq!(daily.total, 2);
        assert_eq!(daily.correct, 1);
        assert_eq!(daily.goal, DAILY_GOAL);
    }

    #[tokio::test]
    async fn current_streak_counts_trailing_correct() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        // 3 correct, then a wrong, then 2 correct: streak ends at 2.
        for i in 0..3 {
            db.record(Difficulty::Easy, "algebra", &format!("q{i}"), 1, 1, true)
                .await
                .unwrap();
        }
        db.record(Difficulty::Easy, "algebra", "bad", 1, 2, false)
            .await
            .unwrap();
        for i in 0..2 {
            db.record(Difficulty::Easy, "algebra", &format!("g{i}"), 1, 1, true)
                .await
                .unwrap();
        }
        assert_eq!(db.current_streak().await.unwrap(), 2);
    }

    #[tokio::test]
    async fn daily_activity_zero_fills_seven_days() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        db.record(Difficulty::Easy, "algebra", "5+5", 10, 10, true)
            .await
            .unwrap();
        let history = db.daily_activity().await.unwrap();
        assert_eq!(history.len(), 7);
        let today = history.last().unwrap();
        assert_eq!(today.total, 1);
        assert_eq!(today.correct, 1);
        // The other six days have no attempts.
        assert!(history[..6].iter().all(|d| d.total == 0 && d.correct == 0));
    }
}
