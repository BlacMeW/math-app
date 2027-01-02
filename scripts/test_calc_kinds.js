const fs = require('fs');
const path = require('path');
const html = fs.readFileSync(path.join(__dirname, "..", "static", "index.html"), 'utf8');
const a = html.indexOf('function calcTokenize(src)');
const b = html.indexOf('// Next unused palette color');
if (a < 0 || b < 0) throw new Error('markers not found');
const body = html.slice(a, b);
const stub = ['const $ = () => null;','const localStorage = { getItem: () => null, setItem: () => {} };','const requestAnimationFrame = () => {};','const CALC_PARAM_VALUES = {};','const CALC_PALETTE = ["#0b62d6", "#e53935"];','const calcItems = [];','const calcParamNames = [];','let calcCurrentParams = {};'].join(String.fromCharCode(10));
const factory = new Function(stub + body + '\nconst setParams = (o) => { calcCurrentParams = o; };\nreturn { calcCompile: calcCompile, calcTokenize: calcTokenize, calcFreeParams: calcFreeParams, calcMakeItem: calcMakeItem, calcImplicitBranches: calcImplicitBranches, CALC_PARAM_VALUES: CALC_PARAM_VALUES, currentParams: function(){ return calcCurrentParams; }, setParams: setParams };\n');
const M = factory();
let fails = 0;
function ok(label, cond, extra) {
  if (cond) console.log('  PASS  ' + label);
  else { fails++; console.log('  FAIL  ' + label + (extra ? '  -> ' + extra : '')); }
}
console.log('--- free params ---');
ok('a*x^2 + b -> [a,b]', JSON.stringify(M.calcFreeParams('a*x^2 + b')) === '["a","b"]', JSON.stringify(M.calcFreeParams('a*x^2 + b')));
ok('x^2 - 4 -> []', M.calcFreeParams('x^2 - 4').length === 0);
ok('sin(x) -> []', M.calcFreeParams('sin(x)').length === 0, JSON.stringify(M.calcFreeParams('sin(x)')));
ok('pi*x -> []', M.calcFreeParams('pi*x').length === 0, JSON.stringify(M.calcFreeParams('pi*x')));
ok('e^(-x^2) -> []', M.calcFreeParams('e^(-x^2)').length === 0, JSON.stringify(M.calcFreeParams('e^(-x^2)')));
ok('sqrt(x) -> []', M.calcFreeParams('sqrt(x)').length === 0);
ok('y = 2x + 1 with skipY -> []', M.calcFreeParams('y = 2x + 1', { skipY: true }).length === 0, JSON.stringify(M.calcFreeParams('y = 2x + 1', { skipY: true })));
ok('y + a*x^2 without skipY -> [y,a] (raw letters)', JSON.stringify(M.calcFreeParams('y + a*x^2')) === '["y","a"]', JSON.stringify(M.calcFreeParams('y + a*x^2')));
console.log('--- classification ---');
let it = M.calcMakeItem('x = 3', true, 0);
ok('x = 3 -> vertical 3', it.kind === 'vertical' && it.xv === 3, it.kind + ' xv=' + it.xv);
it = M.calcMakeItem('(2, 3)', true, 0);
ok('(2,3) -> point', it.kind === 'point' && it.pxv === 2 && it.pyv === 3, it.kind);
it = M.calcMakeItem('x^2 - 4', true, 0);
ok('x^2-4 -> fn', it.kind === 'fn' && !it.err, it.err);
it = M.calcMakeItem('y = 2x + 1', true, 0);
// Bug 3: "y = <expr>" with no y on the right is a plain function of x.
ok('y=2x+1 -> fn, no err', it.kind === 'fn' && !it.err, it.kind + ' ' + it.err);
ok('y=2x+1 at x=2 -> y=5', it.fn && Math.abs(it.fn(2) - 5) < 1e-6, it.fn ? String(it.fn(2)) : 'nofn');
it = M.calcMakeItem('y = x^2 - 4', true, 0);
// Bug 3: same features as the bare expression.
ok('y=x^2-4 -> fn, no err', it.kind === 'fn' && !it.err, it.kind + ' ' + it.err);
ok('y=x^2-4 at x=3 -> 5', it.fn && Math.abs(it.fn(3) - 5) < 1e-6, it.fn ? String(it.fn(3)) : 'nofn');
it = M.calcMakeItem('y = a*x + b', true, 0);
// Bug 2: params must be registered before branches compile, so no error.
ok('y=a*x+b -> fn, no err', it.kind === 'fn' && !it.err, it.kind + ' ' + it.err);
ok('y=a*x+b pnames [a,b]', JSON.stringify(it.pnames) === '["a","b"]', JSON.stringify(it.pnames));
it = M.calcMakeItem('(x-a)^2 + y^2 = 4', true, 0);
// Bug 2 reload case: shifted circle with slider param still classifies as curve.
ok('(x-a)^2+y^2=4 -> curve, no err', it.kind === 'curve' && !it.err, it.kind + ' ' + it.err);
if (it.branches) {
  const r = it.branches(1);
  // Default slider value a=1, so at x=1: (1-1)^2 + y^2 = 4 -> y = +-2.
  ok('(x-a)^2+y^2=4 at x=1 (a=1) -> +-2', r && r.length === 2 && Math.abs(r[0].y + 2) < 1e-6 && Math.abs(r[1].y - 2) < 1e-6, r ? r.map(function(x){return x.y;}).join(',') : 'null');
}
it = M.calcMakeItem('x^2 + y^2 = 9', true, 0);
ok('x^2+y^2=9 -> curve, no err', it.kind === 'curve' && !it.err, it.kind + ' ' + it.err);
if (it.branches) {
  const r = it.branches(0);
  ok('x^2+y^2=9 at x=0 -> +-3', r && r.length === 2 && Math.abs(r[0].y + 3) < 1e-6 && Math.abs(r[1].y - 3) < 1e-6, r ? r.map(function(x){return x.y;}).join(',') : 'null');
}
it = M.calcMakeItem('a*x^2 + b', true, 0);
ok('a*x^2+b -> fn [a,b]', it.kind === 'fn' && !it.err && JSON.stringify(it.pnames) === '["a","b"]', it.kind + ' ' + it.err);
it = M.calcMakeItem('y + a*x^2', true, 0);
ok('y+a*x^2 -> error, no phantom y slider', it.kind === 'fn' && !!it.err && it.fn === null && JSON.stringify(it.pnames) === '["a"]', it.kind + ' err=' + it.err + ' pnames=' + JSON.stringify(it.pnames));
console.log('--- vertical lines and points (bug 6) ---');
it = M.calcMakeItem('x = pi', true, 0);
ok('x=pi -> vertical at pi', it.kind === 'vertical' && it.xvs && Math.abs(it.xvs[0] - Math.PI) < 1e-9, it.kind + ' xvs=' + JSON.stringify(it.xvs));
it = M.calcMakeItem('x = a', true, 0);
ok('x=a -> vertical with slider a', it.kind === 'vertical' && JSON.stringify(it.pnames) === '["a"]' && Math.abs(it.xvs[0] - 1) < 1e-9, it.kind + ' xvs=' + JSON.stringify(it.xvs));
it = M.calcMakeItem('x^2 = 4', true, 0);
ok('x^2=4 -> vertical at -2 and 2', it.kind === 'vertical' && it.xvs && it.xvs.length === 2 && Math.abs(it.xvs[0] + 2) < 1e-6 && Math.abs(it.xvs[1] - 2) < 1e-6, it.kind + ' xvs=' + JSON.stringify(it.xvs));
it = M.calcMakeItem('(a, 2)', true, 0);
ok('(a,2) -> point with slider a', it.kind === 'point' && JSON.stringify(it.pnames) === '["a"]' && it.pxf && Math.abs(it.pxf(0) - 1) < 1e-9 && Math.abs(it.pyf(0) - 2) < 1e-9, it.kind + ' pnames=' + JSON.stringify(it.pnames));
it = M.calcMakeItem('sin(x) = 0.5', true, 0);
ok('sin(x)=0.5 not a vertical line', it.kind !== 'vertical', it.kind);
console.log('--- circle x^2+y^2=9 ---');
const C = M.calcImplicitBranches('x^2 + y^2', '9');
let br = C(0);
ok('x=0 -> +3 and -3', br && br.length === 2 && Math.abs(br[0].y + 3) < 1e-6 && Math.abs(br[1].y - 3) < 1e-6, br ? br.map(function(r){return r.y.toFixed(6);}).join(',') : 'null');
br = C(2);
ok('x=2 -> +sqrt(5)', br && Math.abs(br[1].y - Math.sqrt(5)) < 1e-6, br ? br.map(function(r){return r.y;}).join(',') : 'null');
ok('x=4 -> null', C(4) === null, JSON.stringify(C(4)));
console.log('--- shifted circle ---');
const D = M.calcImplicitBranches('(x-1)^2 + (y+2)^2', '4');
br = D(1);
ok('x=1 -> 0 and -4', br && br.length === 2 && Math.abs(br[0].y + 4) < 1e-6 && Math.abs(br[1].y) < 1e-6, br ? br.map(function(r){return r.y.toFixed(6);}).join(',') : 'null');
console.log('--- slider drives curve ---');
M.CALC_PARAM_VALUES.a = 1;
const P = M.calcCompile('a*x^2', ['a']);
M.currentParams().a = 1;
ok('a=1 -> 9 at x=3', Math.abs(P(3) - 9) < 1e-9, P(3));
M.currentParams().a = 2;
ok('a=2 -> 18 at x=3 (live)', Math.abs(P(3) - 18) < 1e-9, P(3));
// The compiled closure re-reads the module variable, so a rebound snapshot (as
// calcRegisterParams builds) must still drive the plot.
const liveSnapshot = M.currentParams();
M.setParams(Object.assign({}, liveSnapshot, { a: 3 }));
ok('rebound snapshot a=3 -> 27 at x=3', Math.abs(P(3) - 27) < 1e-9, P(3));
console.log('--- slider letters (bug 9) ---');
ok('t is a slider letter', JSON.stringify(M.calcFreeParams('t')) === '["t"]', JSON.stringify(M.calcFreeParams('t')));
it = M.calcMakeItem('t^2 + a', true, 0);
ok('t^2+a -> fn with [a,t] pnames', it.kind === 'fn' && !it.err && JSON.stringify(it.pnames) === '["t","a"]', it.kind + ' ' + it.err + ' ' + JSON.stringify(it.pnames));
M.CALC_PARAM_VALUES.a = 2;
M.CALC_PARAM_VALUES.t = 3;
M.setParams(Object.assign({}, M.CALC_PARAM_VALUES));
if (it.fn) ok('t^2+a reads t from slider', Math.abs(it.fn(5) - (9 + 2)) < 1e-9, it.fn ? String(it.fn(5)) : 'null');
let threwT = false;
try { M.calcCompile('sine(x)', []); } catch (e) { threwT = true; }
ok('unknown function sine(x) throws', threwT);
console.log('--- multi-letter names (bug 4): a run of letters is a product ---');
// Sliders are single letters, so "ax" must mean a*x, not a variable called "ax".
ok('ax^2 free params -> [a]', JSON.stringify(M.calcFreeParams('ax^2')) === '["a"]', JSON.stringify(M.calcFreeParams('ax^2')));
it = M.calcMakeItem('ax^2', true, 0);
ok('ax^2 -> fn with slider a only', it.kind === 'fn' && !it.err && JSON.stringify(it.pnames) === '["a"]', it.kind + ' err=' + it.err + ' pnames=' + JSON.stringify(it.pnames));
ok('ax^2 has no slider named "ax"', it.pnames.indexOf('ax') < 0, JSON.stringify(it.pnames));
// The split must really multiply: a=2 at x=3 is 2*9 = 18.
M.CALC_PARAM_VALUES.a = 2;
M.setParams(Object.assign({}, M.CALC_PARAM_VALUES));
if (it.fn) ok('ax^2 at x=3 with a=2 is 18', Math.abs(it.fn(3) - 18) < 1e-9, it.fn ? String(it.fn(3)) : 'nofn');
ok('bx free params -> [b]', JSON.stringify(M.calcFreeParams('bx')) === '["b"]', JSON.stringify(M.calcFreeParams('bx')));
ok('2ax free params -> [a]', JSON.stringify(M.calcFreeParams('2ax')) === '["a"]', JSON.stringify(M.calcFreeParams('2ax')));
// "xy = 1" is x*y = 1, not an unknown letter called "xy". x is the graph variable,
// so calcFreeParams only reports y as a slider; the split is visible in the token list.
ok('xy tokenises as x*y', JSON.stringify(M.calcTokenize('xy').map((t) => t.v)) === '["x","y"]', JSON.stringify(M.calcTokenize('xy').map((t) => t.v)));
ok('xy free params -> [y]', JSON.stringify(M.calcFreeParams('xy')) === '["y"]', JSON.stringify(M.calcFreeParams('xy')));
ok('xy=1 relation has no "xy" slider', M.calcMakeItem('xy = 1', true, 0).pnames.indexOf('xy') < 0, JSON.stringify(M.calcMakeItem('xy = 1', true, 0).pnames));
M.setParams({ x: 2, y: 3 });
ok('xy at x=4, y=3 is 12', Math.abs(M.calcCompile('xy', ['x','y'], { yVar: true })(4, 3) - 12) < 1e-9, String(M.calcCompile('xy', ['x','y'], { yVar: true })(4, 3)));
// A name of 3+ letters that the calculator does not know stays one name: error, no slider.
it = M.calcMakeItem('sine(x)', true, 0);
ok('sine(x) -> error, no slider', !!it.err && it.fn === null, 'err=' + it.err + ' pnames=' + JSON.stringify(it.pnames));
ok('sine(x) has no slider letter', it.pnames.filter((n) => /^[a-z]$/.test(n)).length === 0, JSON.stringify(it.pnames));
ok('sine(x) message names the name', /sine/.test(it.err || ''), it.err);
let threwSin = false;
try { M.calcCompile('sine(x)', []); } catch (e) { threwSin = true; }
ok('sine(x) throws Unknown function or variable', threwSin);
// Built-ins must never be split into letters.
ok('pi*x free params -> []', M.calcFreeParams('pi*x').length === 0, JSON.stringify(M.calcFreeParams('pi*x')));
ok('ln(e) free params -> []', M.calcFreeParams('ln(e)').length === 0, JSON.stringify(M.calcFreeParams('ln(e)')));
ok('sin(x) free params -> []', M.calcFreeParams('sin(x)').length === 0, JSON.stringify(M.calcFreeParams('sin(x)')));
ok('pi*x at 1 is pi', Math.abs(M.calcCompile('pi*x')(1) - Math.PI) < 1e-9, String(M.calcCompile('pi*x')(1)));
ok('ln(e) at 0 is 1', Math.abs(M.calcCompile('ln(e)')(0) - 1) < 1e-9, String(M.calcCompile('ln(e)')(0)));
ok('tau/2 at 0 is pi', Math.abs(M.calcCompile('tau/2')(0) - Math.PI) < 1e-9, String(M.calcCompile('tau/2')(0)));
ok('log2(8) still 3', Math.abs(M.calcCompile('log2(8)')(0) - 3) < 1e-9, String(M.calcCompile('log2(8)')(0)));
console.log('--- regressions ---');
ok('x^2-4 at 3 = 5', Math.abs(M.calcCompile('x^2 - 4')(3) - 5) < 1e-9);
ok('e^(-x^2) at 0 = 1', Math.abs(M.calcCompile('e^(-x^2)')(0) - 1) < 1e-9);
ok('min(x,2) at 5 = 2', Math.abs(M.calcCompile('min(x,2)')(5) - 2) < 1e-9);
let threw = false;
try { M.calcCompile('q + 1'); } catch (e) { threw = true; }
ok('unknown letter still throws', threw);
console.log(fails ? '\n' + fails + ' FAILURE(S)' : '\nAll classification tests passed.');
process.exit(fails ? 1 : 0);
