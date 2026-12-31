//! Structured "visual solution" payloads.
//!
//! For every rule-based question we derive, alongside the question itself, a
//! `VisualPayload`: step-by-step solution text (with the real numbers from
//! the generated question) plus curve/point data the frontend can draw on a
//! canvas. The frontend only *evaluates* simple polynomial coefficients —
//! it never executes anything the server sends, so this stays XSS-safe.

use serde::{Deserialize, Serialize};

use crate::generator::{Difficulty, Topic};

/// One line of the step-by-step solution. Rendered with KaTeX on the client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolutionStep {
    pub text: String,
}

/// A curve the client draws by evaluating `y = c0 + c1*x + c2*x^2` and
/// sampling `x` across the viewport. Pure data — no server code runs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Curve {
    /// Legend label, e.g. "y = 3x + 5".
    pub label: String,
    /// Fill the region between the curve and the x-axis (integrals topic).
    pub fill: bool,
    pub c0: f64,
    pub c1: f64,
    pub c2: f64,
    /// CSS color.
    pub color: String,
}

/// A notable point: solution/intersection, limit target, or integration bound.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    /// Open (hollow) marker for limit holes where the function is undefined.
    pub open: bool,
    pub label: String,
}

/// Suggested camera window so the interesting region is always visible.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Window {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualPayload {
    pub steps: Vec<SolutionStep>,
    pub curves: Vec<Curve>,
    pub points: Vec<Point>,
    pub window: Window,
}

const BLUE: &str = "#60a5fa";
const ORANGE: &str = "#fbbf24";
const GREEN: &str = "#34d399";

fn curve(label: &str, c0: f64, c1: f64, c2: f64, color: &str) -> Curve {
    Curve {
        label: label.to_string(),
        fill: false,
        c0,
        c1,
        c2,
        color: color.to_string(),
    }
}

fn point(x: f64, y: f64, label: &str) -> Point {
    Point {
        x,
        y,
        open: false,
        label: label.to_string(),
    }
}

fn hole(x: f64, y: f64, label: &str) -> Point {
    Point {
        open: true,
        ..point(x, y, label)
    }
}

fn steps(texts: &[String]) -> Vec<SolutionStep> {
    texts
        .iter()
        .map(|t| SolutionStep { text: t.clone() })
        .collect()
}

/// Build the visual payload for a rule-generated question. `params` carries
/// the exact coefficients used to build the question, so every number shown
/// in the steps/curves is consistent with the prompt.
pub fn visual_for(
    topic: Topic,
    difficulty: Difficulty,
    answer: i64,
    params: &[i64],
) -> VisualPayload {
    match (topic, difficulty) {
        (Topic::Algebra, Difficulty::Easy) => algebra_easy(params),
        (Topic::Algebra, Difficulty::Medium) => algebra_medium(params),
        (Topic::Algebra, Difficulty::Hard) => match params[0] {
            0 => algebra_hard_sub(params),
            1 => algebra_hard_both(params),
            _ => algebra_hard_paren(params),
        },
        (Topic::Derivatives, _) => match difficulty {
            Difficulty::Easy => derivative_easy(params),
            Difficulty::Medium => derivative_medium(params),
            Difficulty::Hard => derivative_hard(params),
        },
        (Topic::Limits, _) => match difficulty {
            Difficulty::Easy => limit_easy(params),
            Difficulty::Medium => limit_medium(params),
            Difficulty::Hard => limit_hard(params),
        },
        (Topic::Integrals, _) => match difficulty {
            Difficulty::Easy => integral_easy(params),
            Difficulty::Medium => integral_medium(params),
            Difficulty::Hard => integral_hard(params),
        },
        (Topic::LinearAlgebra, _) => match difficulty {
            Difficulty::Easy => det_easy(params),
            Difficulty::Medium => det_medium(params),
            Difficulty::Hard => det_hard(params),
        },
        (Topic::Vectors, _) => match difficulty {
            Difficulty::Easy => dot_easy_visual(params),
            Difficulty::Medium => dot_medium_visual(params),
            Difficulty::Hard => dot_hard_visual(params),
        },
        (Topic::Sequences, _) => match difficulty {
            Difficulty::Easy => sequence_easy_visual(params),
            Difficulty::Medium => sequence_medium_visual(params),
            Difficulty::Hard => sequence_hard_visual(params),
        },
        (Topic::Optimization, _) => match difficulty {
            Difficulty::Easy => vertex_easy_visual(params),
            Difficulty::Medium => vertex_medium_visual(params),
            Difficulty::Hard => vertex_hard_visual(params),
        },
        (Topic::Probability, _) => match difficulty {
            Difficulty::Easy => counting_easy_visual(params),
            Difficulty::Medium => counting_medium_visual(params),
            Difficulty::Hard => counting_hard_visual(params),
        },
        (Topic::Systems, _) => match difficulty {
            Difficulty::Easy => system_easy_visual(params),
            Difficulty::Medium => system_medium_visual(params),
            Difficulty::Hard => system_hard_visual(params),
        },
        (Topic::Trig, _) => match difficulty {
            Difficulty::Easy => trig_easy_visual(params),
            Difficulty::Medium => trig_medium_visual(params),
            Difficulty::Hard => trig_hard_visual(params),
        },
        (Topic::Polynomials, _) => match difficulty {
            Difficulty::Easy => roots_easy_visual(params),
            Difficulty::Medium => roots_medium_visual(params),
            Difficulty::Hard => roots_hard_visual(params),
        },
    }
    .with_solution_point(answer)
}

impl VisualPayload {
    /// Append a marker at the question's answer so the student sees the
    /// numeric answer sitting on the graph.
    fn with_solution_point(mut self, answer: i64) -> Self {
        self.points
            .push(point(answer as f64, 0.0, &format!("answer: x = {answer}")));
        self
    }

    fn window(x_min: f64, x_max: f64, y_min: f64, y_max: f64) -> Self {
        VisualPayload {
            steps: vec![],
            curves: vec![],
            points: vec![],
            window: Window {
                x_min,
                x_max,
                y_min,
                y_max,
            },
        }
    }
}

// ---------------- Algebra ----------------

/// `a*x = c`
fn algebra_easy(p: &[i64]) -> VisualPayload {
    let (a, c) = (p[0] as f64, p[1] as f64);
    let mut v = VisualPayload::window(-1.0, 14.0, -2.0, c.max(12.0) + 4.0);
    v.steps = steps(&[
        format!("We need to solve \\({a:.0}x = {c:.0}\\)."),
        format!(
            "Divide both sides by {a:.0} to isolate \\(x\\): \\(x = \\frac{{{c:.0}}}{{{a:.0}}}\\)."
        ),
        format!("So \\(x = {c:.0} \\div {a:.0}\\)."),
    ]);
    v.curves = vec![
        curve(&format!("y = {a:.0}x"), 0.0, a, 0.0, BLUE),
        curve(&format!("y = {c:.0}"), c, 0.0, 0.0, ORANGE),
    ];
    v.points = vec![point(p[2] as f64, c, &format!("solution: x = {}", p[2]))];
    v
}

/// `a*x + b = c`
fn algebra_medium(p: &[i64]) -> VisualPayload {
    let (a, b, c) = (p[0] as f64, p[1] as f64, p[2] as f64);
    let x = p[3];
    let mut v = VisualPayload::window(-1.0, 14.0, -2.0, c.max(12.0) + 4.0);
    v.steps = steps(&[
        format!("Start with \\({a:.0}x + {b:.0} = {c:.0}\\)."),
        format!(
            "Subtract {b:.0} from both sides: \\({a:.0}x = {}\\).",
            c - b
        ),
        format!(
            "Divide both sides by {a:.0}: \\(x = \\frac{{{}-{b:.0}}}{{{a:.0}}}\\).",
            c as i64
        ),
        format!("So \\(x = {x}\\)."),
    ]);
    v.curves = vec![
        curve(&format!("y = {a:.0}x + {b:.0}"), b, a, 0.0, BLUE),
        curve(&format!("y = {c:.0}"), c, 0.0, 0.0, ORANGE),
    ];
    v.points = vec![point(x as f64, c, &format!("solution: x = {x}"))];
    v
}

/// `a*x - b = d`
fn algebra_hard_sub(p: &[i64]) -> VisualPayload {
    let (a, b, d) = (p[1] as f64, p[2] as f64, p[3] as f64);
    let x = p[4];
    let mut v = VisualPayload::window(-1.0, 14.0, -2.0, d.max(12.0) + 4.0);
    v.steps = steps(&[
        format!("Start with \\({a:.0}x - {b:.0} = {d:.0}\\)."),
        format!("Add {b:.0} to both sides: \\({a:.0}x = {}\\).", d + b),
        format!(
            "Divide both sides by {a:.0}: \\(x = \\frac{{{}}}{{{a:.0}}}\\).",
            (d + b) as i64
        ),
        format!("So \\(x = {x}\\)."),
    ]);
    v.curves = vec![
        curve(&format!("y = {a:.0}x - {b:.0}"), -b, a, 0.0, BLUE),
        curve(&format!("y = {d:.0}"), d, 0.0, 0.0, ORANGE),
    ];
    v.points = vec![point(x as f64, d, &format!("solution: x = {x}"))];
    v
}

/// `a*x + b = c*x + d` — two lines crossing at the solution.
fn algebra_hard_both(p: &[i64]) -> VisualPayload {
    let (a, b, c2, d) = (p[1] as f64, p[2] as f64, p[3] as f64, p[4] as f64);
    let x = p[5];
    let mut v = VisualPayload::window(-1.0, 14.0, -2.0, d.max(a * 13.0 + b) + 4.0);
    v.steps = steps(&[
        format!("Start with \\({a:.0}x + {b:.0} = {c2:.0}x + {d:.0}\\)."),
        format!("Move the x terms left: \\({:.0}x = {}\\).", a - c2, d - b),
        format!(
            "Divide both sides by {:.0}: \\(x = \\frac{{{}-{b:.0}}}{{{:.0}}}\\).",
            a - c2,
            d as i64,
            a - c2
        ),
        format!("So \\(x = {x}\\) — the lines cross there."),
    ]);
    v.curves = vec![
        curve(&format!("y = {a:.0}x + {b:.0}"), b, a, 0.0, BLUE),
        curve(&format!("y = {c2:.0}x + {d:.0}"), d, c2, 0.0, ORANGE),
    ];
    v.points = vec![point(
        x as f64,
        a * x as f64 + b,
        &format!("solution: x = {x}"),
    )];
    v
}

/// `a*(x + inner) = d`
fn algebra_hard_paren(p: &[i64]) -> VisualPayload {
    let (a, inner, d) = (p[1] as f64, p[2] as f64, p[3] as f64);
    let x = p[4];
    let mut v = VisualPayload::window(-1.0, 14.0, -2.0, d.max(12.0) + 4.0);
    v.steps = steps(&[
        format!("Start with \\({a:.0}(x + {inner:.0}) = {d:.0}\\)."),
        format!("Divide both sides by {a:.0}: \\(x + {inner:.0} = \\frac{{{d:.0}}}{{{a:.0}}}\\)."),
        format!("Subtract {inner:.0} from both sides: \\(x = \\frac{{{d:.0}}}{{{a:.0}}} - {inner:.0}\\)."),
        format!("So \\(x = {x}\\)."),
    ]);
    v.curves = vec![
        curve(
            &format!("y = {a:.0}(x + {inner:.0})"),
            a * inner,
            a,
            0.0,
            BLUE,
        ),
        curve(&format!("y = {d:.0}"), d, 0.0, 0.0, ORANGE),
    ];
    v.points = vec![point(x as f64, d, &format!("solution: x = {x}"))];
    v
}

// ---------------- Derivatives ----------------

/// `d/dx (a*x + b) = a` — show the line and its constant slope.
fn derivative_easy(p: &[i64]) -> VisualPayload {
    let (a, b) = (p[0] as f64, p[1] as f64);
    let sign = if b < 0.0 {
        format!("{}", b)
    } else {
        format!("+{b:.0}")
    };
    let mut v = VisualPayload::window(-2.0, 10.0, -10.0, a * 10.0 + b.abs() + 4.0);
    v.steps = steps(&[
        format!("For \\(f(x) = {a:.0}x {sign}\\), apply the power rule term by term."),
        format!("\\(\\frac{{d}}{{dx}}({a:.0}x) = {a:.0}\\) — the slope of the line."),
        format!("\\(\\frac{{d}}{{dx}}({b:.0}) = 0\\) — constants vanish."),
        format!("So the derivative is \\({a:.0}\\): the slope never changes."),
    ]);
    v.curves = vec![
        curve(&format!("f(x) = {a:.0}x {sign}"), b, a, 0.0, BLUE),
        curve(&format!("f'(x) = {a:.0}"), a as f64, 0.0, 0.0, GREEN),
    ];
    v.points = vec![hole(0.0, a, "slope is constant")];
    v
}

/// `f(x) = a*x^2`, coefficient of x in f'(x) = 2a.
fn derivative_medium(p: &[i64]) -> VisualPayload {
    let a = p[0] as f64;
    let slope = p[1] as f64;
    let mut v = VisualPayload::window(-2.0, 6.0, -6.0, a * 36.0 + 4.0);
    v.steps = steps(&[
        format!(
            "With \\(f(x) = {a:.0}x^2\\), the power rule gives \\(\\frac{{d}}{{dx}}(x^2) = 2x\\)."
        ),
        format!("So \\(f'(x) = {}x\\).", slope as i64),
        format!("The coefficient of x in \\(f'(x)\\) is \\({slope:.0}\\)."),
    ]);
    v.curves = vec![
        curve(&format!("f(x) = {a:.0}x^2"), 0.0, 0.0, a, BLUE),
        curve(
            &format!("f'(x) = {}x", slope as i64),
            0.0,
            slope,
            0.0,
            GREEN,
        ),
    ];
    v.points = vec![hole(0.0, 0.0, "slope at x = 0 is 0")];
    v
}

/// `f(x) = a*x^2 + b*x`, tangent line at k.
fn derivative_hard(p: &[i64]) -> VisualPayload {
    let (a, b, k) = (p[0] as f64, p[1] as f64, p[2] as f64);
    let slope = p[3] as f64;
    let yk = a * k * k + b * k;
    // Tangent line: y = slope*(x - k) + yk
    let t_c0 = slope * -k + yk;
    let mut v = VisualPayload::window(-1.0, 6.0, -6.0, a * 36.0 + b * 6.0 + 6.0);
    v.steps = steps(&[
        format!("Differentiate term by term: \\(f'(x) = {}x + {b:.0}\\).", 2.0 * a),
        format!("Plug in \\(x = {k:.0}\\): \\(f'({k:.0}) = {}\\cdot{k:.0} + {b:.0}\\).", 2.0 * a),
        format!("So \\(f'({k:.0}) = {slope:.0}\\) — that's the slope of the tangent line at \\(x = {k:.0}\\)."),
    ]);
    v.curves = vec![
        curve(&format!("f(x) = {a:.0}x^2 + {b:.0}x"), 0.0, b, a, BLUE),
        curve("tangent at k", t_c0, slope, 0.0, ORANGE),
    ];
    v.points = vec![point(k, yk, &format!("f'({k:.0}) = {slope:.0}"))];
    v
}

// ---------------- Limits ----------------

/// `lim x→a (x + b) = a + b` — continuous line, solid dot.
fn limit_easy(p: &[i64]) -> VisualPayload {
    let (a, b) = (p[0] as f64, p[1] as f64);
    let mut v = VisualPayload::window(0.0, a + 6.0, 0.0, a + b + 4.0);
    v.steps = steps(&[
        format!("\\(g(x) = x + {b:.0}\\) is continuous everywhere."),
        format!("For continuous functions the limit is just substitution:"),
        format!(
            "\\(\\lim_{{x \\to {a:.0}}} (x + {b:.0}) = {a:.0} + {b:.0} = {}\\).",
            p[2]
        ),
    ]);
    v.curves = vec![curve(&format!("g(x) = x + {b:.0}"), b, 1.0, 0.0, BLUE)];
    v.points = vec![point(a, a + b, &format!("value: {}", p[2]))];
    v
}

/// `lim x→a (x^2 - a^2)/(x - a) = 2a` — line y = x + a with a hole.
fn limit_medium(p: &[i64]) -> VisualPayload {
    let a = p[0] as f64;
    let lim = p[1] as f64;
    let mut v = VisualPayload::window(0.0, a + 5.0, 0.0, lim + a + 4.0);
    v.steps = steps(&[
        format!("Direct substitution gives \\(\\frac{{0}}{{0}}\\) — factor instead."),
        format!("\\(x^2 - {a:.0}^2 = (x - {a:.0})(x + {a:.0})\\), so \\(\\frac{{x^2 - {a:.0}^2}}{{x - {a:.0}}} = x + {a:.0}\\)."),
        format!("Now substitute: \\(\\lim_{{x \\to {a:.0}}} (x + {a:.0}) = {}\\).", lim as i64),
        format!("The graph is the line \\(y = x + {a:.0}\\) with a hole at \\(x = {a:.0}\\)."),
    ]);
    v.curves = vec![curve(
        &format!("y = x + {a:.0} (simplified)"),
        a,
        1.0,
        0.0,
        BLUE,
    )];
    v.points = vec![hole(a, lim, &format!("limit = {lim:.0}"))];
    v
}

/// `lim x→a (x^2 + b*x - (a^2 + a*b))/(x - a) = 2a + b` — line y = x + (a + b), hole.
fn limit_hard(p: &[i64]) -> VisualPayload {
    let (a, b) = (p[0] as f64, p[1] as f64);
    let lim = p[2] as f64;
    let sum = a + b;
    let mut v = VisualPayload::window(0.0, a + 5.0, 0.0, lim + sum + 4.0);
    v.steps = steps(&[
        format!("Substituting \\(x = {a:.0}\\) gives \\(\\frac{{0}}{{0}}\\)."),
        format!("The numerator factors as \\((x - {a:.0})(x + {sum:.0})\\)."),
        format!("Cancel \\((x - {a:.0})\\): the function equals \\(x + {sum:.0}\\) everywhere except \\(x = {a:.0}\\)."),
        format!("\\(\\lim_{{x \\to {a:.0}}} (x + {sum:.0}) = {}\\).", lim as i64),
    ]);
    v.curves = vec![curve(
        &format!("y = x + {sum:.0} (simplified)"),
        sum,
        1.0,
        0.0,
        BLUE,
    )];
    v.points = vec![hole(a, lim, &format!("limit = {lim:.0}"))];
    v
}

// ---------------- Integrals ----------------

fn fill(c: Curve) -> Curve {
    Curve { fill: true, ..c }
}

/// `∫₀ᵇ a dx = a*b` — shaded rectangle under y = a.
fn integral_easy(p: &[i64]) -> VisualPayload {
    let (a, b) = (p[0] as f64, p[1] as f64);
    let area = p[2] as f64;
    let mut v = VisualPayload::window(-0.5, b + 2.0, 0.0, a + 3.0);
    v.steps = steps(&[
        format!("The antiderivative of the constant \\({a:.0}\\) is \\({a:.0}x\\)."),
        format!("Evaluate at the bounds: \\([{a:.0}x]_0^{{{b:.0}}} = {a:.0}\\cdot{b:.0} - {a:.0}\\cdot 0\\)."),
        format!("So the area is \\({area:.0}\\) — the shaded rectangle."),
    ]);
    v.curves = vec![fill(curve(&format!("y = {a:.0}"), a, 0.0, 0.0, GREEN))];
    v.points = vec![
        point(0.0, 0.0, "lower bound 0"),
        point(b, 0.0, &format!("upper bound {b:.0}")),
    ];
    v
}

/// `∫₀ᵇ x dx = b²/2` — shaded triangle under y = x.
fn integral_medium(p: &[i64]) -> VisualPayload {
    let b = p[0] as f64;
    let area = p[1] as f64;
    let mut v = VisualPayload::window(-0.5, b + 2.0, 0.0, b + 3.0);
    v.steps = steps(&[
        format!("By the power rule, \\(\\int x\\,dx = \\frac{{x^2}}{{2}}\\)."),
        format!(
            "\\(\\left[\\frac{{x^2}}{{2}}\\right]_0^{{{b:.0}}} = \\frac{{{:.0}}}{{2}} - 0\\).",
            b * b
        ),
        format!("So the area is \\({area:.0}\\) — half of the triangle's bounding box."),
    ]);
    v.curves = vec![fill(curve("y = x", 0.0, 1.0, 0.0, GREEN))];
    v.points = vec![
        point(0.0, 0.0, "lower bound 0"),
        point(b, b, &format!("upper bound {b:.0}")),
    ];
    v
}

/// `∫₀ᵇ (2x + k) dx = b² + k*b` — shaded trapezoid under y = 2x + k.
fn integral_hard(p: &[i64]) -> VisualPayload {
    let (b, k) = (p[0] as f64, p[1] as f64);
    let area = p[2] as f64;
    let top = 2.0 * b + k;
    let mut v = VisualPayload::window(-0.5, b + 2.0, 0.0, top + 3.0);
    v.steps = steps(&[
        format!("Integrate term by term: \\(\\int(2x + {k:.0})\\,dx = x^2 + {k:.0}x\\)."),
        format!(
            "\\(\\left[x^2 + {k:.0}x\\right]_0^{{{b:.0}}} = ({:.0} + {:.0}) - 0\\).",
            b * b,
            k * b
        ),
        format!("So the area is \\({area:.0}\\)."),
    ]);
    v.curves = vec![fill(curve(&format!("y = 2x + {k:.0}"), k, 2.0, 0.0, GREEN))];
    v.points = vec![
        point(0.0, 0.0, "lower bound 0"),
        point(b, top, &format!("upper bound {b:.0}")),
    ];
    v
}

// ---------------- Linear Algebra (2x2 determinants) ----------------

/// Params `[a, b, c, d, det]` — matrix [[a,b],[c,d]], det = a*d - b*c.
fn det_visual(p: &[i64], heading: &str) -> VisualPayload {
    let (a, b, c, d, det) = (
        p[0] as f64,
        p[1] as f64,
        p[2] as f64,
        p[3] as f64,
        p[4] as f64,
    );
    let xs = [0.0f64, a, b, c, d];
    let ys = [0.0f64, det];
    let x_min = xs.iter().cloned().fold(f64::INFINITY, f64::min) - 1.0;
    let x_max = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 1.0;
    let y_min = ys.iter().cloned().fold(f64::INFINITY, f64::min) - 2.0;
    let y_max = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 2.0;
    let mut v = VisualPayload::window(x_min, x_max, y_min, y_max);
    v.steps = steps(&[
        format!("{heading}"),
        format!(
            "The determinant rule: \\(\\det = a\\cdot d - b\\cdot c = {:.0}\\cdot{:.0} - {:.0}\\cdot{:.0}\\).",
            a, d, b, c
        ),
        format!("So \\(\\det = {:.0} - {:.0} = {det:.0}\\).", (a * d) as f64, (b * c) as f64),
    ]);
    v.curves = vec![
        curve(&format!("y = {det:.0} (determinant)"), det, 0.0, 0.0, GREEN),
        curve("y = 0 (axis)", 0.0, 0.0, 0.0, BLUE),
    ];
    v.points = vec![
        point(a, det, &format!("a = {a:.0}")),
        point(b, det, &format!("b = {b:.0}")),
        point(c, det, &format!("c = {c:.0}")),
        point(d, det, &format!("d = {d:.0}")),
    ];
    v
}

fn det_easy(p: &[i64]) -> VisualPayload {
    det_visual(p, "Expand the 2x2 determinant along its diagonals.")
}

fn det_medium(p: &[i64]) -> VisualPayload {
    det_visual(
        p,
        "Negative entries flip the sign of each product — work carefully.",
    )
}

fn det_hard(p: &[i64]) -> VisualPayload {
    det_visual(
        p,
        "Same rule even with a 3x3-framed prompt: the 2x2 core is a*d - b*c.",
    )
}

// ---------------- Vectors (dot products) ----------------

/// Params `[a1, b1, a2, b2, dot]` — u = (a1,b1), v = (a2,b2).
fn dot_visual(p: &[i64], heading: &str) -> VisualPayload {
    let (a1, b1, a2, b2, dot) = (
        p[0] as f64,
        p[1] as f64,
        p[2] as f64,
        p[3] as f64,
        p[4] as f64,
    );
    let xs = [0.0f64, a1, b1, a2, b2];
    let ys = [0.0f64, dot, a1, b1, a2, b2];
    let x_min = xs.iter().cloned().fold(f64::INFINITY, f64::min) - 1.0;
    let x_max = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 1.0;
    let y_min = ys.iter().cloned().fold(f64::INFINITY, f64::min) - 2.0;
    let y_max = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 2.0;
    let mut v = VisualPayload::window(x_min, x_max, y_min, y_max);
    v.steps = steps(&[
        format!("{heading}"),
        format!(
            "Dot product: \\(u \\cdot v = a_1 a_2 + b_1 b_2 = {:.0}\\cdot{:.0} + {:.0}\\cdot{:.0}\\).",
            a1, a2, b1, b2
        ),
        format!("So \\(u \\cdot v = {:.0} + {:.0} = {dot:.0}\\).", a1 * a2, b1 * b2),
    ]);
    v.curves = vec![curve(
        &format!("y = {dot:.0} (dot product value)"),
        dot,
        0.0,
        0.0,
        GREEN,
    )];
    v.points = vec![
        point(a1, a1, &format!("u: ({} , {})", p[0], p[1])),
        point(b1, b1, &format!("u: ({} , {})", p[0], p[1])),
        point(a2, a2, &format!("v: ({} , {})", p[2], p[3])),
        point(b2, b2, &format!("v: ({} , {})", p[2], p[3])),
    ];
    v
}

fn dot_easy_visual(p: &[i64]) -> VisualPayload {
    dot_visual(
        p,
        "Component pairs of the two vectors are the marked points.",
    )
}

fn dot_medium_visual(p: &[i64]) -> VisualPayload {
    dot_visual(
        p,
        "A negative dot product means the vectors point opposite ways.",
    )
}

/// Params `[a1, b1, a2, target, x]` — v = (a2, x) with u·v = target.
fn dot_hard_visual(p: &[i64]) -> VisualPayload {
    let (a1, b1, a2, target, x) = (p[0], p[1], p[2], p[3], p[4]);
    let mut v = VisualPayload::window(
        0.0f64.max(a1 as f64 - 4.0),
        (a2 as f64).max(a1 as f64) + 4.0,
        (target as f64).min(-6.0) - 2.0,
        (target as f64).max(6.0) + 2.0,
    );
    v.steps = steps(&[
        format!("Write \\(v = ({a2}, y)\\) with unknown second component."),
        format!("The dot product expands to \\({a1}\\cdot{a2} + {b1}\\cdot y = {target}\\)."),
        format!(
            "So \\({b1}\\cdot y = {}\\), giving \\(y = \\frac{{{}}}{{{b1}}} = {x}\\).",
            target - a1 * a2,
            target - a1 * a2
        ),
    ]);
    v.curves = vec![
        curve(
            &format!("y = {target:.0} (target dot product)"),
            target as f64,
            0.0,
            0.0,
            GREEN,
        ),
        curve("y = 0 (axis)", 0.0, 0.0, 0.0, BLUE),
    ];
    v.points = vec![
        point(a1 as f64, a1 as f64, "u known"),
        point(a2 as f64, x as f64, "v solved"),
    ];
    v
}

// ---------------- Sequences (arithmetic terms) ----------------

/// Params `[a, d, n, term]` — nth term of arithmetic sequence a + (n-1)d.
fn sequence_visual(p: &[i64], heading: &str) -> VisualPayload {
    let (a, d, n, term) = (p[0], p[1], p[2], p[3]);
    let xs: Vec<f64> = (1..=n).map(|i| i as f64).collect();
    let ys: Vec<f64> = xs.iter().map(|i| a as f64 + (i - 1.0) * d as f64).collect();
    let x_min = xs.iter().cloned().fold(f64::INFINITY, f64::min) - 1.0;
    let y_min = ys.iter().cloned().fold(f64::INFINITY, f64::min) - 2.0;
    let y_max = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 2.0;
    let mut v = VisualPayload::window(x_min, n as f64 + 1.0, y_min, y_max);
    v.steps = steps(&[
        format!("{heading}"),
        format!("Arithmetic formula: \\(a_n = a + (n-1)d = {a} + ({n}-1)\\cdot{d}\\)."),
        format!("So \\(a_{{ {n} }} = {term}\\) — read it straight off the line."),
    ]);
    v.curves = vec![curve(
        &format!("a(x) = {a} + (x-1)\\cdot{d}",),
        (a - d) as f64,
        d as f64,
        0.0,
        BLUE,
    )];
    let firsts: Vec<Point> = xs
        .iter()
        .zip(ys.iter())
        .take(3)
        .map(|(i, y)| point(*i, *y, &format!("term {}", *i as i64)))
        .collect();
    let mut pts = firsts;
    pts.push(point(n as f64, term as f64, &format!("a_{{{n}}} = {term}")));
    v.points = pts;
    v
}

fn sequence_easy_visual(p: &[i64]) -> VisualPayload {
    sequence_visual(p, "Each term steps up by the common difference d.")
}

fn sequence_medium_visual(p: &[i64]) -> VisualPayload {
    sequence_visual(
        p,
        "With negative a or d the terms fall — the line still tells the truth.",
    )
}

/// Params `[a, d, target, n]` — find n such that a + (n-1)d = target.
fn sequence_hard_visual(p: &[i64]) -> VisualPayload {
    let (a, d, target, n) = (p[0], p[1], p[2], p[3]);
    let xs: Vec<f64> = (1..=n).map(|i| i as f64).collect();
    let ys: Vec<f64> = xs.iter().map(|i| a as f64 + (i - 1.0) * d as f64).collect();
    let y_min = ys.iter().cloned().fold(f64::INFINITY, f64::min) - 2.0;
    let y_max = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 2.0;
    let mut v = VisualPayload::window(0.0, n as f64 + 1.0, y_min, y_max);
    v.steps = steps(&[
        format!("Set \\(a + (n-1)d = {target}\\) with \\(a = {a}\\), \\(d = {d}\\)."),
        format!(
            "\\((n-1)d = {}\\), so \\(n - 1 = \\frac{{{}}}{{{d}}} = {}\\).",
            target - a,
            target - a,
            target - a
        ),
        format!("Adding 1 gives \\(n = {n}\\)."),
    ]);
    v.curves = vec![curve(
        &format!("a(x) = {a} + (x-1)\\cdot{d}"),
        (a - d) as f64,
        d as f64,
        0.0,
        BLUE,
    )];
    v.points = vec![point(
        n as f64,
        target as f64,
        &format!("a_{{{n}}} = {target}"),
    )];
    v
}

// ---------------- Optimization (parabola vertices) ----------------

/// Params `[a, k, h]` — y = a(x - h)^2 + k; vertex (h, k). Answer h is last.
fn vertex_visual(p: &[i64], form: &str) -> VisualPayload {
    let (a, k, h) = (p[0] as f64, p[2] as f64, p[1] as f64);
    let x_min = h - 5.0;
    let x_max = h + 5.0;
    let vx = |x: f64| a * (x - h) * (x - h) + k;
    let mut v = VisualPayload::window(x_min, x_max, k - 2.0, vx(x_min).max(vx(x_max)) + 2.0);
    v.steps = steps(&[
        format!("Vertex form: \\({form}\\)."),
        format!("The squared term \\(a(x-h)^2\\) is \\(\\geq 0\\), minimized at \\(x = {h:.0}\\)."),
        format!("So the vertex (and the answer) is at \\(x = {h:.0}\\)."),
    ]);
    v.curves = vec![
        curve(
            &format!("y = {a:.0}(x - {h:.0})^2 + {k:.0}"),
            k + a * h * h,
            -2.0 * a * h,
            a,
            BLUE,
        ),
        curve(&format!("y = {k:.0} (vertex level)"), k, 0.0, 0.0, ORANGE),
    ];
    v.points = vec![point(h, k, &format!("vertex: x = {h:.0}"))];
    v
}

fn vertex_easy_visual(p: &[i64]) -> VisualPayload {
    vertex_visual(p, "y = a(x - h)² + k")
}

fn vertex_medium_visual(p: &[i64]) -> VisualPayload {
    let (a, k, h) = (p[0] as f64, p[2] as f64, p[1] as f64);
    vertex_visual(
        p,
        &format!("y = {a:.0}(x + {h:.0})² + {k:.0} — the minus sign is already folded in"),
    )
}

/// Params `[A, B, C, h]` — y = Ax^2 + Bx + C with vertex at x = h.
fn vertex_hard_visual(p: &[i64]) -> VisualPayload {
    let (a, b, c, h) = (p[0] as f64, p[1] as f64, p[2] as f64, p[3] as f64);
    let k = a * h * h + b * h + c;
    let x_min = h - 5.0;
    let x_max = h + 5.0;
    let px = |x: f64| a * x * x + b * x + c;
    let mut v = VisualPayload::window(x_min, x_max, k - 2.0, px(x_min).max(px(x_max)) + 2.0);
    v.steps = steps(&[
        format!("For \\(y = Ax^2 + Bx + C\\), the vertex sits at \\(x = -\\frac{{B}}{{2A}}\\)."),
        format!(
            "\\(x = -\\frac{{{b:.0}}}{{2\\cdot{a:.0}}} = -\\frac{{{b:.0}}}{{{:.0}}} = {h:.0}\\).",
            2.0 * a
        ),
        format!("So the minimum/maximum happens at \\(x = {h:.0}\\)."),
    ]);
    v.curves = vec![
        curve(&format!("y = {a:.0}x^2 + {b:.0}x + {c:.0}"), c, b, a, BLUE),
        curve(&format!("y = {k:.0} (vertex level)"), k, 0.0, 0.0, ORANGE),
    ];
    v.points = vec![point(h, k, &format!("vertex: x = {h:.0}"))];
    v
}

// ---------------- Probability (counting) ----------------

/// Params `[n, k, answer]` — how many integers in 0..=n are multiples of k.
fn counting_easy_visual(p: &[i64]) -> VisualPayload {
    let (n, k, answer) = (p[0], p[1], p[2]);
    let mut v = VisualPayload::window(-1.0, n as f64 + 1.0, -2.0, n as f64 + 3.0);
    v.steps = steps(&[
        format!("Count integers \\(0 \\leq x \\leq {n}\\) that are multiples of \\({k}\\)."),
        format!(
            "They are \\(0, {k}, {}\\), … — one every \\({k}\\) steps.",
            k * (n / k)
        ),
        format!(
            "That gives \\(\\lfloor n/k \\rfloor = \\lfloor {n}/{k} \\rfloor = {answer}\\) values."
        ),
    ]);
    v.curves = vec![fill(curve(
        &format!("y = {answer:.0} (count)"),
        answer as f64,
        0.0,
        0.0,
        GREEN,
    ))];
    let marks: Vec<Point> = (0..=n / k)
        .map(|i| point((i * k) as f64, 0.0, &format!("{}·{k}", i)))
        .collect();
    v.points = marks;
    v
}

/// Params `[n, k, answer]` — binomial coefficient C(n, k), n small (4..6).
fn counting_medium_visual(p: &[i64]) -> VisualPayload {
    let (n, k, answer) = (p[0], p[1], p[2]);
    let row: Vec<i64> = (0..=n).map(|i| choose(n, i)).collect();
    let max_row = row.iter().cloned().max().unwrap_or(1);
    let mut v = VisualPayload::window(-1.0, n as f64 + 1.0, -2.0, max_row as f64 + 3.0);
    v.steps = steps(&[
        format!("\\(\\binom{{{n}}}{{{k}}}\\) counts the ways to pick \\({k}\\) items from \\({n}\\)."),
        format!("\\(\\binom{{{n}}}{{{k}}} = \\frac{{{n}!}}{{{k}!({n}-{k})!}} = \\frac{{{}}}{{{}\\cdot{}}}\\).", factorial(n), factorial(k), factorial(n - k)),
        format!("The \\({k}\\)-th entry of row \\({n}\\) of Pascal's triangle is \\({answer}\\)."),
    ]);
    v.curves = vec![fill(curve(
        &format!("y = {answer:.0} (count)"),
        answer as f64,
        0.0,
        0.0,
        GREEN,
    ))];
    let marks: Vec<Point> = (0..=n)
        .map(|i| point(i as f64, 0.0, &format!("C({n},{i}) = {}", row[i as usize])))
        .collect();
    v.points = marks;
    v
}

/// Params `[n, answer]` — count even x in 0..=n paired with n - x.
fn counting_hard_visual(p: &[i64]) -> VisualPayload {
    let (n, answer) = (p[0], p[1]);
    let evens: Vec<i64> = (0..=n).filter(|x| x % 2 == 0).collect();
    let ys: Vec<f64> = evens.iter().map(|x| (n - x) as f64).collect();
    let y_max = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let mut v = VisualPayload::window(-1.0, n as f64 + 1.0, -2.0, y_max + 3.0);
    v.steps = steps(&[
        format!("Pairs \\((x, {n}-x)\\) with \\(0 \\leq x \\leq {n}\\) and \\(x\\) even."),
        format!(
            "Even \\(x\\): \\(0, 2, \\ldots, {}\\) — every second integer.",
            evens[evens.len() - 1]
        ),
        format!("Counting them: \\({answer}\\) pairs."),
    ]);
    v.curves = vec![curve("y = n - x (pair sum)", n as f64, -1.0, 0.0, BLUE)];
    let marks: Vec<Point> = evens
        .iter()
        .map(|x| point(*x as f64, (n - x) as f64, &format!("({x}, {})", n - x)))
        .collect();
    v.points = marks;
    v
}

fn factorial(n: i64) -> i64 {
    (1..=n).product()
}

fn choose(n: i64, k: i64) -> i64 {
    factorial(n) / (factorial(k) * factorial(n - k))
}

// ---------------- Systems (two equations, two unknowns) ----------------

/// Params `[a1, b1, c1, a2, b2, c2, y, x]` — lines a·x + b·y = c crossing at (x, y).
fn system_visual(p: &[i64], heading: &str, sx: i64, sy: i64) -> VisualPayload {
    let (a1, b1, c1, a2, b2, c2) = (
        p[0] as f64,
        p[1] as f64,
        p[2] as f64,
        p[3] as f64,
        p[4] as f64,
        p[5] as f64,
    );
    let fx = sx as f64;
    let fy = sy as f64;
    let mut v = VisualPayload::window(fx - 4.0, fx + 4.0, fy - 4.0, fy + 4.0);
    v.steps = steps(&[
        format!("{heading}"),
        format!(
            "Elimination: multiply to cancel a variable, then \\(x = {sx}\\) and \\(y = {sy}\\)."
        ),
        format!(
            "Check: \\({a1:.0}\\cdot{sx} + {b1:.0}\\cdot{sy} = {c1:.0}\\) and \\({a2:.0}\\cdot{sx} + {b2:.0}\\cdot{sy} = {c2:.0}\\) both hold."
        ),
    ]);
    v.curves = vec![
        curve(
            &format!("y = ({} - {a1:.0}x) / {b1:.0}", c1),
            c1 / b1,
            -a1 / b1,
            0.0,
            BLUE,
        ),
        curve(
            &format!("y = ({} - {a2:.0}x) / {b2:.0}", c2),
            c2 / b2,
            -a2 / b2,
            0.0,
            ORANGE,
        ),
    ];
    v.points = vec![point(fx, fy, &format!("solution: ({sx}, {sy})"))];
    v
}

fn system_easy_visual(p: &[i64]) -> VisualPayload {
    system_visual(
        p,
        "The two lines cross exactly at the solution.",
        p[7],
        p[6],
    )
}

fn system_medium_visual(p: &[i64]) -> VisualPayload {
    system_visual(
        p,
        "Solve by elimination, then verify in BOTH equations.",
        p[7],
        p[6],
    )
}

fn system_hard_visual(p: &[i64]) -> VisualPayload {
    system_visual(
        p,
        "The crossing point gives (x, y) — this question asks for y.",
        p[7],
        p[6],
    )
}

// ---------------- Trig (exact angle values) ----------------

/// Params `[mult, angle_key, value]`. Values shown are exact special-angle
/// evaluations, plotted as labeled points plus the answer level (no fake waves).
fn trig_points_visual(
    p: &[i64],
    heading: &str,
    angle_labels: &[&str],
    marks: &[(i64, &str)],
) -> VisualPayload {
    let (mult, value) = (p[0] as f64, p[2] as f64);
    let xs: Vec<f64> = marks.iter().map(|(x, _)| *x as f64).collect();
    let x_min = xs.iter().cloned().fold(f64::INFINITY, f64::min) - 1.0;
    let x_max = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 1.0;
    let mut v = VisualPayload::window(x_min, x_max, value - 4.0, value + 4.0);
    let mut texts = vec![heading.to_string()];
    for (label, x) in angle_labels.iter().zip(xs.iter()) {
        texts.push(format!(
            "At \\(\\theta = {label}\\) the marked point sits at \\(x = {x:.0}\\)."
        ));
    }
    texts.push(format!("So the requested value is \\({value:.0}\\)."));
    v.steps = steps(&texts);
    v.curves = vec![
        curve(&format!("y = {value:.0} (value)"), value, 0.0, 0.0, GREEN),
        curve("y = 0 (axis)", 0.0, 0.0, 0.0, BLUE),
    ];
    v.points = marks
        .iter()
        .map(|(x, label)| point(*x as f64, value, label))
        .collect();
    let _ = mult;
    v
}

fn trig_easy_visual(p: &[i64]) -> VisualPayload {
    trig_points_visual(
        p,
        "Evaluate at a special angle — the marked values are exact.",
        &[r"\pi/6", r"\pi/6"],
        &[(p[0], &format!("{} · exact value", p[2]))],
    )
}

fn trig_medium_visual(p: &[i64]) -> VisualPayload {
    trig_points_visual(
        p,
        "Special angles come from the 30-60-90 and 30-30-60 patterns.",
        &[r"\pi/3", r"2\pi/3"],
        &[(p[0], &format!("{} · exact value", p[2]))],
    )
}

fn trig_hard_visual(p: &[i64]) -> VisualPayload {
    trig_points_visual(
        p,
        "Tangent at a special angle — sign matters as much as magnitude.",
        &[r"\pi/4", r"3\pi/4"],
        &[(p[0], &format!("{} · exact value", p[2]))],
    )
}

// ---------------- Polynomials (roots and Vieta) ----------------

/// Params `[s, r]` — monic quadratic x^2 - (r+s)x + rs with roots r and s.
fn roots_visual(_p: &[i64], r: i64, s: i64, heading: &str, vieta: bool) -> VisualPayload {
    let (rf, sf) = (r as f64, s as f64);
    let x_min = rf.min(sf) - 2.0;
    let x_max = rf.max(sf) + 2.0;
    let _vy = |x: f64| x * x - (rf + sf) * x + rf * sf;
    let mut v = VisualPayload::window(x_min, x_max, -rf.max(sf).powi(2) - 2.0, 6.0);
    let last = if vieta {
        format!(
            "By Vieta: sum \\(= r + s = {}\\), product \\(= rs = {}\\) — read straight off the coefficients.",
            r + s,
            r * s
        )
    } else {
        "The parabola crosses the x-axis exactly at those two roots.".to_string()
    };
    v.steps = steps(&[
        format!("{heading}"),
        format!("The quadratic \\(x^2 - ({r}+{s})x + {r}\\cdot{s}\\) has roots \\(x = {r}\\) and \\(x = {s}\\)."),
        last,
    ]);
    v.curves = vec![
        curve(
            &format!("y = x² - {}x + {}", r + s, r * s),
            rf * sf,
            -(rf + sf),
            1.0,
            BLUE,
        ),
        curve("y = 0 (x-axis)", 0.0, 0.0, 0.0, ORANGE),
    ];
    v.points = vec![
        point(rf, 0.0, &format!("root: x = {r}")),
        point(sf, 0.0, &format!("root: x = {s}")),
    ];
    v
}

fn roots_easy_visual(p: &[i64]) -> VisualPayload {
    roots_visual(
        p,
        p[1],
        p[0],
        "Factor the quadratic to find its roots.",
        false,
    )
}

fn roots_medium_visual(p: &[i64]) -> VisualPayload {
    roots_visual(
        p,
        p[1],
        p[0],
        "Two roots — the question asks for the larger one.",
        false,
    )
}

fn roots_hard_visual(p: &[i64]) -> VisualPayload {
    let (r, s) = (p[1], p[2]);
    roots_visual(p, r, s, "Monic quadratic with roots r and s.", true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn algebra_easy_numbers_are_consistent() {
        let v = visual_for(Topic::Algebra, Difficulty::Easy, 5, &[3, 15, 5]);
        assert_eq!(v.steps.len(), 3);
        assert_eq!(v.curves.len(), 2);
        assert_eq!(v.points[0].x, 5.0);
    }

    #[test]
    fn solution_point_is_appended_for_every_topic() {
        for (topic, d, params) in [
            (Topic::Algebra, Difficulty::Easy, vec![3, 15, 5]),
            (Topic::Derivatives, Difficulty::Hard, vec![2, 3, 4, 19]),
            (Topic::Limits, Difficulty::Medium, vec![4, 8]),
            (Topic::Integrals, Difficulty::Hard, vec![3, 2, 15]),
            (Topic::LinearAlgebra, Difficulty::Easy, vec![2, 1, 3, 4, 5]),
            (Topic::LinearAlgebra, Difficulty::Hard, vec![3, 2, 1, 4, 10]),
            (Topic::Vectors, Difficulty::Easy, vec![1, 2, 3, 4, 11]),
            (Topic::Vectors, Difficulty::Hard, vec![2, 3, 4, 10, 1]),
            (Topic::Sequences, Difficulty::Easy, vec![2, 3, 5, 14]),
            (Topic::Sequences, Difficulty::Hard, vec![3, 4, 19, 5]),
            (Topic::Optimization, Difficulty::Easy, vec![2, 7, 3]),
            (Topic::Optimization, Difficulty::Hard, vec![2, -8, 3, 4]),
            (Topic::Probability, Difficulty::Hard, vec![8, 5]),
            (
                Topic::Systems,
                Difficulty::Easy,
                vec![1, 1, 3, 2, -1, 0, 0, 3],
            ),
            (
                Topic::Systems,
                Difficulty::Hard,
                vec![1, 2, 5, 3, 1, 7, 2, 1],
            ),
            (Topic::Trig, Difficulty::Medium, vec![6, 0, 3]),
            (Topic::Polynomials, Difficulty::Hard, vec![0, 2, 3, 5]),
        ] {
            let answer = *params.last().unwrap();
            let v = visual_for(topic, d, answer, &params);
            assert!(!v.steps.is_empty());
            assert!(!v.curves.is_empty());
            assert!(v.points.iter().any(|p| p.label.starts_with("answer:")));
        }
    }

    #[test]
    fn limit_medium_has_open_hole() {
        let v = visual_for(Topic::Limits, Difficulty::Medium, 8, &[4, 8]);
        assert!(v.points.iter().any(|p| p.open));
    }

    #[test]
    fn integral_curves_are_filled() {
        for (d, params) in [
            (Difficulty::Easy, vec![4, 3, 12]),
            (Difficulty::Medium, vec![4, 8]),
            (Difficulty::Hard, vec![3, 2, 15]),
        ] {
            let v = visual_for(Topic::Integrals, d, *params.last().unwrap(), &params);
            assert!(v.curves.iter().all(|c| c.fill));
        }
    }
}
