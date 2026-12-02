// The logo's outline, "a breath" (mocks/logo-b.html): one stroke that starts
// heavy at the lower left, crosses one hump and thins out to the upper right.
// Shared by the app (BrandMark) and scripts/speakbreezy/generate-icons.ts.

export interface MarkSpec {
  /** The mark's box [x0, y0, x1, y1], in pixels of the icon. */
  box: [number, number, number, number];
  /** The stroke's width where it starts (left) and ends (right). */
  wL: number;
  wR: number;
}

type Pt = [number, number];

const SHAPE = { u0: -0.12, u1: 0.97, tilt: 0.9, pow: 0.8 };
const STEPS = 56;

interface Curve {
  x0: number;
  x1: number;
  ym: number;
  a: number;
}

/** The stroke as quads along the curve plus a round cap at each end. */
const outline = (c: Curve, wL: number, wR: number): Pt[][] => {
  const f = (u: number) =>
    -Math.sin(2 * Math.PI * u) - SHAPE.tilt * (u - 0.5) * 2;
  const at = (t: number): Pt => {
    const u = SHAPE.u0 + (SHAPE.u1 - SHAPE.u0) * t;
    return [c.x0 + (c.x1 - c.x0) * t, c.ym + c.a * f(u)];
  };
  const left: Pt[] = [];
  const right: Pt[] = [];
  const ends: { p: Pt; r: number }[] = [];
  for (let i = 0; i <= STEPS; i++) {
    const t = i / STEPS;
    const p = at(t);
    const q0 = at(Math.max(0, t - 0.004));
    const q1 = at(Math.min(1, t + 0.004));
    let dx = q1[0] - q0[0];
    let dy = q1[1] - q0[1];
    const len = Math.hypot(dx, dy);
    dx /= len;
    dy /= len;
    const r = (wL + (wR - wL) * Math.pow(t, SHAPE.pow)) / 2;
    left.push([p[0] + dy * r, p[1] - dx * r]);
    right.push([p[0] - dy * r, p[1] + dx * r]);
    if (i === 0 || i === STEPS) ends.push({ p, r });
  }
  const shapes: Pt[][] = [];
  for (let i = 0; i < STEPS; i++) {
    shapes.push([left[i], left[i + 1], right[i + 1], right[i]]);
  }
  for (const e of ends) {
    const cap: Pt[] = [];
    for (let j = 0; j < 24; j++) {
      const a = (2 * Math.PI * j) / 24;
      cap.push([e.p[0] + Math.cos(a) * e.r, e.p[1] + Math.sin(a) * e.r]);
    }
    shapes.push(cap);
  }
  return shapes;
};

const bounds = (shapes: Pt[][]) => {
  const b = [Infinity, Infinity, -Infinity, -Infinity];
  for (const s of shapes) {
    for (const [x, y] of s) {
      b[0] = Math.min(b[0], x);
      b[1] = Math.min(b[1], y);
      b[2] = Math.max(b[2], x);
      b[3] = Math.max(b[3], y);
    }
  }
  return b;
};

/**
 * An SVG path that fills `box` exactly, so the mark's edges land on pixel
 * edges. Every piece winds the same way, so the default fill joins them.
 */
export const markPath = ({ box, wL, wR }: MarkSpec): string => {
  const [bx0, by0, bx1, by1] = box;
  const c: Curve = {
    x0: bx0 + wL / 2,
    x1: bx1 - wR / 2,
    ym: (by0 + by1) / 2,
    a: (by1 - by0 - (wL + wR) / 2) / 3,
  };
  for (let k = 0; k < 40; k++) {
    const b = bounds(outline(c, wL, wR));
    c.x0 += bx0 - b[0];
    c.x1 += bx1 - b[2];
    c.a *=
      1 +
      (by1 - by0 - (b[3] - b[1])) / Math.max(1, b[3] - b[1] - (wL + wR) / 2);
    c.ym += (by0 + by1) / 2 - (b[1] + b[3]) / 2;
  }
  return outline(c, wL, wR)
    .map((shape) => {
      let area = 0;
      for (let i = 0; i < shape.length; i++) {
        const p0 = shape[i];
        const p1 = shape[(i + 1) % shape.length];
        area += p0[0] * p1[1] - p1[0] * p0[1];
      }
      const s = area < 0 ? [...shape].reverse() : shape;
      return (
        s
          .map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(2)} ${y.toFixed(2)}`)
          .join("") + "Z"
      );
    })
    .join("");
};
