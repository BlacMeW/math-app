//! SQLite persistence for student progress.
//!
//! Uses sqlx with the bundled SQLite so no system C library is required.
//! A single table `attempts` stores every graded question.

use crate::generator::Difficulty;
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
