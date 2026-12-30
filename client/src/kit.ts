// The drawing kit behind the Painted steel look. Every machine and item is made
// of solid parts seen from above, lit from the top left. The same parts come out
// as thin ink lines on a blueprint, so nothing has to be drawn twice.
// One tile is 100 units.
export type G = CanvasRenderingContext2D
export interface Shape { p: Path2D; x: number; y: number; w: number; h: number }

export const INK = '#22303c', PAPER = '#ffffff', MEASURE = '#1c5fa8'
export const C = {
  metal: '#a9b0b4', dark: '#2f3539', deck: '#dcdedc', rubber: '#3b4145', rib: '#626b71', edge: '#1c2320', shadow: 'rgba(20,28,22,.36)',
  yellow: '#f2b01e', red: '#c9452b', blue: '#2577ad', cream: '#e8e6df', orange: '#e58a1f', teal: '#2f8f86', violet: '#4a4f8c', on: '#4be08a', off: '#f0785a',
}
let g: G, line = false, lift = 1
/** Says where to draw, and whether as a blueprint. */
export function begin(ctx: G, blueprint: boolean) { g = ctx; line = blueprint }
export const isLine = () => line
/** Low shadows suit small things like items. */
export function shadows(size: number) { lift = size }

const rgb = (h: string) => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16))
const mixed = new Map<string, string>()
/** Lighter above 0, darker below. */
export function tint(c: string, by: number) {
  const key = c + by
  let v = mixed.get(key)
  if (!v) mixed.set(key, v = '#' + rgb(c).map(n => Math.round(by > 0 ? n + (255 - n) * by : n * (1 + by)).toString(16).padStart(2, '0')).join(''))
  return v
}

// ---- outlines
const shape = (p: Path2D, x: number, y: number, w: number, h: number): Shape => ({ p, x, y, w, h })
export function box(x: number, y: number, w: number, h: number, r = 8) { const p = new Path2D(); p.roundRect(x, y, w, h, r); return shape(p, x, y, w, h) }
export function disc(x: number, y: number, r: number) { const p = new Path2D(); p.arc(x, y, r, 0, Math.PI * 2); return shape(p, x - r, y - r, 2 * r, 2 * r) }
export function poly(...q: number[]) {
  const p = new Path2D(), xs = q.filter((_, i) => i % 2 === 0), ys = q.filter((_, i) => i % 2)
  xs.forEach((x, i) => p.lineTo(x, ys[i])); p.closePath()
  const x = Math.min(...xs), y = Math.min(...ys)
  return shape(p, x, y, Math.max(...xs) - x, Math.max(...ys) - y)
}
export const ring = (x: number, y: number, r: number, n: number, turn = 0) => poly(...Array.from({ length: n }, (_, i) => [x + Math.cos(turn + i * 2 * Math.PI / n) * r, y + Math.sin(turn + i * 2 * Math.PI / n) * r]).flat())
export const cog = (x: number, y: number, R: number, r: number, n: number) => poly(...Array.from({ length: n * 4 }, (_, i) => { const l = i % 4 < 2 ? R : r, a = i * Math.PI / 2 / n; return [x + Math.cos(a) * l, y + Math.sin(a) * l] }).flat())

// ---- parts
/** An offset that points the same way on screen however the part is turned. */
function screen(d: number) { const m = g.getTransform(), a = Math.atan2(m.b, m.a); return [d * (Math.cos(a) + Math.sin(a)), d * (Math.cos(a) - Math.sin(a))] }
export function outline(s: Shape, w = line ? 2 : 1.8) {
  g.globalAlpha *= line ? 1 : 0.45
  g.strokeStyle = line ? INK : C.edge; g.lineWidth = w; g.lineJoin = 'round'; g.stroke(s.p)
  g.globalAlpha /= line ? 1 : 0.45
}
interface Finish { spin?: boolean; tube?: 'x' | 'y' }
/** One solid part. `up` is how far it stands above what's under it. */
export function solid(s: Shape, color: string, up = 0, finish: Finish = {}) {
  if (line) { g.fillStyle = PAPER; g.fill(s.p); outline(s); return }
  if (up) {
    const far = up * 1.7 * lift, all = new Path2D()
    for (let i = 0; i <= far; i += 2.5) { const [x, y] = screen(i); all.addPath(s.p, new DOMMatrix([1, 0, 0, 1, x, y])) }
    g.fillStyle = C.shadow; g.fill(all)
  }
  let fill: CanvasGradient
  if (finish.spin) { // brushed metal, as if turned on a lathe
    fill = g.createConicGradient(0.6, s.x + s.w / 2, s.y + s.h / 2)
    ;[0, 0.12, 0.25, 0.4, 0.5, 0.62, 0.75, 0.9, 1].forEach((k, i) => fill.addColorStop(k, tint(color, i % 2 ? -0.13 : 0.2)))
  } else if (finish.tube) {
    fill = finish.tube === 'x' ? g.createLinearGradient(0, s.y, 0, s.y + s.h) : g.createLinearGradient(s.x, 0, s.x + s.w, 0)
    for (const [k, by] of [[0, -0.12], [0.28, 0.38], [0.55, 0], [1, -0.42]]) fill.addColorStop(k, tint(color, by))
  } else {
    fill = g.createLinearGradient(s.x, s.y, s.x + s.w, s.y + s.h)
    fill.addColorStop(0, tint(color, 0.12)); fill.addColorStop(1, tint(color, -0.1))
  }
  g.fillStyle = fill; g.fill(s.p)
  if (up > 2) { // a lit edge and a shaded one
    g.save(); g.clip(s.p); g.lineWidth = 5
    const [a, b] = screen(1.5), [c, d] = screen(-3.5)
    g.translate(a, b); g.strokeStyle = 'rgba(255,255,255,.42)'; g.stroke(s.p)
    g.translate(c, d); g.strokeStyle = 'rgba(0,0,0,.24)'; g.stroke(s.p)
    g.restore()
  }
  outline(s)
}
/** A hole, with its rim's shadow falling inside. */
export function well(s: Shape, color = C.dark) {
  g.fillStyle = line ? PAPER : color; g.fill(s.p)
  if (!line) { g.save(); g.clip(s.p); g.strokeStyle = 'rgba(0,0,0,.35)'; g.lineWidth = 16; const [a, b] = screen(3); g.translate(a, b); g.stroke(s.p); g.restore() }
  outline(s)
}
export function stroke(color: string, w: number, ...q: number[]) {
  g.strokeStyle = line ? INK : color; g.lineWidth = line ? 1.8 : w; g.lineCap = g.lineJoin = 'round'
  g.beginPath(); for (let i = 0; i < q.length; i += 2) g.lineTo(q[i], q[i + 1]); g.stroke()
}
export function bolts(...q: number[]) { for (let i = 0; i < q.length; i += 2) solid(ring(q[i], q[i + 1], 5.5, 6), C.metal, 2) }
export function vents(x: number, y: number, w: number, h: number, n: number) { for (let i = 0; i < n; i++) well(box(x + (i + 0.2) * w / n, y, w / n * 0.55, h, 3)) }
export function light(x: number, y: number, color: string, on = true, r = 5.5) {
  if (!line && on) { g.globalAlpha *= 0.28; g.fillStyle = color; g.beginPath(); g.arc(x, y, r * 2.2, 0, 7); g.fill(); g.globalAlpha /= 0.28 }
  const s = disc(x, y, r)
  g.fillStyle = on ? line ? '#1a8f4e' : color : line ? PAPER : '#15191b'; g.fill(s.p); outline(s)
}
export function hazard(s: Shape) {
  if (line) return outline(s)
  g.save(); g.clip(s.p); g.fillStyle = '#f0b323'; g.fill(s.p); g.strokeStyle = '#24282b'; g.lineWidth = 9
  for (let i = -s.h; i < s.w + s.h; i += 24) { g.beginPath(); g.moveTo(s.x + i, s.y + s.h); g.lineTo(s.x + i + s.h, s.y); g.stroke() }
  g.restore(); outline(s)
}
/** Draws something moved and turned, then puts the pen back. */
export function placed(x: number, y: number, turn: number, how: () => void) { g.save(); g.translate(x, y); g.rotate(turn); how(); g.restore() }
