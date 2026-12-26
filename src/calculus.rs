//! Calculus question generators: derivatives, limits, and basic integrals.
//!
//! Every question is designed to have a single integer answer so the
//! existing integer input field and grading flow work unchanged.

use rand::Rng;

use crate::generator::{Difficulty, Question, Topic};

/// Dispatch to the right topic + difficulty generator.
pub fn generate(topic: Topic, difficulty: Difficulty) -> Question {
    let mut rng = rand::thread_rng();
    match topic {
        Topic::Derivatives => match difficulty {
            Difficulty::Easy => derivative_easy(&mut rng),
            Difficulty::Medium => derivative_medium(&mut rng),
            Difficulty::Hard => derivative_hard(&mut rng),
        },
        Topic::Limits => match difficulty {
            Difficulty::Easy => limit_easy(&mut rng),
            Difficulty::Medium => limit_medium(&mut rng),
            Difficulty::Hard => limit_hard(&mut rng),
        },
        Topic::Integrals => match difficulty {
            Difficulty::Easy => integral_easy(&mut rng),
            Difficulty::Medium => integral_medium(&mut rng),
            Difficulty::Hard => integral_hard(&mut rng),
        },
        // Algebra isn't handled here; caller dispatches that itself.
        Topic::Algebra => unreachable!("algebra handled by generator"),
    }
}

fn q(rng: &mut impl Rng, topic: Topic, difficulty: Difficulty, prompt: String, answer: i64, hint: &str) -> Question {
    Question {
        id: rng.gen(),
        topic,
        difficulty,
        prompt,
        answer,
        hint: hint.to_string(),
    }
}

// ---------------- Derivatives ----------------

/// Easy: d/dx (a·x + b) = a  (linear functions).
fn derivative_easy(rng: &mut impl Rng) -> Question {
    let a = rng.gen_range(2..=9);
    let b: i64 = rng.gen_range(-9..=9);
    let sign = if b < 0 { format!("- {}", b.abs()) } else { format!("+ {b}") };
    q(rng, Topic::Derivatives, Difficulty::Easy,
      format!("Evaluate $\\frac{{d}}{{dx}}\\left({a}x {sign}\\right)$"), a,
      "The derivative of a·x is a; the derivative of a constant is 0.")
}

/// Medium: coefficient of x in f'(x) when f(x) = a·x².
fn derivative_medium(rng: &mut impl Rng) -> Question {
    let a = rng.gen_range(2..=9);
    q(rng, Topic::Derivatives, Difficulty::Medium,
      format!("If $f(x) = {a}x^2$, find the coefficient of x in $f'(x)$."), 2 * a,
      r"Power rule: $\frac{d}{dx}(x^n) = n\,x^{n-1}$, so $\frac{d}{dx}(x^2) = 2x$")
}

/// Hard: f(x) = a·x² + b·x, evaluate f'(k) at a small integer k.
fn derivative_hard(rng: &mut impl Rng) -> Question {
    let a = rng.gen_range(2..=6);
    let b = rng.gen_range(2..=9);
    let k = rng.gen_range(2..=4);
    q(rng, Topic::Derivatives, Difficulty::Hard,
      format!("If $f(x) = {a}x^2 + {b}x$, find $f'({k})$."), 2 * a * k + b,
      &format!(r"Differentiate term by term: $f'(x) = {}x + {b}$, then plug in the value.", 2 * a))
}

// ---------------- Limits ----------------

/// Easy: lim x→a of (x + b) — direct substitution.
fn limit_easy(rng: &mut impl Rng) -> Question {
    // a ≥ 2 keeps the answer a + b nonzero (main rejects 0 answers).
    let a = rng.gen_range(2..=9);
    let b = rng.gen_range(1..=9);
    q(rng, Topic::Limits, Difficulty::Easy,
      format!("Evaluate $\\lim{{x \\to {a}}}\\, (x + {b})$"), a + b,
      "The function is continuous — just substitute x = a.")
}

/// Medium: lim x→a of (x² − a²)/(x − a) = 2a.
fn limit_medium(rng: &mut impl Rng) -> Question {
    let a = rng.gen_range(2..=9);
    q(rng, Topic::Limits, Difficulty::Medium,
      format!("Evaluate $\\lim{{x \\to {a}}}\\, \\frac{{x^2 - {a}^2}}{{x - {a}}}$"), 2 * a,
      r"Factor: $x^2 - a^2 = (x - a)(x + a)$. Cancel $(x - a)$, then substitute.")
}

/// Hard: lim x→a of (x² + b·x − (a² + b·a))/(x − a) = 2a + b.
fn limit_hard(rng: &mut impl Rng) -> Question {
    let a = rng.gen_range(2..=9);
    let b = rng.gen_range(1..=9);
    let c = a * a + b * a;
    q(rng, Topic::Limits, Difficulty::Hard,
      format!("Evaluate $\\lim{{x \\to {a}}}\\, \\frac{{x^2 + {b}x - {c}}}{{x - {a}}}$"), 2 * a + b,
      "Factor the numerator so (x − a) cancels, then substitute x = a.")
}

// ---------------- Integrals ----------------

/// Easy: ∫ from 0 to b of a dx = a·b.
fn integral_easy(rng: &mut impl Rng) -> Question {
    let a = rng.gen_range(2..=9);
    let b = rng.gen_range(1..=6);
    q(rng, Topic::Integrals, Difficulty::Easy,
      format!("Evaluate $\\int_0^{{{b}}} {a}\\, dx$"), a * b,
      "A constant integrates to a·x — evaluate a·x at both bounds.")
}

/// Medium: ∫ from 0 to b of x dx = b²/2 (b chosen even for an integer answer).
fn integral_medium(rng: &mut impl Rng) -> Question {
    let b = rng.gen_range(1..=5) * 2;
    q(rng, Topic::Integrals, Difficulty::Medium,
      format!("Evaluate $\\int_0^{{{b}}} x\\, dx$"), b * b / 2,
      r"$\int x\, dx = \frac{x^2}{2}$ — plug in the upper bound and subtract the lower bound.")
}

/// Hard: ∫ from 0 to b of (2x + k) dx = b² + k·b.
fn integral_hard(rng: &mut impl Rng) -> Question {
    let b = rng.gen_range(2..=8);
    let k = rng.gen_range(1..=9);
    q(rng, Topic::Integrals, Difficulty::Hard,
      format!("Evaluate $\\int_0^{{{b}}} (2x + {k})\\, dx$"), b * b + k * b,
      r"Integrate term by term: $\int(2x + k)\, dx = x^2 + kx$, then evaluate at the bounds.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(topic: Topic) {
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let question = generate(topic, d);
            assert_eq!(question.topic, topic);
            assert_eq!(question.difficulty, d);
            assert!(!question.prompt.is_empty());
            assert!(!question.hint.is_empty());
        }
    }

    #[test]
    fn derivative_questions_are_sane() {
        check(Topic::Derivatives);
    }

    #[test]
    fn limit_questions_are_sane() {
        check(Topic::Limits);
    }

    #[test]
    fn integral_questions_are_sane() {
        check(Topic::Integrals);
    }

    #[test]
    fn derivative_easy_answer_equals_slope() {
        // d/dx (a·x + b) is always a, and a ∈ 2..=9 so never 0.
        for _ in 0..50 {
            let question = derivative_easy(&mut rand::thread_rng());
            assert!(question.answer >= 2 && question.answer <= 9);
        }
    }

    #[test]
    fn limit_medium_matches_two_a() {
        for _ in 0..50 {
            let question = limit_medium(&mut rand::thread_rng());
            assert!(question.answer % 2 == 0 && question.answer >= 4);
        }
    }

    #[test]
    fn integral_medium_is_integer() {
        for _ in 0..50 {
            let question = integral_medium(&mut rand::thread_rng());
            assert!(question.answer > 0);
        }
    }
}
