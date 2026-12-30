// Pictures of items, used in windows, on belts and in storage.
import { begin, bolts, box, cog, disc, isLine, placed, poly, ring, shadows, solid, stroke, tint, well, type G, type Shape } from './kit'

const lumps = (c: string, sides: number) => { for (const [x, y, r, a] of [[-9, -8, 13, 0], [10, -5, 12, 1], [-1, 10, 13, 2]]) solid(ring(x, y, r, sides, a), c, 4) }
const bar = (c: string) => { solid(box(-22, -13, 44, 26, 3), c, 5); solid(box(-14, -7, 28, 14, 2), tint(c, 0.35)) }
const drop = (c: string) => {
  const p = new Path2D('M0 -23C5 -11 17 -4 17 7A17 16 0 0 1 -17 7C-17 -4 -5 -11 0 -23Z'), s: Shape = { p, x: -17, y: -23, w: 34, h: 46 }
  solid(s, c, 5); stroke(tint(c, 0.6), 3, -9, 6, -7, 12, -2, 15)
}
/** Each is about 46 units across, centred on 0. */
const ART: Record<number, () => void> = {
  1: () => placed(0, 0, -0.5, () => { for (const y of [-9, 9]) { solid(box(-21, y - 8, 42, 16, 4), '#a06a3a', 5, { tube: 'x' }); solid(box(14, y - 8, 8, 16, 3), '#e2b57d') } }),
  2: () => lumps('#9b9a96', 6),
  3: () => lumps('#a8606c', 6),
  4: () => lumps('#e08448', 6),
  5: () => lumps('#3a3a44', 5),
  6: () => { for (const y of [-15, -3, 9]) solid(box(-20 + (y & 4), y - 2, 36, 12, 2), '#e9dfc4', 4) },
  7: () => { for (const [x, y] of [[-9, -8], [9, -6], [0, 9]]) solid(disc(x, y, 12), '#c0785c', 4) },
  8: () => drop('#3a2a52'),
  10: () => { solid(disc(0, 0, 21), '#d3b271', 4); solid(disc(-2, -2, 14), '#e0c48a', 3); solid(disc(-4, -4, 7), '#efdaa8', 3) },
  11: () => drop('#3f8ea8'),
  12: () => bar('#9aa5af'),
  13: () => bar('#d6773b'),
  14: () => { solid(box(-18, -18, 36, 36, 3), '#a9d8dc', 5); stroke('#f3fdfd', 4, -8, 6, 6, -8); stroke('#f3fdfd', 3, 0, 9, 9, 0) },
  15: () => { solid(box(-22, -13, 44, 26, 3), '#b4553a', 6); for (const x of [-12, 0, 12]) well(disc(x, 0, 4)) },
  16: () => { solid(box(-19, -19, 38, 38, 4), '#c9c8c2', 6); for (const [x, y] of [[-9, -6], [5, -10], [8, 6], [-5, 9]]) well(disc(x, y, 1.6), '#8f8e88') },
  17: () => { solid(box(-23, -14, 46, 28, 2), '#5d7388', 5); solid(box(-23, -14, 46, 8, 2), '#7c93a8'); solid(box(-23, 6, 46, 8, 2), '#7c93a8') },
  18: () => { solid(cog(0, 0, 22, 16, 8), '#a3adb6', 5, { spin: true }); well(disc(0, 0, 7)) },
  19: () => { solid(disc(0, 0, 21), '#59636b', 5); solid(disc(0, 0, 16), '#e08a4a'); for (const r of [13, 10]) well(disc(0, 0, r), '#d6773b'); well(disc(0, 0, 6)) },
  20: () => { solid(box(13, -4, 11, 8, 1), '#d5dadd', 2); solid(box(-21, -14, 36, 28, 5), '#3a7f98', 6, { tube: 'x' }); for (const x of [-13, -6, 1, 8]) stroke('#24536a', 2.5, x, -11, x, 11) },
  21: () => { solid(box(-21, -17, 42, 34, 3), '#217452', 4); for (const y of [-9, 9]) for (const x of [-14, 14]) { stroke('#8fe0b9', 2, x, y, x / 3, y / 3) } solid(box(-8, -8, 16, 16, 2), '#1d262b', 3); for (const x of [-15, 15]) bolts(x, -11, x, 11) },
}
/** Draws an item centred on (x, y), in the same units as machines. */
export function itemHere(id: number, x: number, y: number, size = 1) { shadows(0.7); begin2(x, y, size, ART[id]); shadows(1) }
let pen: G
function begin2(x: number, y: number, size: number, art?: () => void) { if (!art) return; pen.save(); pen.translate(x, y); pen.scale(size, size); art(); pen.restore() }
export function usePen(g: G) { pen = g }

export function drawItem(g: G, id: number, t: number) {
  begin(g, false); pen = g
  g.save(); g.scale(t / 56, t / 56); itemHere(id, 26.5, 26.5); g.restore()
}

const made = new Map<string, HTMLCanvasElement>()
export const ITEM = 60
/** An item with room for its shadow, kept for the map. ITEM units across. */
export function itemPicture(id: number, line = false, scale = 1) {
  const key = `${id}${line}${scale}`
  let c = made.get(key)
  if (!c) {
    c = document.createElement('canvas'); c.width = c.height = Math.ceil(ITEM * scale)
    const g = c.getContext('2d')!, was = isLine()
    begin(g, line); pen = g; g.scale(scale, scale); itemHere(id, 28, 28)
    begin(g, was)
    made.set(key, c)
  }
  return c
}
