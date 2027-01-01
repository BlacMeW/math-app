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
        // Student profiles: every row of user data belongs to one profile.
        // Profile 1 ("Default") always exists so pre-profile databases keep working.
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS profiles (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            )",
        )
        .execute(&pool)
        .await?;
        sqlx::query("INSERT OR IGNORE INTO profiles (id, name) VALUES (1, 'Default')")
            .execute(&pool)
            .await?;

        // Idempotent migration: give every table a profile_id. Existing rows
        // default to profile 1, so no data is lost or moved.
        for table in ["attempts", "review_cards", "exams"] {
            let sql = format!("ALTER TABLE {table} ADD COLUMN profile_id INTEGER NOT NULL DEFAULT 1");
            if let Err(e) = sqlx::query(&sql).execute(&pool).await {
                let msg = e.to_string();
                if !msg.contains("duplicate column") {
                    return Err(e);
                }
            }
        }

        // Saved questions: questions the student starred. Stored per profile;
        // each question appears at most once per profile. Brand-new table, so
        // plain CREATE TABLE IF NOT EXISTS keeps old databases working.
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS saved_questions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id INTEGER NOT NULL,
                topic TEXT NOT NULL,
                difficulty TEXT NOT NULL,
                prompt TEXT NOT NULL,
                answer INTEGER NOT NULL,
                note TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE (profile_id, prompt, answer)
            )",
        )
        .execute(&pool)
        .await?;

        // The review queue used to be unique on (prompt, answer) only. Rebuild it
        // so the same card can exist once per profile. Copying `id` explicitly
        // keeps ids stable; box/due are copied untouched. Done only when the
        // stored schema is still the old one, so restarting is safe.
        let rc_sql: Option<String> =
            sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE name = 'review_cards'")
                .fetch_optional(&pool)
                .await?;
        let needs_rebuild = match &rc_sql {
            Some(sql) => !sql.contains("UNIQUE (profile_id"),
            None => false,
        };
        if needs_rebuild {
            let mut tx = pool.begin().await?;
            sqlx::query(
                "CREATE TABLE review_cards_new (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    profile_id INTEGER NOT NULL,
                    topic TEXT NOT NULL,
                    difficulty TEXT NOT NULL,
                    prompt TEXT NOT NULL,
                    answer INTEGER NOT NULL,
                    box INTEGER NOT NULL,
                    due TEXT NOT NULL,
                    UNIQUE (profile_id, prompt, answer)
                )",
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "INSERT INTO review_cards_new (id, profile_id, topic, difficulty, prompt, answer, box, due)
                 SELECT id, profile_id, topic, difficulty, prompt, answer, box, due FROM review_cards",
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query("DROP TABLE review_cards").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE review_cards_new RENAME TO review_cards")
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        }

        Ok(Self(pool))
    }

    pub async fn record(
        &self,
        profile_id: i64,
        d: Difficulty,
        topic: &str,
        prompt: &str,
        answer: i64,
        given: i64,
        correct: bool,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO attempts (profile_id, difficulty, topic, prompt, answer, given, correct)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(profile_id)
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
    /// box 1, due now. The same prompt+answer is only stored once per profile.
    pub async fn add_mistake(
        &self,
        profile_id: i64,
        topic: &str,
        difficulty: &str,
        prompt: &str,
        answer: i64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO review_cards (profile_id, topic, difficulty, prompt, answer, box, due)
             VALUES (?, ?, ?, ?, ?, 1, datetime('now'))
             ON CONFLICT(profile_id, prompt, answer)
             DO UPDATE SET box = 1, due = datetime('now')",
        )
        .bind(profile_id)
        .bind(topic)
        .bind(difficulty)
        .bind(prompt)
        .bind(answer)
        .execute(&self.0)
        .await?;
        Ok(())
    }

    /// The oldest card that is due now, if any.
    pub async fn review_next(&self, profile_id: i64) -> Result<Option<ReviewCard>, sqlx::Error> {
        let card = sqlx::query_as::<_, ReviewCard>(&format!(
            "{REVIEW_SELECT} WHERE profile_id = ? AND due <= datetime('now')
             ORDER BY due ASC, id ASC LIMIT 1"
        ))
        .bind(profile_id)
        .fetch_optional(&self.0)
        .await?;
        Ok(card)
    }

    /// How many cards are due now.
    pub async fn review_due_count(&self, profile_id: i64) -> Result<i64, sqlx::Error> {
        let count: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM review_cards WHERE profile_id = ? AND due <= datetime('now')",
        )
        .bind(profile_id)
        .fetch_one(&self.0)
        .await?;
        Ok(count.0)
    }

    /// Fetch a review card by id; `None` if the id is unknown or belongs to
    /// another profile.
    pub async fn card_by_id(
        &self,
        profile_id: i64,
        id: i64,
    ) -> Result<Option<ReviewCard>, sqlx::Error> {
        let card =
            sqlx::query_as::<_, ReviewCard>(&format!("{REVIEW_SELECT} WHERE id = ? AND profile_id = ?"))
                .bind(id)
                .bind(profile_id)
                .fetch_optional(&self.0)
                .await?;
        Ok(card)
    }

    /// Grade a review answer. Returns `None` if the card id is unknown.
    /// Correct: up one box, due in 1/3/7 days for boxes 2/3/4; a correct
    /// answer in box 4 removes the card. Wrong: back to box 1, due now.
    pub async fn review_grade(
        &self,
        profile_id: i64,
        id: i64,
        correct: bool,
    ) -> Result<Option<ReviewCard>, sqlx::Error> {
        let card = sqlx::query_as::<_, ReviewCard>(&format!(
            "{REVIEW_SELECT} WHERE id = ? AND profile_id = ?"
        ))
        .bind(id)
        .bind(profile_id)
        .fetch_optional(&self.0)
        .await?;
        let Some(card) = card else {
            return Ok(None);
        };
        if correct {
            let next_box = card.box_level + 1;
            if next_box > 4 {
                sqlx::query("DELETE FROM review_cards WHERE id = ? AND profile_id = ?")
                    .bind(id)
                    .bind(profile_id)
                    .execute(&self.0)
                    .await?;
            } else {
                // Boxes 2, 3, 4 become due after 1, 3, 7 days.
                let days = [1, 3, 7][next_box as usize - 2];
                sqlx::query(
                    "UPDATE review_cards SET box = ?, due = datetime('now', ?) WHERE id = ? AND profile_id = ?",
                )
                .bind(next_box)
                .bind(format!("+{days} days"))
                .bind(id)
                .bind(profile_id)
                .execute(&self.0)
                .await?;
            }
        } else {
            sqlx::query(
                "UPDATE review_cards SET box = 1, due = datetime('now') WHERE id = ? AND profile_id = ?",
            )
            .bind(id)
            .bind(profile_id)
            .execute(&self.0)
            .await?;
        }
        Ok(Some(card))
    }

    /// Correct answers recorded today (local day), for the daily goal bar.
    pub async fn daily_progress(&self, profile_id: i64) -> Result<DailyProgress, sqlx::Error> {
        let (total, correct) = sqlx::query_as::<_, (i64, i64)>(
            "SELECT COUNT(*), COALESCE(SUM(correct), 0) FROM attempts
             WHERE profile_id = ? AND date(created_at, 'localtime') = date('now', 'localtime')",
        )
        .bind(profile_id)
        .fetch_one(&self.0)
        .await?;
        Ok(DailyProgress {
            goal: DAILY_GOAL,
            total: total as u64,
            correct: correct as u64,
        })
    }

    /// Consecutive correct answers ending at the most recent attempt.
    pub async fn current_streak(&self, profile_id: i64) -> Result<u64, sqlx::Error> {
        let rows = sqlx::query_as::<_, (i64,)>(
            "SELECT correct FROM attempts WHERE profile_id = ? ORDER BY id DESC",
        )
        .bind(profile_id)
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
    pub async fn daily_activity(&self, profile_id: i64) -> Result<Vec<DayActivity>, sqlx::Error> {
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
             WHERE profile_id = ? AND date(created_at, 'localtime') >= date('now', 'localtime', '-6 days')
             GROUP BY 1",
        )
        .bind(profile_id)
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

    pub async fn stats(&self, profile_id: i64) -> Result<Stats, sqlx::Error> {
        let (total, correct) = sqlx::query_as::<_, (i64, i64)>(
            "SELECT COUNT(*), COALESCE(SUM(correct), 0) FROM attempts WHERE profile_id = ?",
        )
        .bind(profile_id)
        .fetch_one(&self.0)
        .await?;

        let diff_rows = sqlx::query_as::<_, (String, i64, i64)>(
            "SELECT difficulty, COUNT(*), COALESCE(SUM(correct), 0)
             FROM attempts WHERE profile_id = ?
             GROUP BY difficulty ORDER BY difficulty",
        )
        .bind(profile_id)
        .fetch_all(&self.0)
        .await?;

        // Weakest topic first; ties broken by more attempts first.
        // GROUP BY only returns topics that actually have attempts.
        let topic_rows = sqlx::query_as::<_, (String, i64, i64)>(
            "SELECT topic, COUNT(*), COALESCE(SUM(correct), 0)
             FROM attempts WHERE profile_id = ? GROUP BY topic
             ORDER BY CAST(SUM(correct) AS REAL) / COUNT(*) ASC, COUNT(*) DESC",
        )
        .bind(profile_id)
        .fetch_all(&self.0)
        .await?;

        let recent_rows =
            sqlx::query_as::<_, (i64, String, String, String, i64, i64, i64, String)>(
                "SELECT id, difficulty, topic, prompt, answer, given, correct, created_at
             FROM attempts WHERE profile_id = ? ORDER BY id DESC LIMIT 10",
            )
            .bind(profile_id)
            .fetch_all(&self.0)
            .await?;

        let daily = self.daily_progress(profile_id).await?;
        let streak = self.current_streak(profile_id).await?;
        let history = self.daily_activity(profile_id).await?;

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
        profile_id: i64,
        topics: &[String],
        count: i64,
        minutes: i64,
    ) -> Result<i64, sqlx::Error> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO exams (profile_id, count, minutes, ends_at)
             VALUES (?, ?, ?, datetime('now', '+' || ? || ' minutes'))
             RETURNING id",
        )
        .bind(profile_id)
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
    pub async fn exam_row(&self, profile_id: i64, id: i64) -> Result<Option<(i64, String, String)>, sqlx::Error> {
        let row = sqlx::query_as::<_, (i64, String, String)>(
            "SELECT count, ends_at, next_difficulty FROM exams WHERE id = ? AND profile_id = ?",
        )
        .bind(id)
        .bind(profile_id)
        .fetch_optional(&self.0)
        .await?;
        Ok(row)
    }

    /// Whether the exam's time is up (server clock decides).
    pub async fn exam_expired(&self, profile_id: i64, id: i64) -> Result<bool, sqlx::Error> {
        let expired: Option<bool> = sqlx::query_scalar(
            "SELECT datetime('now') > ends_at FROM exams WHERE id = ? AND profile_id = ?",
        )
        .bind(id)
        .bind(profile_id)
        .fetch_optional(&self.0)
        .await?;
        Ok(expired.unwrap_or(false))
    }

    /// The current unanswered question. If not yet generated, it is created
    /// now with the exam's adaptive difficulty. Never exposes the answer.
    pub async fn current_question(
        &self,
        profile_id: i64,
        exam_id: i64,
    ) -> Result<Option<ExamQ>, sqlx::Error> {
        let row: Option<(i64, String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT idx, topic, difficulty, prompt FROM exam_questions
             WHERE exam_id = ? AND correct IS NULL
               AND exam_id IN (SELECT id FROM exams WHERE id = ? AND profile_id = ?)
             ORDER BY idx LIMIT 1",
        )
        .bind(exam_id)
        .bind(exam_id)
        .bind(profile_id)
        .fetch_optional(&self.0)
        .await?;
        let (idx, topic, difficulty, prompt) = match row {
            Some(r) => r,
            None => return Ok(None),
        };
        let prompt = match (prompt, difficulty) {
            (Some(p), Some(d)) => (d, p),
            _ => {
                let next = match self.exam_row(profile_id, exam_id).await {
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
        profile_id: i64,
        exam_id: i64,
        idx: i64,
        given: i64,
    ) -> Result<Option<AnswerOutcome>, sqlx::Error> {
        // Exam must exist and belong to this profile.
        if self.exam_row(profile_id, exam_id).await?.is_none() {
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
        let (_, _, _prev) = self.exam_row(profile_id, exam_id).await?.unwrap();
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
    pub async fn finish_unanswered(&self, profile_id: i64, exam_id: i64) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE exam_questions SET correct = 0
             WHERE exam_id = ? AND correct IS NULL
               AND exam_id IN (SELECT id FROM exams WHERE id = ? AND profile_id = ?)",
        )
        .bind(exam_id)
        .bind(exam_id)
        .bind(profile_id)
        .execute(&self.0)
        .await?;
        Ok(())
    }

    /// Report for a finished exam; Running while unanswered remain and time
    /// has not expired.
    pub async fn exam_report(&self, profile_id: i64, exam_id: i64) -> Result<ExamReportOutcome, sqlx::Error> {
        let rows: Vec<ExamItemRow> = sqlx::query_as(
            "SELECT idx, topic, prompt, given, answer, correct FROM exam_questions
             WHERE exam_id = ?
               AND exam_id IN (SELECT id FROM exams WHERE id = ? AND profile_id = ?)
             ORDER BY idx",
        )
        .bind(exam_id)
        .bind(exam_id)
        .bind(profile_id)
        .fetch_all(&self.0)
        .await?;
        if rows.is_empty() {
            return Ok(ExamReportOutcome::NotFound);
        }
        let unanswered = rows.iter().filter(|r| r.correct.is_none()).count();
        let running = unanswered > 0 && !self.exam_expired(profile_id, exam_id).await?;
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
    pub async fn recent_exams(&self, profile_id: i64) -> Result<Vec<ExamSummary>, sqlx::Error> {
        let rows = sqlx::query_as::<_, ExamSummary>(
            "SELECT e.id, e.count, e.created_at, e.ends_at,
                    (SELECT COUNT(*) FROM exam_questions q
                     WHERE q.exam_id = e.id AND q.correct = 1) AS correct,
                    (SELECT COUNT(*) FROM exam_questions q WHERE q.exam_id = e.id) AS total
             FROM exams e
             WHERE e.profile_id = ?
               AND ((NOT EXISTS (
                        SELECT 1 FROM exam_questions q
                        WHERE q.exam_id = e.id AND q.correct IS NULL))
                    OR e.ends_at <= datetime('now'))
             ORDER BY e.id DESC LIMIT 10",
        )
        .bind(profile_id)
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
        db.record(1, Difficulty::Easy, "algebra", "3x = 12", 4, 4, true)
            .await
            .unwrap();
        db.record(1, Difficulty::Easy, "algebra", "2x = 8", 4, 5, false)
            .await
            .unwrap();
        let daily = db.daily_progress(1).await.unwrap();
        assert_eq!(daily.total, 2);
        assert_eq!(daily.correct, 1);
        assert_eq!(daily.goal, DAILY_GOAL);
    }

    #[tokio::test]
    async fn current_streak_counts_trailing_correct() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        // 3 correct, then a wrong, then 2 correct: streak ends at 2.
        for i in 0..3 {
            db.record(1, Difficulty::Easy, "algebra", &format!("q{i}"), 1, 1, true)
                .await
                .unwrap();
        }
        db.record(1, Difficulty::Easy, "algebra", "bad", 1, 2, false)
            .await
            .unwrap();
        for i in 0..2 {
            db.record(1, Difficulty::Easy, "algebra", &format!("g{i}"), 1, 1, true)
                .await
                .unwrap();
        }
        assert_eq!(db.current_streak(1).await.unwrap(), 2);
    }

    #[tokio::test]
    async fn daily_activity_zero_fills_seven_days() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        db.record(1, Difficulty::Easy, "algebra", "5+5", 10, 10, true)
            .await
            .unwrap();
        let history = db.daily_activity(1).await.unwrap();
        assert_eq!(history.len(), 7);
        let today = history.last().unwrap();
        assert_eq!(today.total, 1);
        assert_eq!(today.correct, 1);
        // The other six days have no attempts.
        assert!(history[..6].iter().all(|d| d.total == 0 && d.correct == 0));
    }

    #[tokio::test]
    async fn toggle_save_on_off_on() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        let saved = db
            .toggle_save(1, "algebra", "easy", "2+2", 4)
            .await
            .unwrap();
        assert!(saved.is_some());
        assert_eq!(saved.as_ref().unwrap().topic, "algebra");
        assert!(saved.as_ref().unwrap().note.is_none());

        // Toggling again removes it.
        let removed = db
            .toggle_save(1, "algebra", "easy", "2+2", 4)
            .await
            .unwrap();
        assert!(removed.is_none());
        assert!(db.list_saves(1, None, None).await.unwrap().is_empty());

        // Toggling once more re-adds it.
        let again = db
            .toggle_save(1, "algebra", "easy", "2+2", 4)
            .await
            .unwrap();
        assert!(again.is_some());
        assert_eq!(db.list_saves(1, None, None).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn list_saves_filters_by_topic_and_difficulty() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        db.toggle_save(1, "algebra", "easy", "2+2", 4).await.unwrap();
        db.toggle_save(1, "algebra", "hard", "x*x", 16).await.unwrap();
        db.toggle_save(1, "geometry", "easy", "3+3", 6).await.unwrap();

        let all = db.list_saves(1, None, None).await.unwrap();
        assert_eq!(all.len(), 3);

        let algebra = db.list_saves(1, Some("algebra"), None).await.unwrap();
        assert_eq!(algebra.len(), 2);

        let easy = db.list_saves(1, None, Some("easy")).await.unwrap();
        assert_eq!(easy.len(), 2);

        let both = db
            .list_saves(1, Some("algebra"), Some("hard"))
            .await
            .unwrap();
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].prompt, "x*x");
    }

    #[tokio::test]
    async fn set_save_note_set_update_clear() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        let saved = db
            .toggle_save(1, "algebra", "easy", "2+2", 4)
            .await
            .unwrap()
            .unwrap();

        let noted = db
            .set_save_note(1, saved.id, Some("remember this"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(noted.note.as_deref(), Some("remember this"));

        let updated = db
            .set_save_note(1, saved.id, Some("updated"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.note.as_deref(), Some("updated"));

        let cleared = db
            .set_save_note(1, saved.id, None)
            .await
            .unwrap()
            .unwrap();
        assert!(cleared.note.is_none());

        // Unknown id or wrong profile returns None.
        assert!(db.set_save_note(1, 999, Some("x")).await.unwrap().is_none());
        assert!(db.set_save_note(2, saved.id, Some("x")).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn saves_are_isolated_between_profiles() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        db.toggle_save(1, "algebra", "easy", "2+2", 4).await.unwrap();
        let p2 = db.create_profile("Second").await.unwrap();
        db.toggle_save(p2, "geometry", "easy", "9+9", 18)
            .await
            .unwrap();

        let p1_saves = db.list_saves(1, None, None).await.unwrap();
        assert_eq!(p1_saves.len(), 1);
        assert_eq!(p1_saves[0].prompt, "2+2");

        let p2_saves = db.list_saves(p2, None, None).await.unwrap();
        assert_eq!(p2_saves.len(), 1);
        assert_eq!(p2_saves[0].prompt, "9+9");

        // Same question saved under both profiles is allowed.
        db.toggle_save(p2, "algebra", "easy", "2+2", 4).await.unwrap();
        assert_eq!(db.list_saves(p2, None, None).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn delete_profile_removes_its_saves() {
        let db = Db::open("sqlite::memory:").await.unwrap();
        db.toggle_save(1, "algebra", "easy", "2+2", 4).await.unwrap();
        let p2 = db.create_profile("Second").await.unwrap();
        db.toggle_save(p2, "geometry", "easy", "9+9", 18)
            .await
            .unwrap();

        db.delete_profile(p2).await.unwrap();

        assert!(db.list_saves(p2, None, None).await.unwrap().is_empty());
        // Profile 1's saves survive.
        assert_eq!(db.list_saves(1, None, None).await.unwrap().len(), 1);
    }
}
/// A student profile with its usage count, as returned by `GET /api/profiles`.
#[derive(sqlx::FromRow, Serialize)]
pub struct ProfileInfo {
    pub id: i64,
    pub name: String,
    pub attempt_count: i64,
}

impl Db {
    /// All profiles, each with the number of attempts recorded under it.
    pub async fn list_profiles(&self) -> Result<Vec<ProfileInfo>, sqlx::Error> {
        sqlx::query_as::<_, ProfileInfo>(
            "SELECT p.id AS id, p.name AS name, COUNT(a.id) AS attempt_count
             FROM profiles p
             LEFT JOIN attempts a ON a.profile_id = p.id
             GROUP BY p.id, p.name
             ORDER BY p.id",
        )
        .fetch_all(&self.0)
        .await
    }

    /// Whether a profile with the given id exists.
    pub async fn profile_exists(&self, id: i64) -> Result<bool, sqlx::Error> {
        let row: Option<(i64,)> = sqlx::query_as("SELECT id FROM profiles WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.0)
            .await?;
        Ok(row.is_some())
    }

    /// Insert a new profile; the caller has already validated the name.
    pub async fn create_profile(&self, name: &str) -> Result<i64, sqlx::Error> {
        let row: (i64,) = sqlx::query_as("INSERT INTO profiles (name) VALUES (?) RETURNING id")
            .bind(name)
            .fetch_one(&self.0)
            .await?;
        Ok(row.0)
    }

    /// Rename a profile; the caller has already validated the name and id.
    pub async fn rename_profile(&self, id: i64, name: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE profiles SET name = ? WHERE id = ?")
            .bind(name)
            .bind(id)
            .execute(&self.0)
            .await?;
        Ok(())
    }

    /// Whether another profile already uses this name.
    ///
    /// `lower()` handles ASCII case-insensitivity (English letters); non-ASCII
    /// names like Myanmar script have no case folding in SQLite and compare
    /// exactly, which matches the spec. `exclude_id` lets a rename ignore the
    /// profile's own current name.
    pub async fn find_name_conflict(
        &self,
        name: &str,
        exclude_id: Option<i64>,
    ) -> Result<bool, sqlx::Error> {
        let sql = match exclude_id {
            Some(_) => "SELECT id FROM profiles WHERE lower(name) = lower(?) AND id != ?",
            None => "SELECT id FROM profiles WHERE lower(name) = lower(?)",
        };
        let mut q = sqlx::query_as::<_, (i64,)>(sql).bind(name);
        if let Some(exclude_id) = exclude_id {
            q = q.bind(exclude_id);
        }
        let row = q.fetch_optional(&self.0).await?;
        Ok(row.is_some())
    }

    /// Delete a profile and all of its data in a single transaction:
    /// exam_questions of the profile's exams, then exams, attempts,
    /// review_cards, and finally the profile row itself.
    pub async fn delete_profile(&self, id: i64) -> Result<(), sqlx::Error> {
        let mut tx = self.0.begin().await?;
        sqlx::query("DELETE FROM exam_questions WHERE exam_id IN (SELECT id FROM exams WHERE profile_id = ?)")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM exams WHERE profile_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM attempts WHERE profile_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM review_cards WHERE profile_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM saved_questions WHERE profile_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM profiles WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// A saved (starred) question belonging to a profile.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct SavedQuestion {
    pub id: i64,
    pub topic: String,
    pub difficulty: String,
    pub prompt: String,
    pub answer: i64,
    pub note: Option<String>,
}

impl Db {
    /// Toggle a saved question. If a row already exists for `(profile_id, prompt, answer)`
    /// it is deleted and `None` is returned; otherwise the row is inserted and returned.
    pub async fn toggle_save(
        &self,
        profile_id: i64,
        topic: &str,
        difficulty: &str,
        prompt: &str,
        answer: i64,
    ) -> Result<Option<SavedQuestion>, sqlx::Error> {
        // Check if exists
        let existing: Option<(i64,)> =
            sqlx::query_as("SELECT id FROM saved_questions WHERE profile_id = ? AND prompt = ? AND answer = ?")
                .bind(profile_id)
                .bind(prompt)
                .bind(answer)
                .fetch_optional(&self.0)
                .await?;

        if let Some(_) = existing {
            sqlx::query("DELETE FROM saved_questions WHERE profile_id = ? AND prompt = ? AND answer = ?")
                .bind(profile_id)
                .bind(prompt)
                .bind(answer)
                .execute(&self.0)
                .await?;
            return Ok(None);
        }

        let row: SavedQuestion = sqlx::query_as(
            "INSERT INTO saved_questions (profile_id, topic, difficulty, prompt, answer)
             VALUES (?, ?, ?, ?, ?)
             RETURNING id, topic, difficulty, prompt, answer, note",
        )
        .bind(profile_id)
        .bind(topic)
        .bind(difficulty)
        .bind(prompt)
        .bind(answer)
        .fetch_one(&self.0)
        .await?;

        Ok(Some(row))
    }

    /// List saved questions for a profile, optionally filtered by topic and/or difficulty.
    pub async fn list_saves(
        &self,
        profile_id: i64,
        topic: Option<&str>,
        difficulty: Option<&str>,
    ) -> Result<Vec<SavedQuestion>, sqlx::Error> {
        let mut sql = String::from(
            "SELECT id, topic, difficulty, prompt, answer, note FROM saved_questions WHERE profile_id = ?",
        );
        if topic.is_some() {
            sql.push_str(" AND topic = ?");
        }
        if difficulty.is_some() {
            sql.push_str(" AND difficulty = ?");
        }
        sql.push_str(" ORDER BY id");

        let mut q = sqlx::query_as::<_, SavedQuestion>(&sql).bind(profile_id);
        if let Some(t) = topic {
            q = q.bind(t);
        }
        if let Some(d) = difficulty {
            q = q.bind(d);
        }

        let rows = q.fetch_all(&self.0).await?;
        Ok(rows)
    }

    /// Get a single saved question by id, scoped to the given profile.
    pub async fn saved_by_id(
        &self,
        profile_id: i64,
        id: i64,
    ) -> Result<Option<SavedQuestion>, sqlx::Error> {
        let row: Option<SavedQuestion> = sqlx::query_as(
            "SELECT id, topic, difficulty, prompt, answer, note FROM saved_questions WHERE id = ? AND profile_id = ?",
        )
        .bind(id)
        .bind(profile_id)
        .fetch_optional(&self.0)
        .await?;
        Ok(row)
    }

    /// Set or clear the note on a saved question. Returns the updated row, or None if not found.
    pub async fn set_save_note(
        &self,
        profile_id: i64,
        id: i64,
        note: Option<&str>,
    ) -> Result<Option<SavedQuestion>, sqlx::Error> {
        let row: Option<SavedQuestion> = sqlx::query_as(
            "UPDATE saved_questions SET note = ? WHERE id = ? AND profile_id = ?
             RETURNING id, topic, difficulty, prompt, answer, note",
        )
        .bind(note)
        .bind(id)
        .bind(profile_id)
        .fetch_optional(&self.0)
        .await?;
        Ok(row)
    }
}
