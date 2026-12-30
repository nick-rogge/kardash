// Paints map pieces. Each is painted once at a fitting size, then reused.
export const SIZE = 32
export const SIDE = 34
export interface Chunk { cx: number; cy: number; tiles: Uint8Array; version: number }

//                deep       sea        fresh      sand       grass      dirt       rock       snow
const LAND = [[38, 110, 136], [63, 142, 168], [88, 164, 184], [222, 206, 164], [147, 170, 124], [184, 160, 122], [166, 168, 163], [240, 243, 243]]
const css = (c: number[]) => `rgb(${c.map(Math.round).join()})`

/** A steady random number from 0 to 1 for a tile, so details never flicker. */
export function chance(x: number, y: number, n = 0) {
  let h = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(n + 1, 1274126177)
  h = Math.imul(h ^ (h >>> 13), 1274126177)
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296
}

const STEP = 14 // height between contours
const LOWEST = 70, PLATE = 0.045
type Roll = (n: number) => number
type G = CanvasRenderingContext2D

/** One piece of the map: flat colour, with the land stacked up in clean plates. */
export function paint(chunk: Chunk, t: number) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = SIZE * t
  const g = canvas.getContext('2d', { alpha: false })!
  const ground = (i: number, j: number) => chunk.tiles[((j + 1) * SIDE + i + 1) * 2] & 15
  const height = (i: number, j: number) => chunk.tiles[((j + 1) * SIDE + i + 1) * 2 + 1]
  const water = (k: number) => k < 3
  /** Land gets paler with every contour it climbs, the same in every piece. */
  const paler = (h: number) => 1 - (1 - PLATE) ** Math.max(0, Math.floor((h - LOWEST) / STEP) + 1)
  const all = (how: (i: number, j: number) => void) => { for (let j = 0; j < SIZE; j++) for (let i = 0; i < SIZE; i++) how(i, j) }

  if (t < 12) all((i, j) => {
    const k = ground(i, j), p = water(k) ? 0 : paler(height(i, j))
    g.fillStyle = css(LAND[k].map(v => v + (255 - v) * p)); g.fillRect(i * t, j * t, t, t)
  })
  else {
    // Edges between kinds of ground run through the middles of tiles, so they come out clean, not stepped.
    const kinds = new Set<number>()
    for (let j = -1; j <= SIZE; j++) for (let i = -1; i <= SIZE; i++) kinds.add(ground(i, j))
    const areas = [...kinds].sort().map(k => ({ k, base: new Path2D(), face: new Path2D() }))
    const cells = (how: (i: number, j: number) => void) => { for (let j = -1; j < SIZE; j++) for (let i = -1; i < SIZE; i++) how(i, j) }
    const none = new Path2D()
    cells((i, j) => { const k = ground(i, j); areas.find(a => a.k === k)!.base.rect((i + 0.5) * t, (j + 0.5) * t, t, t) })
    for (const a of areas) cells((i, j) => plate(a.face, none, 0.5, i, j, t, (x, y) => ground(x, y) === a.k ? 1 : 0))
    const lay = () => { for (const a of areas) { g.fillStyle = css(LAND[a.k]); g.fill(a.base) } for (const a of areas) { g.fillStyle = css(LAND[a.k]); g.fill(a.face) } }
    lay()

    // Each contour is the edge of a slightly paler plate lying on the one below.
    let high = 0
    for (let j = -1; j <= SIZE; j++) for (let i = -1; i <= SIZE; i++) if (!water(ground(i, j))) high = Math.max(high, height(i, j))
    g.lineCap = g.lineJoin = 'round'
    for (let level = LOWEST; level <= high; level += STEP) {
      const face = new Path2D(), rim = new Path2D()
      cells((i, j) => plate(face, rim, level - 0.5, i, j, t, height))
      g.save(); g.translate(t * 0.07, t * 0.07); g.strokeStyle = 'rgba(20,28,22,.1)'; g.lineWidth = t * 0.12; g.stroke(rim); g.restore()
      g.fillStyle = `rgba(255,255,255,${PLATE})`; g.fill(face)
      g.strokeStyle = 'rgba(28,35,32,.22)'; g.lineWidth = Math.max(1, t / 34); g.stroke(rim)
    }
    // Water lies below all of that, with the bank's shadow falling on it.
    if ([...kinds].some(water)) {
      const face = new Path2D(), bank = new Path2D()
      cells((i, j) => plate(face, bank, 0.5, i, j, t, (x, y) => water(ground(x, y)) ? 1 : 0))
      g.save(); g.clip(face); lay()
      g.translate(t * 0.12, t * 0.12); g.strokeStyle = 'rgba(10,40,55,.22)'; g.lineWidth = t * 0.3; g.stroke(bank); g.restore()
      g.strokeStyle = 'rgba(28,35,32,.45)'; g.lineWidth = Math.max(1, t / 26); g.stroke(bank)
    }
    // A faint tile grid, to build against.
    g.strokeStyle = 'rgba(28,35,32,.06)'; g.lineWidth = 1
    g.beginPath(); for (let n = 0; n < SIZE; n++) { g.moveTo(n * t + 0.5, 0); g.lineTo(n * t + 0.5, SIZE * t); g.moveTo(0, n * t + 0.5); g.lineTo(SIZE * t, n * t + 0.5) } g.stroke()
  }
  // One tile past each edge too, so nothing is cut where two pieces meet.
  for (let j = -1; j <= SIZE; j++) for (let i = -1; i <= SIZE; i++) {
    const d = chunk.tiles[((j + 1) * SIDE + i + 1) * 2] >> 4, wx = chunk.cx * SIZE + i, wy = chunk.cy * SIZE + j
    if (d) deposit(g, d, i * t, j * t, t, n => chance(wx, wy, n))
  }
  return canvas
}

/** Adds the part of a plate between four neighbouring tile centres, and its rim. */
function plate(face: Path2D, rim: Path2D, level: number, i: number, j: number, t: number, height: (i: number, j: number) => number) {
  const at = [[i, j], [i + 1, j], [i + 1, j + 1], [i, j + 1]], h = at.map(([a, b]) => height(a, b)), up = h.map(v => v > level)
  if (!up.includes(true)) return
  const spot = ([a, b]: number[]): [number, number] => [(a + 0.5) * t, (b + 0.5) * t]
  if (!up.includes(false)) { face.rect((i + 0.5) * t, (j + 0.5) * t, t, t); return }
  const cuts: [number, number][] = []
  let first = true
  for (let n = 0; n < 4; n++) {
    const m = (n + 1) % 4, put = (p: [number, number]) => { if (first) face.moveTo(...p); else face.lineTo(...p); first = false }
    if (up[n]) put(spot(at[n]))
    if (up[n] !== up[m]) {
      const k = (level - h[n]) / (h[m] - h[n]), p = spot([at[n][0] + (at[m][0] - at[n][0]) * k, at[n][1] + (at[m][1] - at[n][1]) * k])
      put(p); cuts.push(p)
    }
  }
  face.closePath()
  for (let n = 0; n + 1 < cuts.length; n += 2) { rim.moveTo(...cuts[n]); rim.lineTo(...cuts[n + 1]) }
}

const ORE: Record<number, string> = { 2: '#9b9a96', 3: '#a8606c', 4: '#e08448', 5: '#3a3a44', 6: '#e9dfc4', 7: '#c0785c' }
const TREES = [['#3f6b48', '#52825a', '#6f9d70'], ['#4a7345', '#5f8b54', '#7fa76c'], ['#35604a', '#467659', '#63927a']]
function deposit(g: G, d: number, x: number, y: number, t: number, r: Roll) {
  if (t < 12) { g.fillStyle = d === 1 ? TREES[r(1) > 0.5 ? 0 : 1][0] : d === 8 ? '#2b2036' : ORE[d]; g.fillRect(x, y, t, t); return }
  /** A flat-sided solid: shadow, sides, then a paler top. */
  const cut = (cx: number, cy: number, size: number, n: number, turn: number, color: string, up: number) => {
    const p = new Path2D()
    for (let q = 0; q < n; q++) { const a = turn + q * Math.PI * 2 / n; p.lineTo(Math.cos(a) * size * t, Math.sin(a) * size * t) }
    p.closePath()
    g.save(); g.translate(x + (cx + up) * t, y + (cy + up) * t); g.fillStyle = 'rgba(20,28,22,.34)'; g.fill(p)
    g.translate(-up * t, -up * t); g.fillStyle = color; g.fill(p); g.strokeStyle = 'rgba(28,35,32,.5)'; g.lineWidth = Math.max(0.7, t / 34); g.stroke(p); g.restore()
  }
  if (d === 1) {
    const cx = 0.44 + r(2) * 0.12, cy = 0.42 + r(3) * 0.12, s = 0.38 + r(4) * 0.12, c = TREES[Math.floor(r(5) * 3)]
    cut(cx, cy, s, 9, r(6), c[0], 0.13); cut(cx - 0.03, cy - 0.03, s * 0.68, 9, r(7), c[1], 0.05); cut(cx - 0.05, cy - 0.05, s * 0.34, 9, r(8), c[2], 0.03)
  } else if (d === 8) { // oil seeping up: a dark, glossy pool
    g.fillStyle = '#2b2036'; g.beginPath(); g.arc(x + t / 2, y + t / 2, t * 0.56, 0, 7); g.fill()
    g.strokeStyle = 'rgba(150,120,210,.55)'; g.lineWidth = t * 0.05; g.lineCap = 'round'; g.beginPath(); g.arc(x + t / 2, y + t / 2, t * 0.28, 3.4 + r(4), 5 + r(4)); g.stroke()
  } else {
    g.globalAlpha = 0.24; g.fillStyle = ORE[d]; g.beginPath(); g.arc(x + t / 2, y + t / 2, t * 0.72, 0, 7); g.fill(); g.globalAlpha = 1
    const sides = d === 7 ? 10 : d === 6 ? 4 : 6
    for (let n = 0; n < 4; n++) {
      const cx = 0.27 + (n % 2) * 0.46 + (r(n + 2) - 0.5) * 0.18, cy = 0.27 + (n >> 1) * 0.46 + (r(n + 6) - 0.5) * 0.18, s = 0.13 + r(n + 10) * 0.11, turn = r(n + 14) * 6
      cut(cx, cy, s, sides, turn, ORE[d], 0.07)
      g.globalAlpha = 0.3; g.fillStyle = '#fff'; g.beginPath(); for (let q = 0; q < sides; q++) { const a = turn + q * Math.PI * 2 / sides; g.lineTo(x + (cx - 0.02 + Math.cos(a) * s * 0.5) * t, y + (cy - 0.02 + Math.sin(a) * s * 0.5) * t) } g.fill(); g.globalAlpha = 1
    }
  }
}

/** The whole world as one picture, from the server's one byte a dot. */
export function paintWorld(dots: Uint8Array) {
  const side = Math.sqrt(dots.length)
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = side
  const g = canvas.getContext('2d')!, image = g.createImageData(side, side)
  const deposits = [[82, 130, 90], [155, 154, 150], [168, 96, 108], [224, 132, 72], [58, 58, 68], [233, 223, 196], [192, 120, 92], [43, 32, 54]]
  dots.forEach((b, n) => {
    const kind = b & 15, light = ((b >> 4) - 8) * 3.5
    const c = kind < 8 ? LAND[kind] : deposits[kind - 8]
    for (let k = 0; k < 3; k++) image.data[n * 4 + k] = c[k] + light
    image.data[n * 4 + 3] = 255
  })
  g.putImageData(image, 0, 0)
  return canvas
}
