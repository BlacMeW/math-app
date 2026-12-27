//! Algebra question generator.
//!
//! Generates random one-step linear equations of the form `a*x + b = c`
//! (and a few variants) with integer solutions, so answers are always
//! whole numbers — friendly for students.

use rand::Rng;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "easy" => Some(Self::Easy),
            "medium" => Some(Self::Medium),
            "hard" => Some(Self::Hard),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Algebra,
    Derivatives,
    Limits,
    Integrals,
    LinearAlgebra,
    Vectors,
    Sequences,
    Optimization,
    Probability,
    Systems,
    Trig,
    Polynomials,
}

impl Topic {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "algebra" => Some(Self::Algebra),
            "derivatives" => Some(Self::Derivatives),
            "limits" => Some(Self::Limits),
            "integrals" => Some(Self::Integrals),
            "linear_algebra" => Some(Self::LinearAlgebra),
            "vectors" => Some(Self::Vectors),
            "sequences" => Some(Self::Sequences),
            "optimization" => Some(Self::Optimization),
            "probability" => Some(Self::Probability),
            "systems" => Some(Self::Systems),
            "trig" => Some(Self::Trig),
            "polynomials" => Some(Self::Polynomials),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Question {
    /// Deterministic id so the client can grade against it (uuid-free).
    pub id: u64,
    pub topic: Topic,
    pub difficulty: Difficulty,
    /// The question to answer, e.g. "3x + 5 = 14" or "d/dx (4x + 2)".
    pub prompt: String,
    /// The correct answer (always an integer).
    pub answer: i64,
    /// A short hint shown on request.
    pub hint: String,
}

/// Test-only convenience wrapper (production code uses `generate_with_params`).
#[cfg(test)]
pub fn generate(difficulty: Difficulty) -> Question {
    generate_with_params(difficulty).0
}

/// Like [`generate`], but also returns the numeric parameters used to build
/// the question, so callers can render a step-by-step visual explanation.
///
/// Param contracts (consumed by `solution::visual_for`):
/// - Easy:   `[a, c, x]` for `a*x = c`
/// - Medium: `[a, b, c, x]` for `a*x + b = c`
/// - Hard:   `[0, a, b, d, x]` for `a*x - b = d`
///           `[1, a, b, c, d, x]` for `a*x + b = c*x + d`
///           `[2, a, inner, d, x]` for `a*(x + inner) = d`
pub fn generate_with_params(difficulty: Difficulty) -> (Question, Vec<i64>) {
    let mut rng = rand::thread_rng();
    match difficulty {
        Difficulty::Easy => generate_easy(&mut rng),
        Difficulty::Medium => generate_medium(&mut rng),
        Difficulty::Hard => generate_hard(&mut rng),
    }
}

pub fn nonzero(rng: &mut impl Rng, lo: i64, hi: i64) -> i64 {
    loop {
        let v = rng.gen_range(lo..=hi);
        if v != 0 {
            return v;
        }
    }
}

/// `a*x = c` with small a.
fn generate_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 2, 9);
    let x = rng.gen_range(2..=12);
    let c = a * x;
    (
        Question {
            id: rng.gen(),
            topic: Topic::Algebra,
            difficulty: Difficulty::Easy,
            prompt: format!("Solve for x:  $ {a}x = {c} $"),
            answer: x,
            hint: "Divide both sides by the number in front of x.".to_string(),
        },
        vec![a, c, x],
    )
}

/// `a*x + b = c`.
fn generate_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 2, 9);
    let x = rng.gen_range(2..=12);
    let b = rng.gen_range(1..=20);
    let c = a * x + b;
    (
        Question {
            id: rng.gen(),
            topic: Topic::Algebra,
            difficulty: Difficulty::Medium,
            prompt: format!("Solve for x:  $ {a}x + {b} = {c} $"),
            answer: x,
            hint: "Subtract the constant from both sides, then divide.".to_string(),
        },
        vec![a, b, c, x],
    )
}

/// `a*x - b = c`, `a*x + b = c*x + d`, or equations with x on both sides.
fn generate_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 2, 9);
    let b = nonzero(rng, 2, 20);
    let x = rng.gen_range(2..=12);
    let c = nonzero(rng, 1, 9);

    let variant = rng.gen_range(0..3);
    let (question, params) = match variant {
        0 => {
            // a*x - b = d
            let d = a * x - b;
            (
                Question {
                    id: rng.gen(),
                    topic: Topic::Algebra,
                    difficulty: Difficulty::Hard,
                    prompt: format!("Solve for x:  $ {a}x - {b} = {d} $"),
                    answer: x,
                    hint: "Add the constant to both sides, then divide.".to_string(),
                },
                vec![0, a, b, d, x],
            )
        }
        1 => {
            // a*x + b = c*x + d  => x = (d - b) / (a - c)
            // pick d so that (d - b) is divisible by (a - c)
            let diff = a - c;
            if diff == 0 {
                return generate_hard(rng);
            }
            let d = b + diff * x;
            (
                Question {
                    id: rng.gen(),
                    topic: Topic::Algebra,
                    difficulty: Difficulty::Hard,
                    prompt: format!("Solve for x:  $ {a}x + {b} = {c}x + {d} $"),
                    answer: x,
                    hint: "Move the x terms to one side and constants to the other.".to_string(),
                },
                vec![1, a, b, c, d, x],
            )
        }
        _ => {
            // a*(x + b) = c
            let inner = rng.gen_range(1..=10);
            let d = a * (x + inner);
            (
                Question {
                    id: rng.gen(),
                    topic: Topic::Algebra,
                    difficulty: Difficulty::Hard,
                    prompt: format!("Solve for x:  $ {a}(x + {inner}) = {d} $"),
                    answer: x,
                    hint: "Divide both sides by the number outside the parentheses first."
                        .to_string(),
                },
                vec![2, a, inner, d, x],
            )
        }
    };
    (question, params)
}
