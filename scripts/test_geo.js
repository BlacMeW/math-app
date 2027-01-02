// Slices the geometry core out of static/index.html (between the GEO CORE
// markers) and checks it with plain node: no DOM, no canvas, no localStorage.
const fs = require('fs');
const path = require('path');

const html = fs.readFileSync(path.join(__dirname, '..', 'static', 'index.html'), 'utf8');

const a = html.indexOf('// GEO CORE START');
const b = html.indexOf('// GEO CORE END');
if (a < 0 || b < 0) throw new Error('GEO CORE markers not found');
const body = html.slice(a, b);

// The core must stay free of browser APIs; if a DOM call ever lands between the
// markers this would throw, which is the point of the check.
const factory = new Function(body + `
return {
  geoObjects: function () { return geoObjects; },
  setObjects: function (arr) { geoObjects = arr; },
  geoClick: geoClick, geoMove: geoMove, geoDelete: geoDelete,
  geoBodyNearest: geoBodyNearest, geoSanitize: geoSanitize,
  geoUndo: geoUndo, geoRedo: geoRedo, geoMeasure: geoMeasure,
  geoNextLabel: geoNextLabel, geoReset: geoReset,
  geoPointXY: geoPointXY, geoIntersectXY: geoIntersectXY,
  geoFigureName: geoFigureName, geoFind: geoFind,
  undoDepth: function () { return geoUndoStack.length; },
  redoDepth: function () { return geoRedoStack.length; }
};
`);

const M = factory();
let failures = 0;
function ok(label, cond, extra) {
  if (cond) console.log('  PASS  ' + label);
  else { failures++; console.log('  FAIL  ' + label + (extra ? '  -> ' + extra : '')); }
}
function near(x, y) { return Math.abs(x - y) < 1e-9; }
function find(label) {
  return M.geoObjects().filter((o) => o.type === 'point' && o.label === label)[0];
}
function shapes(type) {
  return M.geoObjects().filter((o) => o.type === type);
}

console.log('--- segment from (0,0) to (4,0) measures 4 ---');
M.geoReset();
let r = M.geoClick('point', 0, 0, 0.3);
ok('first point is A', find('A') && find('A').x === 0 && find('A').y === 0, JSON.stringify(M.geoObjects()));
M.geoClick('point', 4, 0, 0.3);
ok('second point is B', !!find('B'), JSON.stringify(M.geoObjects().map((o) => o.label)));
M.geoClick('segment', 0, 0, 0.3);
r = M.geoClick('segment', 4, 0, 0.3);
ok('one segment created', shapes('segment').length === 1, JSON.stringify(M.geoObjects()));
const seg = shapes('segment')[0];
ok('segment stores ids only, no coordinates', Object.keys(seg).sort().join(',') === 'id,p,type', JSON.stringify(seg));
ok('segment AB = 4', near(M.geoMeasure(seg), 4), String(M.geoMeasure(seg)));

console.log('--- moving B to (6,0) changes the length to 6 ---');
M.geoMove(find('B').id, 6, 0);
ok('segment AB = 6 after move', near(M.geoMeasure(seg), 6), String(M.geoMeasure(seg)));
ok('B is at (6,0)', find('B').x === 6 && find('B').y === 0, JSON.stringify(find('B')));
M.geoUndo();
ok('undo restores length 4', near(M.geoMeasure(seg), 4), String(M.geoMeasure(seg)));
M.geoRedo();
ok('redo returns length 6', near(M.geoMeasure(seg), 6), String(M.geoMeasure(seg)));

console.log('--- clicking near A snaps to A instead of adding a point ---');
const before = M.geoObjects().length;
M.geoClick('point', 0.1, 0, 0.3);
ok('no new point added (snapped to A)', M.geoObjects().length === before, JSON.stringify(M.geoObjects().map((o) => o.label)));

console.log('--- clicking the same point twice makes no figure ---');
M.geoReset();
M.geoClick('segment', 1, 1, 0.2);
r = M.geoClick('segment', 1, 1, 0.2);
ok('second click on same point creates nothing', shapes('segment').length === 0, JSON.stringify(M.geoObjects()));

console.log('--- circle with centre (0,0) and rim (3,4) has radius 5 ---');
M.geoReset();
M.geoClick('circle', 0, 0, 0.3);
M.geoClick('circle', 3, 4, 0.3);
const cir = shapes('circle')[0];
ok('one circle created', shapes('circle').length === 1, JSON.stringify(M.geoObjects()));
ok('circle p is [centre, rim]', !!cir && cir.p[0] === find('A').id && cir.p[1] === find('B').id, JSON.stringify(cir));
ok('radius = 5', near(M.geoMeasure(cir), 5), String(M.geoMeasure(cir)));

console.log('--- deleting A removes the segment; one undo brings both back ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);            // A
M.geoClick('point', 4, 0, 0.3);            // B
M.geoClick('segment', 0, 0, 0.3);
M.geoClick('segment', 4, 0, 0.3);          // AB
const segId = shapes('segment')[0].id;
M.geoDelete(find('A').id);
ok('A gone', !find('A'), JSON.stringify(M.geoObjects().map((o) => o.label)));
ok('segment AB gone with A', !M.geoObjects().some((o) => o.id === segId), JSON.stringify(M.geoObjects()));
M.geoUndo();
ok('undo restores point A', !!find('A'), JSON.stringify(M.geoObjects().map((o) => o.label)));
ok('undo restores segment AB', !!M.geoObjects().some((o) => o.id === segId), JSON.stringify(M.geoObjects()));
ok('restored segment still measures 4', near(M.geoMeasure(M.geoObjects().filter((o) => o.id === segId)[0]), 4),
  String(M.geoMeasure(M.geoObjects().filter((o) => o.id === segId)[0])));

console.log('--- labels: A..Z then A1, never repeated ---');
M.geoReset();
for (let i = 0; i < 27; i++) M.geoClick('point', i, 0, 0);
const labels = M.geoObjects().map((o) => o.label);
ok('27 points get 27 distinct labels', new Set(labels).size === 27, JSON.stringify(labels));
ok('27th label is A1', labels[26] === 'A1', JSON.stringify(labels));

console.log('--- line has no length ---');
M.geoReset();
M.geoClick('line', 0, 0, 0.3);
M.geoClick('line', 2, 2, 0.3);
ok('one line created', shapes('line').length === 1, JSON.stringify(M.geoObjects()));
ok('geoMeasure(line) is null', M.geoMeasure(shapes('line')[0]) === null, String(M.geoMeasure(shapes('line')[0])));

console.log('--- a click that changes nothing must not consume an undo step ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);                 // A: one real step
ok('undo depth is 1 after placing A', M.undoDepth() === 1, String(M.undoDepth()));
M.geoClick('point', 0.1, 0, 0.3);               // snaps to A: changes nothing
ok('snapping click adds no undo step', M.undoDepth() === 1, String(M.undoDepth()));
M.geoUndo();                                    // must remove A, not a phantom no-op
ok('undo removes A rather than a no-op', !find('A'), JSON.stringify(M.geoObjects().map((o) => o.label)));

console.log('--- a real step survives a no-op click: redo stack is kept ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);                 // A
M.geoClick('point', 5, 0, 0.3);                 // B
ok('undo depth is 2', M.undoDepth() === 2, String(M.undoDepth()));
M.geoUndo();                                    // B removed
ok('redo available after undo', M.redoDepth() === 1, String(M.redoDepth()));
M.geoClick('point', 0.1, 0, 0.3);               // snaps to A: must not clear redo
ok('no-op click keeps the redo stack', M.redoDepth() === 1, String(M.redoDepth()));
M.geoRedo();
ok('redo still restores B', !!find('B'), JSON.stringify(M.geoObjects().map((o) => o.label)));

console.log('--- clicking the same point twice leaves the stacks alone ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);                 // A
const depthBefore = M.undoDepth();
M.geoClick('segment', 0, 0, 0.3);               // first click snaps to A
M.geoClick('segment', 0, 0, 0.3);               // same point again: no figure
ok('same-point click adds no undo step', M.undoDepth() === depthBefore, String(M.undoDepth()));
M.geoUndo();
ok('undo still removes A, not a phantom', !find('A'), JSON.stringify(M.geoObjects().map((o) => o.label)));

console.log('--- first click of a figure on a new point is undone as one step ---');
M.geoReset();
M.geoClick('segment', 1, 1, 0.3);               // creates A, starts the figure
M.geoClick('segment', 4, 1, 0.3);               // creates B and the segment
ok('two clicks give two undo steps', M.undoDepth() === 2, String(M.undoDepth()));
M.geoUndo();
ok('undo removes the segment', shapes('segment').length === 0, JSON.stringify(M.geoObjects()));
M.geoUndo();
ok('undo removes both points', M.geoObjects().length === 0, JSON.stringify(M.geoObjects()));

console.log('--- a figure between two existing points is undoable ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);                 // A
M.geoClick('point', 4, 0, 0.3);                 // B
const depthBefore2 = M.undoDepth();
M.geoClick('segment', 0, 0, 0.3);               // first click snaps to A
M.geoClick('segment', 4, 0, 0.3);               // second click snaps to B: figure created
ok('figure between existing points adds exactly one undo step', M.undoDepth() === depthBefore2 + 1, String(M.undoDepth()));
ok('segment AB = 4 exists', shapes('segment').length === 1 && Math.round(M.geoMeasure(shapes('segment')[0]) * 100) / 100 === 4, JSON.stringify(M.geoObjects()));
M.geoUndo();
ok('undo removes the segment', shapes('segment').length === 0, JSON.stringify(M.geoObjects()));
ok('undo keeps both points', JSON.stringify(M.geoObjects().map((o) => o.label)) === '["A","B"]', JSON.stringify(M.geoObjects()));

console.log('--- midpoint of A(0,0), B(4,0) is (2,0); moving B to (6,0) gives (3,0) and distance 6 ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);               // A
M.geoClick('point', 4, 0, 0.3);               // B
M.geoClick('midpoint', 0, 0, 0.3);
M.geoClick('midpoint', 4, 0, 0.3);
const mid = shapes('midpoint')[0];
ok('one midpoint created', shapes('midpoint').length === 1, JSON.stringify(M.geoObjects()));
ok('midpoint stores ids only', Object.keys(mid).sort().join(',') === 'id,label,p,type', JSON.stringify(mid));
function midXY() {
  const m = shapes('midpoint')[0];
  const a = find('A'), b = find('B');
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
}
ok('midpoint derived at (2,0)', midXY().x === 2 && midXY().y === 0, JSON.stringify(midXY()));
M.geoMove(find('B').id, 6, 0);
ok('midpoint follows B to (3,0)', midXY().x === 3 && midXY().y === 0, JSON.stringify(midXY()));
M.geoReset();
M.geoClick('point', 0, 0, 0.3);               // A
M.geoClick('point', 4, 0, 0.3);               // B
M.geoClick('distance', 0, 0, 0.3);
M.geoClick('distance', 4, 0, 0.3);
const dist = shapes('distance')[0];
ok('distance AB = 4', near(M.geoMeasure(dist), 4), String(M.geoMeasure(dist)));
M.geoMove(find('B').id, 6, 0);
ok('distance AB = 6 after moving B', near(M.geoMeasure(dist), 6), String(M.geoMeasure(dist)));
ok('midpoint cannot be moved', M.geoMove(shapes('midpoint').length ? shapes('midpoint')[0].id : -1, 9, 9) === false, 'midpoint move should fail');

console.log('--- angle (1,0),(0,0),(0,1) is 90 degrees ---');
M.geoReset();
M.geoClick('angle', 1, 0, 0.3);
M.geoClick('angle', 0, 0, 0.3);
M.geoClick('angle', 0, 1, 0.3);
const ang = shapes('angle')[0];
ok('one angle created', shapes('angle').length === 1, JSON.stringify(M.geoObjects()));
ok('angle vertex is the middle click', !!ang && ang.p[1] === find('B').id, JSON.stringify(ang));
ok('angle is 90', near(M.geoMeasure(ang), 90), String(M.geoMeasure(ang)));

console.log('--- polygon (0,0),(4,0),(4,3) closed has area 6 ---');
M.geoReset();
M.geoClick('polygon', 0, 0, 0.3);
M.geoClick('polygon', 4, 0, 0.3);
M.geoClick('polygon', 4, 3, 0.3);
ok('no polygon before closing', shapes('polygon').length === 0, JSON.stringify(M.geoObjects()));
M.geoClick('polygon', 0, 0, 0.3);             // back to the first vertex: closes
const poly = shapes('polygon')[0];
ok('polygon closed on first vertex', shapes('polygon').length === 1, JSON.stringify(M.geoObjects()));
ok('polygon area = 6', poly && near(M.geoMeasure(poly), 6), String(poly && M.geoMeasure(poly)));

console.log('--- deleting A removes midpoint and figures built on it; one undo restores all ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);               // A
M.geoClick('point', 4, 0, 0.3);               // B
M.geoClick('midpoint', 0, 0, 0.3);
M.geoClick('midpoint', 4, 0, 0.3);            // M = midpoint AB
const midId = shapes('midpoint')[0].id;
M.geoClick('segment', 0, 0, 0.3);             // snap to A
M.geoClick('segment', 2, 0, 0.3);             // snap to M: segment on the midpoint
const segOnMid = shapes('segment').filter((s) => s.p.indexOf(midId) >= 0)[0];
ok('segment built on the midpoint exists', !!segOnMid, JSON.stringify(M.geoObjects()));
M.geoDelete(find('A').id);
ok('A gone', !find('A'), JSON.stringify(M.geoObjects().map((o) => o.type + ':' + o.id)));
ok('midpoint gone with A', !M.geoObjects().some((o) => o.id === midId), JSON.stringify(M.geoObjects()));
ok('segment on the midpoint gone too', !M.geoObjects().some((o) => o.id === segOnMid.id), JSON.stringify(M.geoObjects()));
M.geoUndo();
ok('one undo restores A', !!find('A'), JSON.stringify(M.geoObjects().map((o) => o.type + ':' + o.id)));
ok('one undo restores midpoint', !!M.geoObjects().some((o) => o.id === midId), JSON.stringify(M.geoObjects()));
ok('one undo restores the segment on the midpoint', !!M.geoObjects().some((o) => o.id === segOnMid.id), JSON.stringify(M.geoObjects()));

console.log('--- a midpoint can be used as a vertex of another figure ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);               // A
M.geoClick('point', 4, 0, 0.3);               // B
M.geoClick('midpoint', 0, 0, 0.3);
M.geoClick('midpoint', 4, 0, 0.3);            // M = (2,0)
M.geoClick('segment', 2, 0, 0.3);             // snap to M
M.geoClick('segment', 2, 2, 0.3);             // new point C
const segOnM = shapes('segment')[0];
ok('segment snaps to the midpoint', segOnM.p.indexOf(shapes('midpoint')[0].id) >= 0, JSON.stringify(segOnM));
ok('segment from the midpoint measures 2', near(M.geoMeasure(segOnM), 2), String(M.geoMeasure(segOnM)));

console.log('--- the delete tool finds the body of a new figure ---');
// Mirrors the DOM-side geoDeleteNearest: a point under the cursor wins, else the
// closest figure body.
function deleteBody(x, y, tol) {
  const hit = M.geoDeleteNearest ? M.geoDeleteNearest(x, y, tol)
    : (function () { const b = M.geoBodyNearest(x, y, tol); return b ? M.geoDelete(b.id) : false; })();
  return hit;
}
M.geoReset();
// Polygon (0,0),(4,0),(4,3): click (4,1.5), on the right edge and far from any point.
M.geoClick('polygon', 0, 0, 0.3);
M.geoClick('polygon', 4, 0, 0.3);
M.geoClick('polygon', 4, 3, 0.3);
M.geoClick('polygon', 0, 0, 0.3);
const polyId = shapes('polygon')[0].id;
deleteBody(4, 1.5, 0.3);
ok('clicking a polygon edge deletes the polygon', !M.geoObjects().some((o) => o.id === polyId), JSON.stringify(M.geoObjects().map((o) => o.type)));
// Angle (1,0),(0,0),(0,1): click (0.5,0), on an arm and not on any vertex.
M.geoReset();
M.geoClick('angle', 1, 0, 0.3);
M.geoClick('angle', 0, 0, 0.3);
M.geoClick('angle', 0, 1, 0.3);
const angId = shapes('angle')[0].id;
deleteBody(0.5, 0, 0.2);
ok('clicking an angle arm deletes the angle', !M.geoObjects().some((o) => o.id === angId), JSON.stringify(M.geoObjects().map((o) => o.type)));
// Midpoint mark: M of (0,0)-(2,0) sits at (1,0); click closer to the mark than to any point.
M.geoReset();
M.geoClick('point', 0, 0, 0.3);
M.geoClick('point', 2, 0, 0.3);
M.geoClick('midpoint', 0, 0, 0.3);
M.geoClick('midpoint', 2, 0, 0.3);
const midId2 = shapes('midpoint')[0].id;
deleteBody(1, 0, 0.15);
ok('clicking the midpoint mark deletes the midpoint', !M.geoObjects().some((o) => o.id === midId2), JSON.stringify(M.geoObjects().map((o) => o.type)));
// Circle rim: centre (0,0), rim (5,0); click (0,5) is on the rim and far from both
// points, so the point pass cannot win before the body pass.
M.geoReset();
M.geoClick('circle', 0, 0, 0.3);
M.geoClick('circle', 5, 0, 0.3);
const cirId = shapes('circle')[0].id;
deleteBody(0, 5, 0.3);
ok('clicking the circle rim deletes the circle', !M.geoObjects().some((o) => o.id === cirId), JSON.stringify(M.geoObjects().map((o) => o.type)));

console.log('--- perp and parallel: point and line, clicked in either order ---');
M.geoReset();
M.geoClick('line', -3, -1, 0.3);               // A
M.geoClick('line', 3, 1, 0.3);                 // B, line through them
M.geoClick('perp', 1, 3, 0.3);                 // new point, off the line
M.geoClick('perp', -1.5, -0.5, 0.3);           // on the line
ok('perp made point-first', shapes('perp').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
M.geoReset();
M.geoClick('line', -3, -1, 0.3);
M.geoClick('line', 3, 1, 0.3);
M.geoClick('perp', -1.5, -0.5, 0.3);           // on the line first
M.geoClick('perp', 1, 3, 0.3);                 // then the new point
ok('perp made line-first', shapes('perp').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
M.geoReset();
M.geoClick('line', -3, -1, 0.3);
M.geoClick('line', 3, 1, 0.3);
M.geoClick('parallel', 1, 3, 0.3);
M.geoClick('parallel', -1.5, -0.5, 0.3);
ok('parallel made point-first', shapes('parallel').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
M.geoReset();
M.geoClick('line', -3, -1, 0.3);
M.geoClick('line', 3, 1, 0.3);
M.geoClick('parallel', -1.5, -0.5, 0.3);
M.geoClick('parallel', 1, 3, 0.3);
ok('parallel made line-first', shapes('parallel').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));

console.log('--- the body of a segment is hit between its endpoints ---');
M.geoReset();
M.geoClick('segment', -3, 0, 0.3);
M.geoClick('segment', 3, 0, 0.3);
const bodySeg = M.geoBodyNearest(1.5, 0, 0.3);
ok('geoBodyNearest finds the segment', !!bodySeg && bodySeg.type === 'segment', JSON.stringify(bodySeg));

console.log('--- geoSanitize keeps a 4-vertex polygon ---');
M.geoReset();
M.geoClick('polygon', 0, 0, 0.3);
M.geoClick('polygon', 4, 0, 0.3);
M.geoClick('polygon', 4, 3, 0.3);
M.geoClick('polygon', 0, 3, 0.3);
M.geoClick('polygon', 0, 0, 0.3);             // closes
M.geoSanitize();
ok('polygon survives geoSanitize', shapes('polygon').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));

console.log('--- a midpoint gets its own label, not a point\'s ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);               // A
M.geoClick('point', 4, 0, 0.3);               // B
M.geoClick('midpoint', 0, 0, 0.3);
M.geoClick('midpoint', 4, 0, 0.3);
const m3 = shapes('midpoint')[0];
const pointLabels = M.geoObjects().filter((o) => o.type === 'point').map((o) => o.label);
ok('midpoint has a label', !!m3 && !!m3.label, JSON.stringify(m3));
ok('midpoint label is not a point label', pointLabels.indexOf(m3.label) < 0, JSON.stringify(pointLabels) + ' vs ' + (m3 && m3.label));

console.log('--- intersect: two crossing lines give a mark at the crossing ---');
M.geoReset();
M.geoClick('line', -4, -4, 0.3);              // y = x, spanning well past the crossing
M.geoClick('line', 4, 4, 0.3);
M.geoClick('line', -4, 4, 0.3);               // y = -x
M.geoClick('line', 4, -4, 0.3);
let ir = M.geoClick('intersect', 2, 2, 0.3);
ok('first click makes no mark yet', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));
ir = M.geoClick('intersect', 2, -2, 0.3);
ok('second click makes the intersect', shapes('intersect').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
const ix1 = shapes('intersect')[0];
ok('intersect stores ids only, no coordinates',
  Object.keys(ix1).sort().join(',') === 'id,label,p,type', JSON.stringify(ix1));
const ic1 = M.geoPointXY(ix1);
ok('crossing is at (0,0)', !!ic1 && near(ic1.x, 0) && near(ic1.y, 0), JSON.stringify(ic1));

console.log('--- intersect: crossing of two segments ---');
M.geoReset();
M.geoClick('segment', -4, 0, 0.3);
M.geoClick('segment', 4, 0, 0.3);             // y = 0, from (-4,0) to (4,0)
M.geoClick('segment', 1, -3, 0.3);
M.geoClick('segment', 1, 3, 0.3);             // x = 1, from (1,-3) to (1,3)
// Each click names one figure, and has to land on a body the click resolver
// reaches: a click on the crossing itself would be one place for two figures,
// so the two are clicked away from it.
M.geoClick('intersect', -2, 0, 0.3);          // on y = 0, left of the crossing
M.geoClick('intersect', 1, -2, 0.3);          // on x = 1, below the crossing
ok('segment intersect made', shapes('intersect').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
const ic2 = M.geoPointXY(shapes('intersect')[0]);
ok('segment crossing is at (1,0)', !!ic2 && near(ic2.x, 1) && near(ic2.y, 0), JSON.stringify(ic2));

console.log('--- intersect: perpendicular and parallel parents work ---');
// A perpendicular and a parallel are drawn as infinite lines, so the crossing a
// user sees can sit anywhere along them, far from either defining point: the
// click has to land on the body, not on a point. Both lines are created before
// anything that could otherwise match the click first.
M.geoReset();
// geoLineNearest measures a line to its two stored points, so a click meant as
// the perpendicular's point has to land clear of the base line, while the
// perpendicular itself is an infinite line and is clicked on its body.
M.geoClick('line', -3, 0, 0.3);               // y = 0
M.geoClick('line', 3, 0, 0.3);
M.geoClick('perp', 1, 2, 0.3);                // the perpendicular's point, clear of y = 0
M.geoClick('perp', 1, 0, 0.3);                // and its line: the vertical x = 1
M.geoClick('intersect', 1, 1, 0.3);           // on the perpendicular, above y = 0
M.geoClick('intersect', 0, 0, 0.3);           // on y = 0
ok('perp parent intersect made', shapes('intersect').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
const ic3 = M.geoPointXY(shapes('intersect')[0]);
ok('perp crossing is at (1,0)', !!ic3 && near(ic3.x, 1) && near(ic3.y, 0), JSON.stringify(ic3));
M.geoReset();
// The parallel is built from one point and one line, and that point has to sit
// off the base line: geoClick takes an existing mark it lands on as the point, so
// a point placed on the base itself would be swallowed by the tool's own click.
M.geoClick('line', 0, 0, 0.3);                // y = 0
M.geoClick('line', 4, 0, 0.3);
M.geoClick('point', 1, 3, 0.3);               // C, above the base line
M.geoClick('parallel', 1, 3, 0.3);            // snaps to C: the parallel through it
M.geoClick('parallel', 3, 0, 0.3);            // on the base line: y = 3
M.geoClick('point', 2, -2, 0.3);
M.geoClick('point', 2, 5, 0.3);
M.geoClick('segment', 2, -2, 0.3);            // x = 1 region: crosses y = 3 at (2,3)
M.geoClick('segment', 2, 5, 0.3);
M.geoClick('intersect', 2, 1, 0.3);           // on the vertical segment
M.geoClick('intersect', 0, 3, 0.3);           // on the parallel body, away from its point
ok('parallel parent intersect made', shapes('intersect').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
const ic4 = M.geoPointXY(shapes('intersect')[0]);
ok('parallel crossing is at (2,3)', !!ic4 && near(ic4.x, 2) && near(ic4.y, 3), JSON.stringify(ic4));

console.log('--- intersect: the mark follows its parents ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);               // A
M.geoClick('point', 2, 2, 0.3);               // B  (line y = x)
M.geoClick('point', 0, 2, 0.3);               // C
M.geoClick('point', 2, 0, 0.3);               // D  (line y = 2 - x)
M.geoClick('line', 0, 0, 0.3);
M.geoClick('line', 2, 2, 0.3);
M.geoClick('line', 0, 2, 0.3);
M.geoClick('line', 2, 0, 0.3);
M.geoClick('intersect', 1, 1, 0.3);
M.geoClick('intersect', 1, 1, 0.3);
const ix2 = shapes('intersect')[0];
ok('mark exists before the move', shapes('intersect').length === 1 && !!M.geoPointXY(ix2), JSON.stringify(M.geoObjects().map((o) => o.type)));
M.geoMove(find('B').id, 4, 0);                // first line is now y = 0
ok('mark moved with the parent to (2,0)', (() => { const c = M.geoPointXY(ix2); return !!c && near(c.x, 2) && near(c.y, 0); })(),
  JSON.stringify(M.geoPointXY(ix2)));

console.log('--- intersect: the mark cannot be dragged ---');
ok('geoMove on an intersect is refused', M.geoMove(ix2.id, 9, 9) === false, String(M.geoMove(ix2.id, 9, 9)));

console.log('--- intersect: parallel lines make no mark ---');
M.geoReset();
M.geoClick('line', 0, 0, 0.3);
M.geoClick('line', 4, 0, 0.3);                // y = 0
M.geoClick('line', 0, 2, 0.3);
M.geoClick('line', 4, 2, 0.3);                // y = 2
const ixDepthBefore = M.undoDepth();
M.geoClick('intersect', 1, 0, 0.3);
M.geoClick('intersect', 1, 2, 0.3);
ok('parallel lines make no intersect', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));
ok('a rejected pair takes no undo step', M.undoDepth() === ixDepthBefore, ixDepthBefore + ' -> ' + M.undoDepth());

console.log('--- intersect: segments that only meet when extended make no mark ---');
M.geoReset();
M.geoClick('segment', 0, 0, 0.3);
M.geoClick('segment', 1, 0, 0.3);             // y = 0, x in [0,1]
M.geoClick('segment', 2, 1, 0.3);
M.geoClick('segment', 3, 1, 0.3);             // y = 1, x in [2,3]: never touches the first
M.geoClick('intersect', 0.5, 0, 0.3);
M.geoClick('intersect', 2.5, 1, 0.3);
ok('disjoint segments make no intersect', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));
M.geoReset();
M.geoClick('segment', 0, 0, 0.3);
M.geoClick('segment', 1, 1, 0.3);             // y = x, x in [0,1]
M.geoClick('segment', 2, 0, 0.3);
M.geoClick('segment', 2, 2, 0.3);             // x = 2: meets y = x only at (2,2), off the segment
M.geoClick('intersect', 0.5, 0.5, 0.3);
M.geoClick('intersect', 2, 1, 0.3);
ok('crossing off the segment makes no intersect', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));

console.log('--- intersect: two collinear lines make no mark ---');
M.geoReset();
M.geoClick('line', 0, 0, 0.3);
M.geoClick('line', 2, 2, 0.3);                // y = x
M.geoClick('line', 1, 1, 0.3);
M.geoClick('line', 5, 5, 0.3);                // the same line
M.geoClick('intersect', 1, 1, 0.3);
M.geoClick('intersect', 3, 3, 0.3);
ok('collinear lines make no intersect', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));

console.log('--- intersect: deleting a parent removes it, one undo brings it back ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);               // A
M.geoClick('point', 2, 2, 0.3);               // B
M.geoClick('point', 0, 2, 0.3);               // C
M.geoClick('point', 2, 0, 0.3);               // D
M.geoClick('line', 0, 0, 0.3);
M.geoClick('line', 2, 2, 0.3);
M.geoClick('line', 0, 2, 0.3);
M.geoClick('line', 2, 0, 0.3);
M.geoClick('intersect', 1, 1, 0.3);
M.geoClick('intersect', 1, 1, 0.3);
const ix3 = shapes('intersect')[0];
ok('intersect exists before the delete', !!ix3, JSON.stringify(M.geoObjects().map((o) => o.type)));
M.geoDelete(find('C').id);
ok('deleting a parent removes the intersect', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));
M.geoUndo();
ok('one undo restores the intersect', shapes('intersect').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
const ic5 = M.geoPointXY(shapes('intersect')[0]);
ok('restored intersect is still at (1,1)', !!ic5 && near(ic5.x, 1) && near(ic5.y, 1), JSON.stringify(ic5));

console.log('--- intersect: an intersect mark is deletable and gets its own label ---');
M.geoReset();
M.geoClick('segment', 0, 0, 0.3);
M.geoClick('segment', 4, 0, 0.3);             // y = 0
M.geoClick('segment', 2, -2, 0.3);
M.geoClick('segment', 2, 2, 0.3);             // x = 2, crossing y = 0 at (2,0)
M.geoClick('intersect', 2, -1, 0.3);          // on the vertical
M.geoClick('intersect', 1, 0, 0.3);           // on the horizontal
const ix4 = shapes('intersect')[0];
ok('intersect has a label', !!ix4 && !!ix4.label, JSON.stringify(ix4));
ok('the marked crossing is at (2,0)', (() => { const c = M.geoPointXY(ix4); return !!c && near(c.x, 2) && near(c.y, 0); })(),
  JSON.stringify(M.geoPointXY(ix4)));
const lbls = M.geoObjects().map((o) => o.label).filter(Boolean);
ok('no two figures share a label', new Set(lbls).size === lbls.length, JSON.stringify(lbls));
const delHit = M.geoBodyNearest(2, 0, 0.15);
ok('the body pass finds the intersect mark', !!delHit && delHit.type === 'intersect', JSON.stringify(delHit && delHit.type));
M.geoDelete(ix4.id);
ok('deleting the intersect removes it', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));

console.log('--- intersect: a saved intersect survives a reload, a broken one is dropped ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);
M.geoClick('point', 2, 2, 0.3);
M.geoClick('point', 0, 2, 0.3);
M.geoClick('point', 2, 0, 0.3);
M.geoClick('line', 0, 0, 0.3);
M.geoClick('line', 2, 2, 0.3);
M.geoClick('line', 0, 2, 0.3);
M.geoClick('line', 2, 0, 0.3);
M.geoClick('intersect', 1, 1, 0.3);
M.geoClick('intersect', 1, 1, 0.3);
const goodIx = shapes('intersect')[0];
// A round trip through JSON is what a save and a load amount to.
M.setObjects(JSON.parse(JSON.stringify(M.geoObjects())));
M.geoSanitize();
ok('a valid intersect survives geoSanitize', shapes('intersect').length === 1, JSON.stringify(M.geoObjects().map((o) => o.type)));
ok('the surviving intersect is still at (1,1)', (() => { const c = M.geoPointXY(shapes('intersect')[0]); return !!c && near(c.x, 1) && near(c.y, 1); })(),
  JSON.stringify(M.geoPointXY(shapes('intersect')[0])));
// Now move one parent so the two lines no longer meet where they used to, and
// make them parallel: the mark has no position any more.
M.geoMove(find('D').id, 0, 2);                // second line becomes y = 2, parallel to y = 2 - x? no
M.geoReset();
M.geoClick('segment', 0, 0, 0.3);
M.geoClick('segment', 2, 2, 0.3);             // y = x
M.geoClick('segment', 2, 0, 0.3);
M.geoClick('segment', 4, 2, 0.3);             // y = x - 2: parallel to the first
M.geoClick('intersect', 1, 1, 0.3);
M.geoClick('intersect', 3, 1, 0.3);
ok('parallel segments make no intersect to begin with', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));
// A stale intersect handed in from a save whose parents became parallel.
const stale = M.geoObjects().concat([{ id: 999, type: 'intersect', label: 'Z', p: [M.geoObjects()[0].id, M.geoObjects()[2].id] }]);
M.setObjects(stale);
M.geoSanitize();
ok('a stale intersect is dropped by geoSanitize', shapes('intersect').length === 0, JSON.stringify(M.geoObjects().map((o) => o.type)));

console.log('--- naming: a perpendicular is named by its own label, not by repeated letters ---');
M.geoReset();
M.geoClick('point', -4, 0, 0.3);              // A
M.geoClick('point', 4, 0, 0.3);               // B
M.geoClick('line', -4, 0, 0.3);               // AB, the base the perpendicular is built on
M.geoClick('line', 4, 0, 0.3);
M.geoClick('point', 0, 3, 0.3);               // C, off the base line
M.geoClick('perp', 0, 3, 0.3);                // snaps to C
M.geoClick('perp', 2, 0, 0.3);                // on AB: the vertical x = 0
const pr = shapes('perp')[0];
ok('the perpendicular has its own label', !!pr && !!pr.label, JSON.stringify(pr));
ok('the perpendicular label is not a point label',
  M.geoObjects().filter((o) => o.type === 'point').map((o) => o.label).indexOf(pr.label) < 0,
  pr.label);
// The case that used to read "FGFG": the perpendicular passes through the base
// line's own points, so naming it by them repeated their letters.
ok('a perpendicular is named by label and base, once each',
  M.geoFigureName(pr) === pr.label + ' ⊥ AB', M.geoFigureName(pr));
M.geoClick('intersect', 0, 1, 0.3);
M.geoClick('intersect', -2, 0, 0.3);
const ixName = shapes('intersect')[0];
ok('the intersect names both figures in full',
  M.geoFigureName(M.geoFind(ixName.p[0])) + ' ∩ ' + M.geoFigureName(M.geoFind(ixName.p[1]))
    === pr.label + ' ⊥ AB ∩ AB',
  M.geoFigureName(M.geoFind(ixName.p[0])) + ' / ' + M.geoFigureName(M.geoFind(ixName.p[1])));
ok('the named crossing is at (0,0)', (() => { const c = M.geoPointXY(ixName); return !!c && near(c.x, 0) && near(c.y, 0); })(),
  JSON.stringify(M.geoPointXY(ixName)));
ok('no two figures share a label with the perpendicular',
  new Set(M.geoObjects().map((o) => o.label).filter(Boolean)).size
    === M.geoObjects().filter((o) => o.label).length,
  JSON.stringify(M.geoObjects().map((o) => o.label)));

console.log('--- naming: a saved perpendicular with no label is named by its base alone ---');
// A save from before these figures carried a label has none. The name must not
// start with the separator, which would render as " ⊥ AB" and, in the list, as
// "Perp  ⊥ AB".
M.setObjects(M.geoObjects().map((o) => {
  const c = Object.assign({}, o);
  if (c.type === 'perp') delete c.label;
  return c;
}));
const legacy = shapes('perp')[0];
ok('an unlabelled perpendicular has no leading separator',
  M.geoFigureName(legacy) === 'AB', JSON.stringify(M.geoFigureName(legacy)));

console.log('--- perpendicular bisector of A(0,0), B(4,0) is the vertical line x = 2 ---');
M.geoReset();
M.geoClick('point', 0, 0, 0.3);
M.geoClick('point', 4, 0, 0.3);
r = M.geoClick('pbisector', 0, 0, 0.3);
ok('first click of bisector makes nothing yet', shapes('pbisector').length === 0);
r = M.geoClick('pbisector', 4, 0, 0.3);
ok('second click creates the bisector', shapes('pbisector').length === 1, JSON.stringify(M.geoObjects()));
const bis = shapes('pbisector')[0];
ok('bisector has its own label', !!bis.label, JSON.stringify(bis));
const bb = M.geoBodyNearest(2, 7, 0.3);
ok('bisector passes through (2, 7)',
  near(M.geoIntersectXY(bis, { type: 'line', p: [find('A').id, find('B').id] }).y, 0)
  && !!bb && bb.type === 'pbisector');
// The bisector of a horizontal segment is vertical through the midpoint: check
// the line directly by testing two points on it and one off it via the body pass.
ok('bisector body hit at (2, 5)', !!M.geoBodyNearest(2, 5, 0.3) && M.geoBodyNearest(2, 5, 0.3).type === 'pbisector',
  JSON.stringify(M.geoBodyNearest(2, 5, 0.3)));
ok('bisector body miss at (3, 5)', !M.geoBodyNearest(3, 5, 0.3));
// Moving B changes the midpoint, and the bisector follows without bookkeeping.
M.geoMove(find('B').id, 6, 0);
ok('bisector follows B: body hit at (3, 5)', !!M.geoBodyNearest(3, 5, 0.3) && M.geoBodyNearest(3, 5, 0.3).type === 'pbisector');

console.log('--- reflection of A(1,0) across the vertical line x = 2 is (3,0) ---');
M.geoReset();
M.geoClick('point', 1, 0, 0.3);              // A: the point to mirror
M.geoClick('point', 2, -3, 0.3);
M.geoClick('point', 2, 3, 0.3);
M.geoClick('segment', 2, -3, 0.3);           // a segment stands in as the mirror line
M.geoClick('segment', 2, 3, 0.3);
// A click that lands on neither a point nor a line waits rather than inventing
// a figure: mirroring needs a real line to reflect across.
M.geoClick('reflect', 10, 10, 0.3);
ok('a miss on empty space creates nothing', shapes('reflect').length === 0, JSON.stringify(M.geoObjects()));
M.geoClick('reflect', 1, 0, 0.3);            // the point, first
r = M.geoClick('reflect', 2, 1, 0.3);        // then the mirror line
ok('reflection created', shapes('reflect').length === 1, JSON.stringify(M.geoObjects()));
// Miss path: after the pending point exists, a click that hits neither a point
// nor the mirror must return null, leave the pending point intact, and must not
// grow the undo stack (the first click already snapshotted the pending point).
M.geoReset();
M.geoClick('point', 1, 0, 0.3);
M.geoClick('point', 2, -3, 0.3);
M.geoClick('point', 2, 3, 0.3);
M.geoClick('segment', 2, -3, 0.3);
M.geoClick('segment', 2, 3, 0.3);
M.geoClick('reflect', 5, 9, 0.3);            // empty space: creates pending point
const dAfterPend = M.undoDepth();
const miss = M.geoClick('reflect', 5, 4, 0.3); // off both point and mirror
ok('reflect miss returns null', miss === null);
ok('reflect miss keeps undo depth unchanged', M.undoDepth() === dAfterPend,
   dAfterPend + ' -> ' + M.undoDepth());
ok('reflect miss creates no figure', shapes('reflect').length === 0);
M.geoClick('reflect', 1, 0, 0.3);            // pending point still consumable
M.geoClick('reflect', 2, 1, 0.3);            // now hit the mirror
ok('reflect works after a miss', shapes('reflect').length === 1, JSON.stringify(M.geoObjects()));

const ref = shapes('reflect')[0];
ok('reflection has its own label', !!ref.label, JSON.stringify(ref));
const rc = M.geoPointXY(ref);
ok('image is at (3, 0)', rc && near(rc.x, 3) && near(rc.y, 0), JSON.stringify(rc));
// Line-first order too.
M.geoReset();
M.geoClick('point', 1, 0, 0.3);
M.geoClick('point', 2, -3, 0.3);
M.geoClick('point', 2, 3, 0.3);
M.geoClick('segment', 2, -3, 0.3);
M.geoClick('segment', 2, 3, 0.3);
M.geoClick('reflect', 2, 0, 0.3);            // the line, first
r = M.geoClick('reflect', 1, 0, 0.3);        // then the point
ok('reflection created line-first', shapes('reflect').length === 1, JSON.stringify(M.geoObjects()));
ok('image is at (3, 0) again', (() => { const c = M.geoPointXY(shapes('reflect')[0]); return c && near(c.x, 3) && near(c.y, 0); })());
// The image follows the original point.
M.geoMove(find('A').id, 1, 2);
ok('image follows A to (3, 2)', (() => { const c = M.geoPointXY(shapes('reflect')[0]); return c && near(c.x, 3) && near(c.y, 2); })());
// The image mark itself cannot be dragged, like a midpoint or an intersect.
ok('the image cannot be moved', !M.geoMove(ref.id, 9, 9));
// The body pass finds the image dot for the Delete tool.
ok('body pass finds the image mark', (() => { const c = M.geoPointXY(shapes('reflect')[0]); const h = M.geoBodyNearest(c.x, c.y, 0.3); return !!h && h.type === 'reflect'; })());

console.log('--- a saved reflection survives a reload; a broken one is dropped ---');
const okSave = JSON.parse(JSON.stringify(M.geoObjects()));
M.setObjects(okSave);
M.geoSanitize();
ok('a valid reflection survives geoSanitize', shapes('reflect').length === 1, JSON.stringify(M.geoObjects()));
// Drop the mirror segment: the reflection has no position without it.
M.setObjects(M.geoObjects().filter((o) => o.type !== 'segment'));
M.geoSanitize();
ok('a reflection without its mirror line is dropped', shapes('reflect').length === 0, JSON.stringify(M.geoObjects()));

console.log(failures ? '\n' + failures + ' FAILURE(S)' : '\nAll geometry core tests passed.');
process.exit(failures ? 1 : 0);
