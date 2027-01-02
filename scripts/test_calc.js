// Extracts the calculator tokenizer/parser from static/index.html and runs the
// Section-A assertions with plain node (no test framework, offline friendly).
const fs = require('fs');
const path = require('path');

const html = fs.readFileSync(path.join(__dirname, '..', 'static', 'index.html'), 'utf8');

function slice(startMarker, endMarker) {
  const a = html.indexOf(startMarker);
  if (a < 0) throw new Error('marker not found: ' + startMarker);
  const b = html.indexOf(endMarker, a);
  if (b < 0) throw new Error('end marker not found: ' + endMarker);
  return html.slice(a, b);
}

// The parser block: calcTokenize + consts + calcCompile (up to calcShowError).
const body = slice(
  'function calcTokenize(src)',
  '// ---- Persistence ----'
);

const calcCompile = new Function(body + '\nreturn calcCompile;')();

let failures = 0;
function ok(label, cond, extra) {
  if (cond) { console.log('  PASS  ' + label); }
  else { failures++; console.log('  FAIL  ' + label + (extra ? '  -> ' + extra : '')); }
}
function val(label, expr, x, expected, tol) {
  let got;
  try { got = calcCompile(expr)(x); } catch (e) { got = 'threw: ' + e.message; }
  const good = typeof got === 'number' && Math.abs(got - expected) <= (tol === undefined ? 1e-9 : tol);
  ok(label + '  (' + expr + ' @ x=' + x + ' = ' + (typeof got === 'number' ? got.toFixed(6) : got) + ')', good, 'expected ' + expected);
}
function throws(label, expr) {
  let threw = false, msg = '';
  try { calcCompile(expr); } catch (e) { threw = true; msg = e.message; }
  ok(label + '  (' + expr + ')', threw, 'no error thrown');
  if (threw) console.log('        error: ' + msg);
}

console.log('--- A: comma handling ---');
val('min(x,2) at x=5 is 2', 'min(x,2)', 5, 2);
val('max(x,2) at x=5 is 5', 'max(x,2)', 5, 5);
val('2min(x,3) at x=5 is 6 (implicit multiply)', '2min(x,3)', 5, 6);
val('2max(x,3) at x=5 is 10', '2max(x,3)', 5, 10);
throws('x,2 is an error', 'x,2');
throws('min(x) is an error', 'min(x)');

console.log('--- A: digits in function names ---');
val('log2(8) is 3', 'log2(8)', 0, 3);
val('log10(100) is 2', 'log10(100)', 0, 2);
val('atan2(1,2) ~ 0.4636', 'atan2(1,2)', 0, 0.4636476090008061, 1e-9);

console.log('--- A: implicit multiplication ---');
val('x(x+1) at x=2 is 6', 'x(x+1)', 2, 6);
val('(x+1)(x-1) at x=3 is 8', '(x+1)(x-1)', 3, 8);
val('2(x+1) at x=2 is 6', '2(x+1)', 2, 6);
val('2(3) is 6', '2(3)', 0, 6);
val('sin(x) at 0 is 0', 'sin(x)', 0, 0);
val('sin x at 0 is 0', 'sin x', 0, 0);
val('2sin(x)+1 at 0 is 1', '2sin(x)+1', 0, 1);
val('2x at x=3 is 6', '2x', 3, 6);
val('x sin(x) at pi/2 is pi/2', 'x sin(x)', Math.PI / 2, Math.PI / 2);
val('pi(x) at 2 is 2pi', 'pi(x)', 2, 2 * Math.PI);
val('sqrt 2 is sqrt(2)', 'sqrt 2', 0, Math.SQRT2);
val('2^-1 is 0.5', '2^-1', 0, 0.5);
val('-x^2 at 3 is -9', '-x^2', 3, -9);
val('(-x)^2 at 3 is 9', '(-x)^2', 3, 9);

console.log('--- sanity: existing behaviour still works ---');
val('e^(-x^2) at 0 is 1', 'e^(-x^2)', 0, 1);
val('x^2 - 4 at 3 is 5', 'x^2 - 4', 3, 5);
val('1/x at 4 is 0.25', '1/x', 4, 0.25);
throws('1,2 is an error', '1,2');
throws('pow(x) is an error', 'pow(x)');

console.log(failures ? '\n' + failures + ' FAILURE(S)' : '\nAll parser tests passed.');
process.exit(failures ? 1 : 0);
