const fs = require('fs');
const path = require('path');
const html = fs.readFileSync(path.join(__dirname, "..", "static", "index.html"), 'utf8');
const a = html.indexOf('function calcTokenize(src)');
const b = html.indexOf('// Next unused palette color');
const c = html.indexOf('function calcSample(fn, win, N)');
const d = html.indexOf('function drawCalcGraph()');
if (a < 0 || b < 0 || c < 0 || d < 0) throw new Error('markers not found');
// Parser/item model plus the feature finder.
const body = html.slice(a, b) + '\n' + html.slice(c, d);
const stub = [
  'const $ = () => null;',
  'const localStorage = { getItem: () => null, setItem: () => {} };',
  'const requestAnimationFrame = () => {};',
  'const CALC_PARAM_VALUES = {};',
  'const CALC_PALETTE = ["#0b62d6", "#e53935", "#2e7d32"];',
  'const calcItems = [];',
  'const calcParamNames = [];',
  'let calcCurrentParams = {};'
].join(String.fromCharCode(10));
const factory = new Function(stub + body +
  '\nreturn { calcMakeItem: calcMakeItem, calcFindFeatures: calcFindFeatures, calcItems: calcItems };\n');
const M = factory();
let fails = 0;
function ok(label, cond, extra) {
  if (cond) console.log('  PASS  ' + label);
  else { fails++; console.log('  FAIL  ' + label + (extra ? '  -> ' + extra : '')); }
}
function near(p, x, y) { return Math.abs(p.x - x) < 0.01 && Math.abs(p.y - y) < 0.01; }
function find(feats, x, y) { return feats.some((p) => near(p, x, y)); }

const WIN = { x_min: -10, x_max: 10, y_min: -8, y_max: 8 };

console.log('--- x^2 - 4: intercepts and minimum ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('x^2 - 4', true, 0));
let feats = M.calcFindFeatures(WIN);
ok('x-intercept (-2, 0)', find(feats, -2, 0), JSON.stringify(feats));
ok('x-intercept (2, 0)', find(feats, 2, 0), JSON.stringify(feats));
ok('minimum (0, -4)', find(feats.filter((p) => p.type === 'min'), 0, -4), JSON.stringify(feats.filter((p) => p.type === 'min')));
// (0, -4) is both the minimum and the y-intercept; one dot is shown (deduped).
ok('point at (0, -4) exists', find(feats, 0, -4), JSON.stringify(feats));

console.log('--- x^2 and x + 2: intersections ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('x^2', true, 0));
M.calcItems.push(M.calcMakeItem('x + 2', true, 1));
feats = M.calcFindFeatures(WIN);
const inters = feats.filter((p) => p.type === 'intersect');
ok('intersection (-1, 1)', find(inters, -1, 1), JSON.stringify(inters));
ok('intersection (2, 4)', find(inters, 2, 4), JSON.stringify(inters));

console.log('--- 1/x: no dot at x=0 (asymptote) ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('1/x', true, 0));
feats = M.calcFindFeatures(WIN);
ok('no feature at x=0', !feats.some((p) => Math.abs(p.x) < 0.5), JSON.stringify(feats));
ok('no fake root', !feats.some((p) => p.type === 'intercept' && p.y === 0));

console.log('--- tan(x) in a small window: asymptote guard ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('tan(x)', true, 0));
feats = M.calcFindFeatures({ x_min: -2, x_max: 2, y_min: -6, y_max: 6 });
ok('root at 0', find(feats.filter((p) => p.type === 'intercept'), 0, 0), JSON.stringify(feats));
ok('no root near pi/2', !feats.some((p) => Math.abs(p.x - Math.PI / 2) < 0.3));

console.log('--- hidden item excluded ---');
M.calcItems.length = 0;
const hidden = M.calcMakeItem('x^2 - 4', true, 0);
hidden.visible = false;
M.calcItems.push(hidden);
feats = M.calcFindFeatures(WIN);
ok('hidden curve gives no points', feats.length === 0, JSON.stringify(feats));

console.log('--- sin(x) extrema in window ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('sin(x)', true, 0));
feats = M.calcFindFeatures(WIN);
const maxs = feats.filter((p) => p.type === 'max');
const mins = feats.filter((p) => p.type === 'min');
ok('a maximum near pi/2', maxs.some((p) => Math.abs(p.x - Math.PI / 2) < 0.05 && Math.abs(p.y - 1) < 0.05), JSON.stringify(maxs));
ok('a minimum near -pi/2', mins.some((p) => Math.abs(p.x + Math.PI / 2) < 0.05 && Math.abs(p.y + 1) < 0.05), JSON.stringify(mins));

console.log('--- tan(x): no bogus extremum from asymptote bracket ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('tan(x)', true, 0));
feats = M.calcFindFeatures({ x_min: -50, x_max: 50, y_min: -30, y_max: 30 });
ok('no extremum beyond sample bracket', !feats.some((p) => (p.type === 'max' || p.type === 'min') && Math.abs(p.y) > 2.5), JSON.stringify(feats.filter((p) => p.type === 'max' || p.type === 'min')));

console.log('--- circle x^2 + y^2 = 9 meets line x + 2: intersections ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('x^2 + y^2 = 9', true, 0));
M.calcItems.push(M.calcMakeItem('x + 2', true, 1));
feats = M.calcFindFeatures(WIN);
const cInters = feats.filter((p) => p.type === 'intersect');
// x^2 + (x+2)^2 = 9  ->  2x^2 + 4x - 5 = 0  ->  x = (-4 +/- sqrt(56))/4
const x1 = (-4 + Math.sqrt(56)) / 4, y1 = x1 + 2;
const x2 = (-4 - Math.sqrt(56)) / 4, y2 = x2 + 2;
ok('intersection (' + x1.toFixed(4) + ', ' + y1.toFixed(4) + ')', find(cInters, x1, y1), JSON.stringify(cInters));
ok('intersection (' + x2.toFixed(4) + ', ' + y2.toFixed(4) + ')', find(cInters, x2, y2), JSON.stringify(cInters));

console.log('--- floor(x) + 0.5: no fake x-intercept at jumps ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('floor(x) + 0.5', true, 0));
feats = M.calcFindFeatures(WIN);
// The genuine y-intercept (0, 0.5) stays; the jump must not fake any x-axis root.
ok('no x-axis intercept from floor jumps', !feats.some((p) => p.type === 'intercept' && Math.abs(p.y) < 1e-9), JSON.stringify(feats.filter((p) => p.type === 'intercept')));

console.log('--- 1/x zoomed way out: still no dot at x=0 ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('1/x', true, 0));
feats = M.calcFindFeatures({ x_min: -1000, x_max: 1000, y_min: -800, y_max: 800 });
ok('no feature near x=0 at wide zoom', !feats.some((p) => Math.abs(p.x) < 1), JSON.stringify(feats.filter((p) => Math.abs(p.x) < 1)));

console.log('--- 1/x vs x^2 zoomed out: no fake intersection at 0 ---');
M.calcItems.length = 0;
M.calcItems.push(M.calcMakeItem('1/x', true, 0));
M.calcItems.push(M.calcMakeItem('x^2', true, 1));
feats = M.calcFindFeatures({ x_min: -1000, x_max: 1000, y_min: -800, y_max: 800 });
ok('no intersection near x=0 at wide zoom', !feats.some((p) => p.type === 'intersect' && Math.abs(p.x) < 1), JSON.stringify(feats.filter((p) => p.type === 'intersect' && Math.abs(p.x) < 1)));

if (fails) { console.log(fails + ' test(s) failed.'); process.exit(1); }
console.log('All feature tests passed.');
