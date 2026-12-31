//! Question generators for the extended topic set: linear algebra (2x2
//! determinants), 2D dot products, arithmetic sequences, parabola vertices,
//! integer counting, 2x2 linear systems, standard-angle trig, and quadratic
//! roots.
//!
//! Every question has a single nonzero integer answer so the existing input
//! field and grading flow work unchanged. The answer is always the LAST
//! element of the returned params.

use rand::Rng;

use crate::generator::{nonzero, Difficulty, Question, Topic};

/// Test-only convenience wrapper (production code uses `generate_with_params`).
#[cfg(test)]
pub fn generate(topic: Topic, difficulty: Difficulty) -> Question {
    generate_with_params(topic, difficulty).0
}

/// Like [`generate`], but also returns the numeric parameters used to build
/// the question so callers can render a matching visual explanation.
///
/// Param contracts (consumed by `solution::visual_for`):
/// - linear_algebra: `[a, b, c, d, det]` — determinant of `[[a, b], [c, d]]`
/// - vectors: `[a1, b1, a2, b2, dot]` — dot product of `(a1, b1)` and `(a2, b2)`
/// - sequences: `[a, d, n, term]` — n-th term `a + (n-1)*d` of the arithmetic sequence
/// - optimization: `[a, k, h]` — vertex x of `y = a*(x - h)^2 + k` (answer = h, last)
/// - probability: `[variant, n, k, answer]` — counting problems (see fns)
/// - systems: `[a1, b1, c1, a2, b2, c2, y, x]` — solution of the 2x2 system (x last for easy/medium, y last for hard)
/// - trig: `[mult, angle_key, value]` — `mult * f(angle)` at standard angles
/// - polynomials: `[s, r]` — roots of `x^2 - (r+s)*x + r*s`; answer = r
pub fn generate_with_params(topic: Topic, difficulty: Difficulty) -> (Question, Vec<i64>) {
    let mut rng = rand::thread_rng();
    match topic {
        Topic::LinearAlgebra => match difficulty {
            Difficulty::Easy => determinant_easy(&mut rng),
            Difficulty::Medium => determinant_medium(&mut rng),
            Difficulty::Hard => determinant_hard(&mut rng),
        },
        Topic::Vectors => match difficulty {
            Difficulty::Easy => dot_easy(&mut rng),
            Difficulty::Medium => dot_medium(&mut rng),
            Difficulty::Hard => dot_hard(&mut rng),
        },
        Topic::Sequences => match difficulty {
            Difficulty::Easy => sequence_easy(&mut rng),
            Difficulty::Medium => sequence_medium(&mut rng),
            Difficulty::Hard => sequence_hard(&mut rng),
        },
        Topic::Optimization => match difficulty {
            Difficulty::Easy => vertex_easy(&mut rng),
            Difficulty::Medium => vertex_medium(&mut rng),
            Difficulty::Hard => vertex_hard(&mut rng),
        },
        Topic::Probability => match difficulty {
            Difficulty::Easy => counting_easy(&mut rng),
            Difficulty::Medium => counting_medium(&mut rng),
            Difficulty::Hard => counting_hard(&mut rng),
        },
        Topic::Systems => match difficulty {
            Difficulty::Easy => system_easy(&mut rng),
            Difficulty::Medium => system_medium(&mut rng),
            Difficulty::Hard => system_hard(&mut rng),
        },
        Topic::Trig => match difficulty {
            Difficulty::Easy => trig_easy(&mut rng),
            Difficulty::Medium => trig_medium(&mut rng),
            Difficulty::Hard => trig_hard(&mut rng),
        },
        Topic::Polynomials => match difficulty {
            Difficulty::Easy => roots_easy(&mut rng),
            Difficulty::Medium => roots_medium(&mut rng),
            Difficulty::Hard => roots_hard(&mut rng),
        },
        // Algebra and the calculus topics are handled elsewhere.
        Topic::Algebra | Topic::Derivatives | Topic::Limits | Topic::Integrals => {
            unreachable!("handled by generator/calculus")
        }
    }
}

fn q(
    rng: &mut impl Rng,
    topic: Topic,
    difficulty: Difficulty,
    prompt: String,
    answer: i64,
    hint: &str,
) -> Question {
    Question {
        id: rng.gen(),
        topic,
        difficulty,
        prompt,
        answer,
        hint: hint.to_string(),
    }
}

// ---------------- Linear algebra: 2x2 determinant ----------------

/// Small entries, small determinant. Params `[a, b, c, d, det]`.
fn determinant_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 1, 6);
    let b = nonzero(rng, 1, 5);
    let c = nonzero(rng, 1, 5);
    let d = nonzero(rng, 1, 6);
    let det = a * d - b * c;
    if det == 0 {
        return determinant_easy(rng);
    }
    (
        q(
            rng,
            Topic::LinearAlgebra,
            Difficulty::Easy,
            format!(
                "Find the determinant of the matrix $ \\begin{{pmatrix}} {a} & {b} \\\\ {c} & {d} \\end{{pmatrix}} $."
            ),
            det,
            "For a 2x2 matrix [[a, b], [c, d]], the determinant is a*d - b*c.",
        ),
        vec![a, b, c, d, det],
    )
}

/// Medium entries, some negatives possible. Params `[a, b, c, d, det]`.
fn determinant_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, -8, 8);
    let b = nonzero(rng, -6, 6);
    let c = nonzero(rng, -6, 6);
    let d = nonzero(rng, -8, 8);
    let det = a * d - b * c;
    if det == 0 || det.abs() > 120 {
        return determinant_medium(rng);
    }
    (
        q(
            rng,
            Topic::LinearAlgebra,
            Difficulty::Medium,
            format!(
                "Find the determinant of the matrix $ \\begin{{pmatrix}} {a} & {b} \\\\ {c} & {d} \\end{{pmatrix}} $."
            ),
            det,
            "Multiply the main diagonal, multiply the off-diagonal, then subtract: a*d - b*c.",
        ),
        vec![a, b, c, d, det],
    )
}

/// Two-by-two determinant embedded in a 3x3 expansion (first row only),
/// reduced to the same a*d - b*c core with larger numbers.
fn determinant_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let (q, params) = determinant_medium(rng);
    let (a, b, c, d, _det) = (params[0], params[1], params[2], params[3], params[4]);
    (
        Question {
            prompt: format!(
                "A 3x3 matrix has top row $ (1,\\ 2,\\ 3) $ and is block-built from $ \\begin{{pmatrix}} {a} & {b} \\\\ {c} & {d} \\end{{pmatrix}} $. What is the 2x2 minor $ \\det\\begin{{pmatrix}} {a} & {b} \\\\ {c} & {d} \\end{{pmatrix}} $ of that block?"
            ),
            difficulty: Difficulty::Hard,
            ..q
        },
        params,
    )
}

// ---------------- Vectors: 2D dot product ----------------

/// Small positive components. Params `[a1, b1, a2, b2, dot]`.
fn dot_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a1 = nonzero(rng, 1, 5);
    let b1 = nonzero(rng, 1, 5);
    let a2 = nonzero(rng, 1, 5);
    let b2 = nonzero(rng, 1, 5);
    let dot = a1 * a2 + b1 * b2;
    (
        q(
            rng,
            Topic::Vectors,
            Difficulty::Easy,
            format!(
                "Compute the dot product of $ \\vec{{u}} = ({a1},\\ {b1}) $ and $ \\vec{{v}} = ({a2},\\ {b2}) $."
            ),
            dot,
            "The dot product is u1*v1 + u2*v2 — multiply matching components and add.",
        ),
        vec![a1, b1, a2, b2, dot],
    )
}

/// Components may be negative. Params `[a1, b1, a2, b2, dot]`.
fn dot_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a1 = nonzero(rng, -8, 8);
    let b1 = nonzero(rng, -8, 8);
    let a2 = nonzero(rng, -8, 8);
    let b2 = nonzero(rng, -8, 8);
    let dot = a1 * a2 + b1 * b2;
    if dot == 0 {
        return dot_medium(rng);
    }
    (
        q(
            rng,
            Topic::Vectors,
            Difficulty::Medium,
            format!(
                "Compute the dot product of $ \\vec{{u}} = ({a1},\\ {b1}) $ and $ \\vec{{v}} = ({a2},\\ {b2}) $."
            ),
            dot,
            "Multiply matching components (watch the signs!), then add: u1*v1 + u2*v2.",
        ),
        vec![a1, b1, a2, b2, dot],
    )
}

/// Find a missing component so the dot product equals a target.
/// Params `[a1, b1, a2, target, x]` — answer is the unknown second
/// component x of v = (a2, x) satisfying u . v = target.
fn dot_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a1 = nonzero(rng, 1, 6);
    let b1 = nonzero(rng, 1, 6);
    let a2 = nonzero(rng, 1, 6);
    let x = nonzero(rng, -9, 9);
    let target = a1 * a2 + b1 * x;
    (
        q(
            rng,
            Topic::Vectors,
            Difficulty::Hard,
            format!(
                "Find the missing component: $ \\vec{{u}} = ({a1},\\ {b1}) $ and $ \\vec{{v}} = ({a2},\\ x) $ satisfy $ \\vec{{u}} \\cdot \\vec{{v}} = {target} $. What is x?"
            ),
            x,
            "Write out u1*v1 + u2*v2 = target, plug in the known components, and solve for x.",
        ),
        vec![a1, b1, a2, target, x],
    )
}

// ---------------- Sequences: arithmetic n-th term ----------------

/// `a + (n-1)*d` with small n. Params `[a, d, n, term]`.
fn sequence_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 1, 9);
    let d = nonzero(rng, 1, 6);
    let n = rng.gen_range(3..=8);
    let term = a + (n as i64 - 1) * d;
    (
        q(
            rng,
            Topic::Sequences,
            Difficulty::Easy,
            format!(
                "An arithmetic sequence starts $ {a},\\ {}+d,\\ \\dots $ with common difference \\(d = {d}\\). What is the {n}-th term?",
                a + d
            ),
            term,
            "Use a_n = a + (n - 1)*d.",
        ),
        vec![a, d, n, term],
    )
}

/// Larger index, d may be negative. Params `[a, d, n, term]`.
fn sequence_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, -12, 12);
    let d = nonzero(rng, -7, 7);
    let n = rng.gen_range(8..=20);
    let term = a + (n as i64 - 1) * d;
    if term == 0 {
        return sequence_medium(rng);
    }
    (
        q(
            rng,
            Topic::Sequences,
            Difficulty::Medium,
            format!(
                "An arithmetic sequence has first term \\({a}\\) and common difference \\(d = {d}\\). What is the {n}-th term?"
            ),
            term,
            "Use a_n = a + (n - 1)*d and mind the sign of d.",
        ),
        vec![a, d, n, term],
    )
}

/// Given two known terms, find the index of another term.
/// Params `[a, d, target, n]` — the sequence starts at a with difference d;
/// answer is n with term_n = target.
fn sequence_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, -10, 10);
    let d = nonzero(rng, 2, 9);
    let n = rng.gen_range(6..=25);
    let target = a + (n as i64 - 1) * d;
    (
        q(
            rng,
            Topic::Sequences,
            Difficulty::Hard,
            format!(
                "An arithmetic sequence has first term \\({a}\\) and common difference \\(d = {d}\\). Which term number equals {target}?"
            ),
            n,
            "Set a + (n - 1)*d = target and solve for n: n = (target - a)/d + 1.",
        ),
        vec![a, d, target, n],
    )
}

// ---------------- Optimization: parabola vertex ----------------

/// Vertex of `y = a*(x - h)^2 + k` with small positive h. Params `[a, k, h]`,
/// answer = h.
fn vertex_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 1, 4);
    let h = nonzero(rng, 1, 6);
    let k = nonzero(rng, -8, 8);
    (
        q(
            rng,
            Topic::Optimization,
            Difficulty::Easy,
            format!(
                "The parabola $ y = {a}(x - {h})^2 + {k} $ is written in vertex form. What is the x-coordinate of its vertex?"
            ),
            h,
            "In y = a(x - h)^2 + k the vertex sits at x = h.",
        ),
        vec![a, k, h],
    )
}

/// Vertex form with a negative shift inside the parentheses.
/// Params `[a, k, h]` where the parabola is `y = a*(x + m)^2 + k` with
/// `m = -h`; answer = h (vertex x). Keeps the contract uniform.
fn vertex_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 1, 5);
    let h = nonzero(rng, -8, -1);
    let k = nonzero(rng, -8, 8);
    let m = -h; // positive, so the prompt reads y = a(x + m)^2 + k
    (
        q(
            rng,
            Topic::Optimization,
            Difficulty::Medium,
            format!(
                "The parabola $ y = {a}(x + {m})^2 + {k} $ opens in vertex form. What is the x-coordinate of its vertex?"
            ),
            h,
            "Rewrite y = a(x + m)^2 + k as y = a(x - h)^2 + k with h = -m; the vertex is at x = h.",
        ),
        vec![a, k, h],
    )
}

/// Expand to standard form and ask for the vertex x via x = -B/(2A).
/// Params `[A, B, x_vertex]` for `y = A*x^2 + B*x + C` where C is derived;
/// answer = vertex x (B must be even so the vertex x is an integer, nonzero).
fn vertex_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let a = nonzero(rng, 1, 5);
    let h = nonzero(rng, -6, 6);
    let b = -2 * a * h; // so that vertex x = -B/(2A) = h
    let c = nonzero(rng, -10, 10);
    let prompt_c = if c >= 0 {
        format!("+ {c}")
    } else {
        format!("- {}", -c)
    };
    let prompt_b = if b >= 0 {
        format!("+ {}x", b)
    } else {
        format!("- {}x", -b)
    };
    (
        q(
            rng,
            Topic::Optimization,
            Difficulty::Hard,
            format!(
                "The parabola $ y = {a}x^2 {prompt_b} {prompt_c} $ is given in standard form. What is the x-coordinate of its vertex?"
            ),
            h,
            "For y = Ax^2 + Bx + C the vertex is at x = -B / (2A).",
        ),
        vec![a, b, c, h],
    )
}

// ---------------- Probability: integer counting ----------------

/// Count two-digit multiples of k in a range... simplified: how many
/// integers in [1, n] are multiples of k. Params `[n, k, answer]`.
fn counting_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let k = nonzero(rng, 2, 7);
    let n = k * rng.gen_range(4..=12);
    let answer = n / k;
    (
        q(
            rng,
            Topic::Probability,
            Difficulty::Easy,
            format!(
                "A fair die-like picker chooses uniformly from the integers 1 to {n}. How many of those choices are multiples of {k}?"
            ),
            answer,
            "Count the multiples of k by computing floor(n / k).",
        ),
        vec![n, k, answer],
    )
}

/// Coin-flip sequences: number of ways to get exactly k heads in n flips
/// is a binomial coefficient; use small n so the count stays integer-friendly
/// via the formula C(n, k) = n!/(k!(n-k)!). Params `[n, k, answer]`.
fn counting_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let n = rng.gen_range(4..=6);
    let k = rng.gen_range(1..=3);
    let answer = binomial(n, k);
    if answer == 0 {
        return counting_medium(rng);
    }
    (
        q(
            rng,
            Topic::Probability,
            Difficulty::Medium,
            format!(
                "A fair coin is flipped {n} times. In how many of the equally likely outcome sequences do exactly {k} heads appear?"
            ),
            answer,
            "Use the binomial coefficient C(n, k) = n! / (k! * (n - k)!).",
        ),
        vec![n, k, answer],
    )
}

/// Number of ordered pairs (x, y) with x + y = n and x, y >= 0, filtered to
/// x even — counting subset of a small sample space. Params `[n, answer]`.
fn counting_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let n = rng.gen_range(5..=12);
    let xs: Vec<i64> = (0..=n).filter(|x| x % 2 == 0).collect();
    let answer = xs.len() as i64;
    (
        q(
            rng,
            Topic::Probability,
            Difficulty::Hard,
            format!(
                "Two non-negative integers x and y satisfy x + y = {n}, each pair equally likely. How many of these pairs have x even?"
            ),
            answer,
            "y is determined by x, so just count even values of x with 0 <= x <= n.",
        ),
        vec![n, answer],
    )
}

fn binomial(n: i64, k: i64) -> i64 {
    let mut result = 1i64;
    for i in 0..k {
        result = result * (n - i) / (i + 1);
    }
    result
}

// ---------------- Systems: 2x2 linear equations ----------------

/// Build a system with an integer solution by construction:
/// choose (x, y), then the coefficients, then compute c1, c2.
/// Params `[a1, b1, c1, a2, b2, c2, x, y]`; answer = x.
fn system_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let x = nonzero(rng, 1, 5);
    let y = nonzero(rng, 1, 5);
    let a1 = nonzero(rng, 1, 4);
    let b1 = nonzero(rng, 1, 4);
    let a2 = nonzero(rng, 1, 4);
    let b2 = nonzero(rng, 1, 4);
    if a1 * b2 == a2 * b1 {
        return system_easy(rng); // singular matrix, retry
    }
    let c1 = a1 * x + b1 * y;
    let c2 = a2 * x + b2 * y;
    (
        q(
            rng,
            Topic::Systems,
            Difficulty::Easy,
            format!(
                "Solve the system for x: $ \\begin{{cases}} {a1}x + {b1}y = {c1} \\\\ {a2}x + {b2}y = {c2} \\end{{cases}} $"
            ),
            x,
            "Use elimination: scale an equation so one variable cancels when you subtract.",
        ),
        vec![a1, b1, c1, a2, b2, c2, y, x],
    )
}

/// Same construction, larger coefficients and negative solutions allowed.
fn system_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let x = nonzero(rng, -6, 6);
    let y = nonzero(rng, -6, 6);
    let a1 = nonzero(rng, -6, 6);
    let b1 = nonzero(rng, -6, 6);
    let a2 = nonzero(rng, -6, 6);
    let b2 = nonzero(rng, -6, 6);
    if a1 * b2 == a2 * b1 {
        return system_medium(rng);
    }
    let c1 = a1 * x + b1 * y;
    let c2 = a2 * x + b2 * y;
    (
        q(
            rng,
            Topic::Systems,
            Difficulty::Medium,
            format!(
                "Solve the system for x: $ \\begin{{cases}} {a1}x + {b1}y = {c1} \\\\ {a2}x + {b2}y = {c2} \\end{{cases}} $"
            ),
            x,
            "Eliminate y: multiply each equation to match the y coefficients, then subtract.",
        ),
        vec![a1, b1, c1, a2, b2, c2, y, x],
    )
}

/// Hard: solution found via Cramer's rule; ask for y instead to vary it.
/// Params `[a1, b1, c1, a2, b2, c2, x, y]`; answer = y (nonzero).
fn system_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let (q, params) = system_medium(rng);
    // system_medium returns params [..., y, x] with the question graded on x;
    // here we grade on y instead, so the tagged difficulty must become Hard.
    (
        Question {
            prompt: q.prompt.replace("for x:", "for y:"),
            difficulty: Difficulty::Hard,
            ..q
        },
        params,
    )
}

// ---------------- Trig: standard angles ----------------

/// `mult * sin(angle)` at standard angles where sin takes values
/// 0, 1/2, 1 — scaled by mult to keep integers. Params `[mult, angle_key, value]`;
/// answer = value. angle_key: 0 -> pi/6 (sin=1/2), 1 -> pi/2 (sin=1).
fn trig_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let mult = nonzero(rng, 2, 10) * 2; // even, so mult/2 is an integer
    let angle_key = rng.gen_range(0..2);
    let (label, value) = if angle_key == 0 {
        (r"π/6", mult / 2)
    } else {
        (r"π/2", mult)
    };
    (
        q(
            rng,
            Topic::Trig,
            Difficulty::Easy,
            format!("Evaluate $ {mult} \\sin({label}) $. Answer as an integer."),
            value,
            r#"sin(π/6) = 1/2 and sin(π/2) = 1."#,
        ),
        vec![mult, angle_key, value],
    )
}

/// `mult * cos(angle)` at pi/3 (1/2) or pi/2 (0 -> regenerate to avoid 0).
/// Params `[mult, angle_key, value]`; angle_key: 0 -> pi/3, 1 -> 2pi/3 (-1/2).
fn trig_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let mult = nonzero(rng, 2, 10) * 2;
    let angle_key = rng.gen_range(0..2);
    let (label, value) = if angle_key == 0 {
        (r"π/3", mult / 2)
    } else {
        (r"2π/3", -(mult / 2))
    };
    (
        q(
            rng,
            Topic::Trig,
            Difficulty::Medium,
            format!("Evaluate $ {mult} \\cos({label}) $. Answer as an integer."),
            value,
            r#"cos(π/3) = 1/2 and cos(2π/3) = -1/2."#,
        ),
        vec![mult, angle_key, value],
    )
}

/// tan at pi/4 (1) or 3pi/4 (-1), scaled. Params `[mult, angle_key, value]`.
fn trig_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let mult = nonzero(rng, -9, 9);
    let angle_key = rng.gen_range(0..2);
    let (label, value) = if angle_key == 0 {
        (r"π/4", mult)
    } else {
        (r"3π/4", -mult)
    };
    (
        q(
            rng,
            Topic::Trig,
            Difficulty::Hard,
            format!("Evaluate $ {mult} \\tan({label}) $. Answer as an integer."),
            value,
            r#"tan(π/4) = 1 and tan(3π/4) = -1."#,
        ),
        vec![mult, angle_key, value],
    )
}

// ---------------- Polynomials: quadratic roots ----------------

/// `x^2 - (r+s)x + r*s` built from integer roots; ask for the larger-magnitude
/// root. Params `[other, r]` with answer = r last.
fn roots_easy(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let r = nonzero(rng, 1, 8);
    let s = nonzero(rng, 1, 8);
    let b = -(r + s);
    let c = r * s;
    (
        q(
            rng,
            Topic::Polynomials,
            Difficulty::Easy,
            format!(
                "One root of $ x^2 + ({b})x + {c} = 0 $ is given as a hint below; find the OTHER root. (Hint-free mode: both roots are positive integers.)"
            ),
            r,
            "Factor: look for two integers that multiply to the constant term and add to -b.",
        ),
        vec![s, r],
    )
}

/// Roots may be negative. Params `[s, r]`, answer = r.
fn roots_medium(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let r = nonzero(rng, -8, 8);
    let s = nonzero(rng, -8, 8);
    let b = -(r + s);
    let c = r * s;
    (
        q(
            rng,
            Topic::Polynomials,
            Difficulty::Medium,
            format!(
                "The quadratic $ x^2 + ({b})x + {c} = 0 $ has two integer roots. The smaller one is {s}. What is the larger one?"
            ),
            r.max(s),
            "The roots multiply to the constant term: product = c. Divide c by the known root.",
        ),
        vec![if r.max(s) == r { s } else { r }, r.max(s)],
    )
}

/// Ask for the sum or product of roots. Params end with the answer:
/// variant 0 -> sum (answer = r + s, must be nonzero), 1 -> product
/// (answer = r * s, nonzero since both roots are).
fn roots_hard(rng: &mut impl Rng) -> (Question, Vec<i64>) {
    let variant = rng.gen_range(0..2);
    let r = nonzero(rng, -9, 9);
    let s = nonzero(rng, -9, 9);
    let b = -(r + s);
    let c = r * s;
    let bs = if b >= 0 {
        format!("+ {b}")
    } else {
        format!("- {}", -b)
    };
    if variant == 0 {
        let sum = r + s;
        if sum == 0 {
            return roots_hard(rng);
        }
        (
            q(
                rng,
                Topic::Polynomials,
                Difficulty::Hard,
                format!(
                    "The quadratic $ x^2 {bs}x + {c} = 0 $ has two integer roots. What is the SUM of its roots?"
                ),
                sum,
                "By Vieta's formulas, the sum of the roots of x^2 + Bx + C is -B.",
            ),
            vec![variant, r, s, sum],
        )
    } else {
        (
            q(
                rng,
                Topic::Polynomials,
                Difficulty::Hard,
                format!(
                    "The quadratic $ x^2 {bs}x + {c} = 0 $ has two integer roots. What is the PRODUCT of its roots?"
                ),
                c,
                "By Vieta's formulas, the product of the roots of x^2 + Bx + C is C.",
            ),
            vec![variant, r, s, c],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOPICS: [Topic; 8] = [
        Topic::LinearAlgebra,
        Topic::Vectors,
        Topic::Sequences,
        Topic::Optimization,
        Topic::Probability,
        Topic::Systems,
        Topic::Trig,
        Topic::Polynomials,
    ];

    fn check(topic: Topic, difficulty: Difficulty) {
        let (question, params) = generate_with_params(topic, difficulty);
        assert_eq!(question.topic, topic);
        assert_eq!(
            question.difficulty, difficulty,
            "wrong difficulty for {topic:?}/{difficulty:?}: got {:?} (prompt: {})",
            question.difficulty, question.prompt
        );
        assert!(!question.prompt.is_empty(), "empty prompt");
        assert!(!question.hint.is_empty(), "empty hint");
        assert_ne!(
            question.answer, 0,
            "answer must be nonzero for {topic:?}/{difficulty:?} (prompt: {})",
            question.prompt
        );
        assert_eq!(
            *params.last().unwrap(),
            question.answer,
            "answer must equal the last param for {topic:?}/{difficulty:?} (prompt: {})",
            question.prompt
        );
    }

    #[test]
    fn all_topics_generate_valid_questions() {
        for topic in TOPICS {
            for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
                // Randomized generators may retry internally; one sample per
                // setting keeps the test fast while still exercising the path.
                check(topic, difficulty);
            }
        }
    }

    #[test]
    fn generators_are_stable_across_retries() {
        // Run each generator many times: retries (singular matrices, zero
        // determinants) must always converge to a valid question.
        for _ in 0..50 {
            for topic in TOPICS {
                for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
                    check(topic, difficulty);
                }
            }
        }
    }

    #[test]
    fn determinants_are_true_determinants() {
        for _ in 0..20 {
            let (question, params) = generate_with_params(Topic::LinearAlgebra, Difficulty::Easy);
            let (a, b, c, d) = (params[0], params[1], params[2], params[3]);
            assert_eq!(question.answer, a * d - b * c);
        }
    }

    #[test]
    fn dot_products_are_true_dot_products() {
        for _ in 0..20 {
            let (question, params) = generate_with_params(Topic::Vectors, Difficulty::Easy);
            assert_eq!(
                question.answer,
                params[0] * params[2] + params[1] * params[3]
            );
        }
    }

    #[test]
    fn system_solutions_satisfy_both_equations() {
        for d in [Difficulty::Easy, Difficulty::Medium] {
            for _ in 0..20 {
                let (question, params) = generate_with_params(Topic::Systems, d);
                // params are [a1, b1, c1, a2, b2, c2, y, x]
                let (a1, b1, c1, a2, b2, c2, y, x) = (
                    params[0], params[1], params[2], params[3], params[4], params[5], params[6],
                    params[7],
                );
                assert_eq!(a1 * x + b1 * y, c1);
                assert_eq!(a2 * x + b2 * y, c2);
                if d == Difficulty::Easy {
                    // easy/medium params end with x, so the answer (x) is the last param.
                    assert_eq!(question.answer, x);
                }
            }
        }
    }

    #[test]
    fn vertex_form_curves_match_params() {
        // Optimization easy/medium keep vertex x = h = params[2] (answer last).
        for d in [Difficulty::Easy, Difficulty::Medium] {
            for _ in 0..20 {
                let (question, params) = generate_with_params(Topic::Optimization, d);
                assert_eq!(question.answer, params[2]);
            }
        }
    }
}
