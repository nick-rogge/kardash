// Pictures of everything players build. Each is drawn once from solid parts (see
// kit.ts) and kept; only the parts that move are drawn again each frame.
import { ITEM, itemHere, itemPicture, usePen } from './items'
import { C, INK, PAPER, begin, bolts, box, disc, hazard, isLine, light, outline, placed, poly, ring, solid, stroke, tint, vents, well, type G, type Shape } from './kit'

export interface Choice { item: number; recipe: number; sides: number[]; n: number; send: [number, number][] }
export interface Thing { id: number; kind: string; x: number; y: number; r: number; size: number; choice: Choice; wires: number[]; off?: boolean }
/** The last state byte from the server and when it came. */
export interface State { byte: number; at: number }
/** Where items pass in or out: the side, which tile along it, and if they leave there. */
export interface Port { side: number; at: number; out: boolean }

export const LOGIC = ['lever', 'sensor', 'clock', 'and', 'or', 'xor', 'not', 'toggle', 'lamp']
export const SIGNALS = LOGIC.filter(k => k !== 'lamp')
export const SENDS = ['belt', 'buffer', 'outlet', 'drill', 'smelter', 'assembler', 'tank']
export const isFlat = (k: string) => k === 'belt' || k === 'splitter'
export const MOVE_MS = 250
export const DX = [1, 0, -1, 0], DY = [0, 1, 0, -1]
const PAINT: Record<string, string> = { belt: '#59636a', splitter: C.red, buffer: C.cream, outlet: C.orange, inlet: C.teal, drill: C.yellow, smelter: C.red, assembler: C.blue, tank: C.teal, fence: '#8a5a33' }
/** Where a machine's openings are: one way in opposite one way out, always in the middle of a side. */
export function portsOf(kind: string, r: number, size: number): Port[] {
  const at = (size - 1) >> 1, ports: Port[] = []
  if (SENDS.includes(kind) && kind !== 'belt') ports.push({ side: r, at, out: true })
  for (const n of kind === 'tank' ? [1, 2, 3] : ['buffer', 'smelter', 'assembler'].includes(kind) ? [2] : []) ports.push({ side: (r + n) % 4, at, out: false })
  return ports
}

let g: G
const plate = (w: number, c: string) => { solid(box(6, 6, w - 12, w - 12, 20), C.dark, 12); solid(box(14, 14, w - 28, w - 28, 14), c, 8) }

// ---- belts

/** The middle line of a belt tile: straight, or a quarter turn from the side it's fed from. */
export function beltPoint(from: number, r: number, u: number): [number, number] {
  if ((from + 2) % 4 === r) return [50 + DX[r] * (u - 0.5) * 100, 50 + DY[r] * (u - 0.5) * 100]
  const a = u * Math.PI / 2, x = DX[r] * Math.cos(a) + DX[from] * Math.sin(a), y = DY[r] * Math.cos(a) + DY[from] * Math.sin(a)
  return [50 + (DX[r] + DX[from] - x) * 50, 50 + (DY[r] + DY[from] - y) * 50]
}
function beltLine(from: number, r: number) {
  const p = new Path2D(), bent = (from + 2) % 4 !== r
  if (!bent) { p.moveTo(...beltPoint(from, r, -0.02)); p.lineTo(...beltPoint(from, r, 1.02)) }
  else for (let i = 0; i <= 16; i++) p.lineTo(...beltPoint(from, r, i / 16))
  return p
}
function belt(from: number, r: number, phase: number) {
  const line = isLine(), p = beltLine(from, r)
  const pass = (c: string, w: number, a = 1) => { g.globalAlpha = a; g.strokeStyle = c; g.lineWidth = w; g.stroke(p); g.globalAlpha = 1 }
  g.lineCap = 'butt'
  if (line) { pass(INK, 90); pass(PAPER, 86); pass(INK, 70); pass(PAPER, 66) }
  else {
    pass(C.edge, 90, 0.6); pass(C.metal, 86); pass(tint(C.metal, 0.35), 80); pass(C.metal, 76)
    g.setLineDash([4, 21]); pass(C.edge, 84, 0.7); g.setLineDash([])
    pass(C.metal, 74); pass(C.edge, 69); pass(C.rubber, 65)
  }
  for (let i = -1; i <= 2; i++) {
    const u = (i + phase) / 2 + 0.1
    if (u < -0.15 || u > 1.15) continue
    const [x, y] = beltPoint(from, r, u), [a, b] = beltPoint(from, r, u + 0.02)
    placed(x, y, Math.atan2(b - y, a - x), () => stroke(line ? INK : C.rib, 5, -7, -17, 5, 0, -7, 17))
  }
}

// ---- machines, drawn 300 units across and scaled to fit

const M3 = 300
/** A robot arm reaching from (px, py) to (x, y). */
function arm(px: number, py: number, x: number, y: number) {
  const A = 78, B = 74, dx = x - px, dy = y - py, d = Math.min(A + B - 2, Math.hypot(dx, dy))
  const turn = Math.atan2(dy, dx) - Math.acos((A * A + d * d - B * B) / (2 * A * d)), ex = px + Math.cos(turn) * A, ey = py + Math.sin(turn) * A
  const link = (x1: number, y1: number, x2: number, y2: number, w: number, up: number) => placed(x1, y1, Math.atan2(y2 - y1, x2 - x1), () => {
    const l = Math.hypot(x2 - x1, y2 - y1)
    solid(box(-w / 2, -w / 2, l + w, w, w / 2), '#e9ecee', up); solid(box(w * 0.6, -w * 0.2, l - w * 1.2, w * 0.4, 3), C.blue)
  })
  link(px, py, ex, ey, 26, 12); link(ex, ey, x, y, 20, 8)
  solid(disc(px, py, 19), C.metal, 6, { spin: true }); solid(disc(ex, ey, 12), C.metal, 5, { spin: true }); solid(disc(x, y, 10), C.dark, 4)
  stroke(C.metal, 5, x - 9, y + 8, x - 9, y + 16); stroke(C.metal, 5, x + 9, y + 8, x + 9, y + 16)
}
interface Machine { low(): void; mid(t: number, on: boolean, makes: number): void; top(on: boolean, makes: number): void }
const screenPanel = (x: number, y: number, on: boolean) => { solid(box(x, y, 50, 38, 6), C.dark, 8); light(x + 13, y + 13, C.on, on); light(x + 13, y + 27, C.off, !on); stroke('#8fd8ff', 4, x + 27, y + 13, x + 40, y + 13); stroke('#8fd8ff', 4, x + 27, y + 24, x + 36, y + 24) }
/** Posts and rails, reaching towards whichever sides have more fence. */
function fence(sides: number[]) {
  for (const s of sides) placed(50, 50, s * Math.PI / 2, () => { solid(box(8, -13, 44, 8, 2), '#a9743f', 5); solid(box(8, 5, 44, 8, 2), '#a9743f', 5) })
  solid(box(35, 35, 30, 30, 5), '#7a4c28', 10); solid(box(42, 42, 16, 16, 3), '#a9743f', 2)
}
/** The meter that stands over a belt as it leaves a pad. */
export function drawMeter(to: G, r: number, rate: number | null, x: number, y: number, z: number, sheet: boolean) {
  const o = ROOM / 100 * z
  to.drawImage(keep(`meter${r % 2}`, 1, ROOM, fit(z), sheet, () => {
    placed(50, 50, r % 2 * Math.PI / 2, () => { for (const v of [-58, 42]) solid(box(-30, v, 60, 16, 4), C.dark, 8) })
    solid(box(4, 14, 92, 72, 10), C.yellow, 14); well(box(12, 24, 76, 52, 6), '#10201a')
  }), x - o, y - o, z + 2 * o, z + 2 * o)
  to.fillStyle = sheet ? INK : C.on; to.textAlign = 'center'; to.textBaseline = 'middle'
  to.font = `600 ${z * 0.42}px "Barlow Condensed", "Arial Narrow", sans-serif`; to.fillText(rate === null ? '–' : `${rate}`, x + z / 2, y + z * 0.52)
}
const MACHINES: Record<string, Machine> = {
  drill: {
    low() {
      plate(M3, C.yellow); hazard(disc(150, 150, 110)); well(disc(150, 150, 98))
      for (const [x, y] of [[40, 40], [260, 40], [40, 260], [260, 260]]) { solid(disc(x, y, 20), C.metal, 8, { spin: true }); solid(disc(x, y, 9), C.dark) }
    },
    mid(t) {
      placed(150, 150, t * 2.2, () => {
        solid(disc(0, 0, 82), C.metal, 0, { spin: true })
        for (let i = 0; i < 3; i++) placed(0, 0, i * 2.0944, () => { solid(poly(14, -15, 78, -20, 88, 0, 78, 12, 14, 15), '#cfd4d8', 5); for (const x of [34, 52, 70]) solid(poly(x, -22, x + 9, -22, x + 5, -10), C.dark, 2) })
      })
    },
    top(on) {
      const dark = tint(C.yellow, -0.28)
      solid(box(20, 122, 260, 56, 10), dark, 20); solid(box(32, 131, 236, 8, 4), C.metal); solid(box(32, 161, 236, 8, 4), C.metal)
      solid(ring(150, 150, 50, 8, Math.PI / 8), C.yellow, 14); solid(disc(150, 150, 34), C.metal, 8, { spin: true }); solid(disc(150, 150, 14), C.dark, 4)
      bolts(150, 110, 150, 190, 110, 150, 190, 150)
      solid(box(26, 196, 30, 44, 5), C.dark, 6); light(41, 208, C.on, on); light(41, 226, C.off, !on)
    },
  },
  smelter: {
    low() {
      plate(M3, C.red); vents(92, 256, 116, 20, 8)
      solid(ring(150, 150, 112, 8, Math.PI / 8), tint(C.red, -0.28), 12); solid(disc(150, 150, 92), C.metal, 8, { spin: true }); solid(disc(150, 150, 80), '#b8745c')
      for (let i = 0; i < 18; i++) { const c = Math.cos(i * Math.PI / 9), s = Math.sin(i * Math.PI / 9); stroke('#7a4333', 2.2, 150 + c * 56, 150 + s * 56, 150 + c * 79, 150 + s * 79) }
      well(disc(150, 150, 56), '#3a1a10')
    },
    mid(t, on) {
      const s = disc(150, 150, 52)
      if (isLine()) { outline(s); stroke(INK, 1, 112, 150, 188, 150); stroke(INK, 1, 150, 112, 150, 188); return }
      const k = 0.5 + 0.5 * Math.sin(t * 2.4), q = g.createRadialGradient(145, 143, 4, 150, 150, 54)
      if (on) { q.addColorStop(0, '#fff3b8'); q.addColorStop(0.35 + 0.12 * k, '#ffb03a'); q.addColorStop(1, '#d9400f') }
      else { q.addColorStop(0, '#6b4336'); q.addColorStop(1, '#43261d') }
      g.fillStyle = q; g.fill(s.p)
      g.save(); g.clip(s.p); g.fillStyle = on ? 'rgba(120,30,5,.38)' : 'rgba(0,0,0,.25)'
      for (let i = 0; i < 4; i++) { const a = t * 0.35 + i * 1.7, r = 18 + i * 8; g.fill(ring(150 + Math.cos(a) * r, 150 + Math.sin(a) * r, 9 + i * 1.5, 6, a).p) }
      g.restore()
      if (on) { g.fillStyle = `rgba(255,154,58,${0.12 + 0.08 * k})`; g.beginPath(); g.arc(150, 150, 96, 0, 7); g.fill() }
    },
    top(on, makes) {
      for (let i = 0; i < 4; i++) placed(150, 150, Math.PI / 4 + i * Math.PI / 2, () => { solid(box(50, -11, 58, 22, 5), C.metal, 9); solid(box(84, -16, 28, 32, 5), C.dark, 5) })
      solid(box(54, 34, 62, 22, 11), C.metal, 8, { tube: 'x' }); solid(disc(48, 48, 33), C.metal, 26, { spin: true }); well(disc(48, 48, 21), '#15171a')
      screenPanel(222, 28, on); bolts(272, 272)
      if (makes) { solid(box(20, 218, 62, 62, 10), C.cream, 8); itemHere(makes, 49, 247, 1.05) } else bolts(28, 272)
    },
  },
  assembler: {
    low() {
      plate(M3, C.blue); well(box(34, 34, 232, 232, 16))
      for (const x of [84, 216]) { stroke(C.metal, 7, x, 48, x, 252); stroke(C.dark, 1.6, x, 48, x, 252) }
    },
    mid(t, on, makes) {
      placed(150, 150, t * 0.5, () => { solid(disc(0, 0, 54), C.metal, 5, { spin: true }); for (let i = 0; i < 8; i++) placed(0, 0, i * Math.PI / 4, () => solid(box(41, -4, 10, 8, 2), C.dark)); solid(disc(0, 0, 37), C.deck, 3) })
      if (makes) itemHere(makes, 148, 148, 1.3)
      const a = (Math.sin(t * 1.7) + 1) / 2, b = (Math.sin(t * 1.7 + 2.4) + 1) / 2
      arm(66, 72, 92 + a * 24, 206 - a * 40); arm(234, 228, 208 - b * 24, 94 + b * 40)
      if (on && !isLine() && a > 0.97) { g.fillStyle = '#fff7c8'; g.beginPath(); g.arc(117, 172, 9, 0, 7); g.fill() }
    },
    top(on) { solid(box(112, 16, 76, 26, 6), tint(C.blue, -0.28), 10); vents(120, 22, 60, 14, 6); solid(box(222, 28, 46, 30, 6), C.dark, 8); light(236, 43, C.on, on); light(254, 43, C.off, !on); bolts(28, 28, 28, 272, 272, 272) },
  },
  // Mostly underground: a sunken collar with a wide lid just showing above the grass.
  tank: {
    low() {
      solid(box(5, 5, 290, 290, 26), '#b9b7ae', 3); well(box(20, 20, 260, 260, 20), '#5c5346')
      for (const [x, y] of [[46, 46], [254, 46], [46, 254], [254, 254]]) solid(box(x - 15, y - 15, 30, 30, 5), C.dark, 2)
      solid(ring(150, 150, 128, 16, Math.PI / 16), tint(C.teal, -0.4), 2); well(disc(150, 150, 118), '#1b2b2a')
    },
    mid() {},
    top() {
      solid(disc(150, 150, 110), C.teal, 5)
      for (let i = 0; i < 12; i++) placed(150, 150, i * Math.PI / 6, () => solid(box(62, -3, 44, 6, 2), tint(C.teal, -0.2)))
      solid(disc(150, 150, 60), tint(C.teal, 0.18), 5); solid(disc(150, 150, 47), C.metal, 3, { spin: true })
      solid(box(116, 143, 68, 14, 5), C.dark, 5); solid(box(143, 116, 14, 68, 5), C.dark, 5); solid(disc(150, 150, 13), C.yellow, 4)
      for (let i = 0; i < 8; i++) { const a = (i + 0.5) * Math.PI / 4; solid(ring(150 + Math.cos(a) * 101, 150 + Math.sin(a) * 101, 4.5, 6), C.metal, 1) }
      solid(box(228, 42, 34, 20, 5), C.cream, 4); solid(box(38, 238, 34, 20, 5), C.cream, 4)
    },
  },
  buffer: {
    low() { plate(M3, C.metal); bolts(30, 30, 270, 30, 30, 270, 270, 270) },
    mid() {},
    top() {
      solid(disc(150, 150, 124), C.cream, 28, { spin: true })
      const track = disc(150, 150, 103); g.lineWidth = 15; g.strokeStyle = isLine() ? INK : C.dark; g.stroke(track.p); if (isLine()) { g.lineWidth = 11; g.strokeStyle = PAPER; g.stroke(track.p) }
      for (let i = 0; i < 8; i++) placed(150, 150, i * Math.PI / 4 + 0.2, () => solid(box(46, -5, 42, 10, 3), C.metal, 3))
      solid(disc(150, 150, 46), tint(C.cream, -0.28), 9); solid(disc(150, 150, 32), C.metal, 5, { spin: true }); stroke(C.dark, 7, 134, 150, 166, 150)
      for (let i = 0; i < 8; i++) solid(disc(150 + Math.cos(i * Math.PI / 4) * 39, 150 + Math.sin(i * Math.PI / 4) * 39, 3.4), C.dark)
    },
  },
}
/** A covered opening where a belt goes in or out. */
function hood(size: number, p: Port, c: string) {
  const a = p.at * 100 + 50, x = [size * 100, a, 0, a][p.side], y = [a, size * 100, a, 0][p.side], deep = size === 1 ? 28 : 46
  placed(x, y, p.side * Math.PI / 2, () => {
    solid(box(-deep, -47, deep + 12, 94, 8), c, 9); well(box(3, -34, 9, 68, 2))
    const f = p.out ? 1 : -1, m = 2 - deep / 2; stroke('#fff', 6, m - 6 * f, -12, m + 6 * f, 0, m - 6 * f, 12)
  })
}

// ---- one-tile things

function small(kind: string, r: number, on: boolean, makes: number) {
  if (kind === 'splitter') {
    solid(box(2, 2, 96, 96, 12), C.red, 8); solid(disc(50, 50, 31), C.metal, 4, { spin: true }); well(disc(50, 50, 24), C.rubber)
    for (const side of [r + 3, r, r + 1]) placed(50, 50, side * Math.PI / 2, () => stroke('#fff', 5, 35, -8, 42, 0, 35, 8))
    return
  }
  if (kind === 'outlet' || kind === 'inlet') {
    const c = PAINT[kind]
    solid(box(4, 4, 92, 92, 12), c, 12); hazard(box(14, 9, 72, 9, 3)); well(box(16, 24, 68, 62, 8))
    if (kind === 'outlet' && makes) itemHere(makes, 48, 53, 1.05)
    if (kind === 'inlet') { stroke('#8fe0d6', 7, 33, 38, 50, 52, 67, 38); stroke('#8fe0d6', 7, 33, 56, 50, 70, 67, 56) }
    return
  }
  // Logic parts look like chips, so circuits read as circuits.
  const lamp = kind === 'lamp'
  for (const v of [26, 50, 74]) solid(box(0, v - 5, 100, 10, 2), '#d9b45a', 2)
  if (kind === 'sensor') placed(50, 50, r * Math.PI / 2, () => solid(poly(34, -20, 50, -11, 50, 11, 34, 20), C.metal, 3))
  solid(box(9, 9, 82, 82, 12), lamp ? C.dark : C.violet, 8)
  if (kind === 'lever') { solid(box(23, 35, 54, 30, 15), C.metal, 2); solid(disc(on ? 62 : 38, 50, 18), on ? C.on : C.off, 6) }
  else if (kind === 'sensor') { solid(disc(50, 50, 28), C.metal, 5, { spin: true }); well(disc(50, 50, 19), '#14181c'); light(50, 50, C.on, on, 8) }
  else if (kind === 'clock') { solid(disc(50, 50, 30), C.cream, 5); outline(disc(50, 50, 30)); stroke(on ? '#1a8f4e' : C.dark, 5, 50, 30, 50, 50, 64, 58); light(80, 20, C.on, on) }
  else if (lamp) { solid(disc(50, 50, 32), C.metal, 4, { spin: true }); solid(disc(50, 50, 25), on ? '#ffd24a' : '#6d6a5c', 5); if (on && !isLine()) { const q = g.createRadialGradient(48, 46, 2, 50, 50, 48); q.addColorStop(0, '#fffbe0'); q.addColorStop(0.4, 'rgba(255,214,90,.8)'); q.addColorStop(1, 'rgba(255,214,90,0)'); g.fillStyle = q; g.fillRect(0, 0, 100, 100) } if (isLine() && on) light(50, 50, C.on, true, 10) }
  else {
    const word = { and: 'AND', or: 'OR', xor: 'XOR', not: 'NOT', toggle: 'MEM' }[kind]!
    g.fillStyle = isLine() ? INK : '#fff'; g.font = '600 37px "Barlow Condensed", "Arial Narrow", sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'
    g.fillText(word, 50, 56); light(77, 23, C.on, on)
  }
}

// ---- keeping pictures

const kept = new Map<string, HTMLCanvasElement>()
export function forget() { kept.clear() }
/** Room around a picture for its shadow, in units. */
const ROOM = 50
/** Pictures are kept at a few sizes, in pixels a tile, so they stay sharp up close. */
const fit = (z: number) => [16, 32, 64].find(k => k >= z * 0.95) ?? 112
function keep(key: string, tiles: number, room: number, k: number, sheet: boolean, how: () => void) {
  key += `|${k}|${sheet}`
  let c = kept.get(key)
  if (!c) {
    if (kept.size > 700) kept.clear()
    c = document.createElement('canvas'); c.width = c.height = Math.round((tiles * 100 + room * 2) * k / 100)
    pen(c.getContext('2d')!, sheet); g.scale(k / 100, k / 100); g.translate(room, room); how()
    kept.set(key, c)
  }
  return c
}
function pen(ctx: G, sheet: boolean) { g = ctx; begin(ctx, sheet); usePen(ctx) }
const PHASES = 8

/** Belts and splitters. `from` is the side it's fed from, `moved` how far the belts are through this step. */
export function drawFlat(to: G, t: { kind: string; r: number }, from: number, moved: number, x: number, y: number, x2: number, y2: number, z: number, sheet: boolean) {
  if (z < 9) { to.fillStyle = sheet ? '#8b98a3' : PAINT[t.kind]; to.fillRect(x, y, Math.max(1, x2 - x), Math.max(1, y2 - y)); return }
  const k = fit(z)
  if (t.kind === 'splitter') {
    const o = ROOM / 100 * z
    to.drawImage(keep(`splitter${t.r}`, 1, ROOM, k, sheet, () => small('splitter', t.r, false, 0)), x - o, y - o, x2 - x + 2 * o, y2 - y + 2 * o)
    return
  }
  const phase = Math.floor(moved * 2 * PHASES) % PHASES
  to.drawImage(keep(`belt${from}${t.r}${phase}`, 1, 0, k, sheet, () => belt(from, t.r, phase / PHASES)), x, y, x2 - x, y2 - y)
}

/** The shadow under a belt tile, added to one path so tiles don't darken each other. */
export function beltShadow(p: Path2D, from: number, r: number, x: number, y: number, z: number) {
  const o = z * 0.09, u = z / 100
  if ((from + 2) % 4 === r) { const flat = r % 2 === 0; p.rect(x + o + (flat ? 0 : 5 * u), y + o + (flat ? 5 * u : 0), flat ? z + 1 : 90 * u, flat ? 90 * u : z + 1); return }
  const cx = x + o + (50 + (DX[r] + DX[from]) * 50) * u, cy = y + o + (50 + (DY[r] + DY[from]) * 50) * u
  p.moveTo(cx, cy)
  for (let i = 0; i <= 8; i++) { const [a, b] = beltPoint(from, r, i / 8); p.lineTo(cx + (x + o + a * u - cx) * 1.9, cy + (y + o + b * u - cy) * 1.9) }
  p.closePath()
}

/** Everything else. `time` is in seconds, or null to hold still. */
export function drawThing(to: G, t: { kind: string; r: number; size: number }, byte: number, ports: Port[], x: number, y: number, z: number, sheet: boolean, makes: number, time: number | null) {
  const w = t.size * z, on = byte > 0
  if (z < 9) { to.fillStyle = sheet ? '#6d7c88' : PAINT[t.kind] ?? C.violet; to.fillRect(x, y, Math.max(1, w), Math.max(1, w)); return }
  const k = fit(z), m = MACHINES[t.kind], o = ROOM / 100 * z, scale = t.size / 3
  const put = (c: HTMLCanvasElement) => to.drawImage(c, x - o, y - o, w + 2 * o, w + 2 * o)
  if (!m) {
    const turned = t.kind === 'sensor' || t.kind === 'splitter' ? t.r : 0, holes = ports.map(p => `${p.side}${p.out}`).join()
    put(keep(`${t.kind}${turned}${on && t.kind !== 'outlet'}${makes}${holes}`, 1, ROOM, k, sheet, () => {
      if (t.kind === 'fence') return fence(ports.map(p => p.side))
      small(t.kind, t.r, on, makes)
      if (t.kind === 'outlet' || t.kind === 'inlet') for (const p of ports) if (p.out) hood(1, p, PAINT[t.kind])
    }))
    return
  }
  const lit = on && t.kind !== 'buffer', holes = ports.map(p => `${p.side}${p.at}${p.out}`).join()
  const top = () => { g.save(); g.scale(scale, scale); m.top(lit, makes); g.restore(); if (t.kind !== 'buffer') doors() }
  const doors = () => { for (const p of ports) hood(t.size, p, tint(PAINT[t.kind], -0.28)) }
  const low = () => { if (t.kind === 'buffer') { g.save(); g.scale(scale, scale); m.low(); g.restore(); doors() } else { g.scale(scale, scale); m.low(); g.scale(1 / scale, 1 / scale) } }
  const mid = (s: number) => { g.save(); g.scale(scale, scale); m.mid(s, lit, makes); g.restore() }
  const key = `${t.kind}${t.size}${lit}${makes}${holes}`
  if (time === null || !lit || t.kind === 'buffer') put(keep(key, t.size, ROOM, k, sheet, () => { low(); mid(0.6); top() }))
  else {
    put(keep(key + 'low', t.size, ROOM, k, sheet, low))
    to.save(); to.translate(x, y); to.scale(z / 100, z / 100); pen(to, sheet); mid(time); to.restore()
    put(keep(key + 'top', t.size, ROOM, k, sheet, top))
  }
  if (t.kind === 'buffer' && byte) { // how full it is
    to.strokeStyle = sheet ? INK : C.yellow; to.lineWidth = w * (sheet ? 0.02 : 0.034); to.lineCap = 'butt'
    to.beginPath(); to.arc(x + w / 2, y + w / 2, w * 103 / 300, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * byte / 31); to.stroke()
  }
}

export function drawCargo(to: G, id: number, x: number, y: number, z: number, sheet: boolean) {
  const s = z * ITEM / 100 * 1.1
  to.drawImage(itemPicture(id, sheet, z > 70 ? 1.3 : 0.75), x - s * 28 / ITEM, y - s * 28 / ITEM, s, s)
}

/** Thumbnail for buttons. */
export function thingPicture(kind: string, size: number) {
  const c = document.createElement('canvas'); c.width = c.height = 192
  const h = c.getContext('2d')!, z = 176 / (size + 0.16)
  if (kind === 'belt') { drawFlat(h, { kind, r: 0 }, 2, 0, 16, 16, 176, 176, 160, false); return c }
  if (kind === 'splitter') { drawFlat(h, { kind, r: 0 }, 2, 0, 12, 12, 164, 164, 152, false); return c }
  drawThing(h, { kind, r: 0, size }, kind === 'lamp' ? 1 : 0, kind === 'fence' ? [0, 2].map(side => ({ side, at: 0, out: false })) : portsOf(kind, 0, size), 6, 6, z, false, 0, null)
  return c
}
