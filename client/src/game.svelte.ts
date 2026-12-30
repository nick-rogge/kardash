// What the screens show. The server decides everything; this just keeps the
// latest answer and the map pieces near the camera.
import { connect } from '$link'
import { SIDE, SIZE, paintWorld, type Chunk } from './draw'
import { DX, DY, SENDS, isFlat, portsOf, type Choice, type Port, type State, type Thing } from './things'

export interface Item { id: number; name: string; symbol: string; color: string; era: number; group: string; gather: number; fluid?: boolean }
export interface Building { kind: string; name: string; group: string; size: number; era: number; pad: boolean; cost: Record<number, number>; about: string }
export interface Recipe { id: number; machine: string; in: Record<number, number>; out: [number, number]; ticks: number }
interface Rules {
  eras: { name: string; goal: string }[]; era: number; blueprint: { era: number; needs: string }
  tank: number; pad_cost: Record<number, number>; items: Item[]; buildings: Building[]; recipes: Recipe[]
}
/** What a thing is doing right now, as of the last look. */
export interface Live { id: number; stock: [number, number][]; out: [number, number]; held: number; on: boolean; working: boolean; total: number; ground: [number, number] }
export interface TileInfo { x: number; y: number; ground: number; item: number; left: number | null; can: boolean; abroad: boolean; pad: boolean; thing: Live | null }
export interface Pad { x: number; y: number; w: number; h: number }
/** Pads that touch, treated as one, with the box around them. */
export interface Sheet { pads: Pad[]; x0: number; y0: number; x1: number; y1: number }
/** What a tap on the map does while building. */
export type Tool = 'pick' | 'erase' | 'wire' | 'pad' | { kind: string; choice?: Choice }
export const TABS = ['Extraction', 'Production', 'Logistics', 'Power', 'Logic', 'General']

export const game = $state({
  online: false,
  rules: null as Rules | null,
  worlds: [] as { code: string; seed: string; mode: string }[],
  world: null as { code: string; seed: string; mode: string } | null,
  tanks: {} as Record<number, number>,
  pads: [] as Pad[],
  empty: true, // nothing built yet
  tile: null as TileInfo | null,
  thing: null as Thing | null, // the one that's picked
  finding: 0,
  note: '',
  moved: false,
  far: false, // zoomed out to the whole map
  window: '' as '' | 'storage' | 'find' | 'blueprint',
  building: false,
  tool: 'pick' as Tool,
  tab: 'Production',
  aimed: false, // by touch, an outline is waiting to be turned or placed
  hasTank: false,
  turn: 0,
  wireFrom: 0,
  sheet: null as Sheet | null,
  layers: { Logistics: true, Machines: true, Logic: true } as Record<string, boolean>,
})
export const creative = () => game.world?.mode === 'creative'
export const building = (kind: string) => game.rules!.buildings.find(b => b.kind === kind)!
export const recipe = (id: number) => game.rules!.recipes.find(r => r.id === id)

/** How a thing joins its neighbours. Only for drawing; the server works out its own. */
export interface Join { from: number; ports: Port[] }
/** Everything built, by id and by tile. The canvas reads these each frame. */
export const things = new Map<number, Thing>()
export const states = new Map<number, State>()
const byTile = new Map<string, Thing>()
export const thingAt = (x: number, y: number) => byTile.get(`${x},${y}`)
function mark(t: Thing, add: boolean) {
  joins.clear()
  for (let n = 0; n < t.size ** 2; n++) {
    const key = `${t.x + n % t.size},${t.y + Math.floor(n / t.size)}`
    if (add) byTile.set(key, t); else byTile.delete(key)
  }
}


const joins = new Map<number, Join>()
const middle = (t: Thing) => (t.size - 1) >> 1
/** The tile just outside, on one side. */
const beside = (t: Thing, side: number, at: number): [number, number] => [[t.x + t.size, t.x + at, t.x - 1, t.x + at][side], [t.y + at, t.y + t.size, t.y + at, t.y - 1][side]]
/** Does `a` hand items to whatever is on this tile, which is on its `side`? */
function sendsTo(a: Thing | undefined, side: number, x: number, y: number) {
  if (!a) return false
  if (a.kind === 'splitter') return side !== (a.r + 2) % 4
  if (!SENDS.includes(a.kind) || a.r !== side) return false
  const [p, q] = beside(a, side, middle(a))
  return p === x && q === y
}
export function join(t: Thing): Join {
  let j = joins.get(t.id)
  if (j) return j
  j = { from: (t.r + 2) % 4, ports: [] }
  if (t.kind === 'belt') {
    const fed = (side: number) => sendsTo(thingAt(...beside(t, side, 0)), (side + 2) % 4, t.x, t.y)
    const sides = [1, 3].map(n => (t.r + n) % 4).filter(side => fed(side))
    if (!fed(j.from) && sides.length === 1) j.from = sides[0]
  } else if (t.kind !== 'splitter') {
    j.ports = portsOf(t.kind, t.r, t.size)
  }
  joins.set(t.id, j)
  return j
}
/** The thing an item came from, one tile back along the way it moved. */
export const cameFrom = (t: Thing, way: number) => thingAt(t.x - DX[way], t.y - DY[way])

/** The camera and map pieces aren't reactive: the canvas reads them each frame. */
export const camera = { x: 0, y: 0, zoom: 18, goto: null as null | { x: number; y: number; zoom: number } }
export const chunks = new Map<string, Chunk>()
const asked = new Map<string, number>()
/** The world runs from -EDGE to EDGE both ways. */
export const EDGE = 1024
export const map = { changed: true, picture: null as HTMLCanvasElement | null, lands: [] as [number, number][], start: [0, 0] }

let noteTimer: ReturnType<typeof setTimeout>
export function note(text: string) {
  game.note = text
  clearTimeout(noteTimer)
  noteTimer = setTimeout(() => (game.note = ''), 3500)
}
export const item = (id: number) => game.rules!.items.find(i => i.id === id)!

let reopen = '' // the world to go back into after a dropped connection
const link = connect({
  up() { game.online = true },
  down() { game.online = false; asked.clear() },
  text(m) {
    if (m.type === 'hello') {
      game.rules = m.rules
      game.worlds = m.worlds
      if (reopen && !game.moved) link.send({ type: 'open', code: reopen })
    } else if (m.type === 'worlds') game.worlds = m.worlds
    else if (m.type === 'world') {
      const same = game.world?.code === m.code
      game.world = { code: m.code, seed: m.seed, mode: m.mode }
      game.tanks = m.tanks
      things.clear(); states.clear(); byTile.clear()
      for (const t of m.things) { things.set(t.id, t); mark(t, true) }
      counted()
      setPads(m.pads)
      lastView = ''
      game.moved = false
      reopen = m.code
      chunks.clear(); asked.clear()
      map.lands = m.lands
      map.start = [m.x, m.y]
      if (!same || !map.picture) { map.picture = null; link.send({ type: 'map' }) }
      if (!same) { Object.assign(camera, { x: m.x + 0.5, y: m.y + 0.5, zoom: 10, goto: null }); pick(null); game.window = ''; stopBuilding(); game.sheet = null }
      map.changed = true
    } else if (m.type === 'tile') { if (game.tile?.x === m.x && game.tile?.y === m.y) game.tile = m }
    else if (m.type === 'tanks') game.tanks = m.tanks
    else if (m.type === 'pads') { setPads(m.pads); map.changed = true }
    else if (m.type === 'things') {
      for (const id of m.gone) { const t = things.get(id); if (t) mark(t, false); things.delete(id); states.delete(id) }
      for (const t of m.things) { const old = things.get(t.id); if (old) mark(old, false); things.set(t.id, t); mark(t, true) }
      if (game.thing) { const t = things.get(game.thing.id); if (t) game.thing = t; else pick(null) }
      else if (game.tile) game.thing = thingAt(game.tile.x, game.tile.y) ?? null // picked just before it was built
      if (!things.has(game.wireFrom)) game.wireFrom = 0
      counted()
      map.changed = true
    }
    else if (m.type === 'example') camera.goto = { x: m.x, y: m.y, zoom: Math.min(34, innerWidth / 20) }
    else if (m.type === 'refused') note(m.text)
    else if (m.type === 'found') {
      game.finding = 0
      if (m.at) { goTo(m.at[0], m.at[1]); select(m.at[0], m.at[1]) }
      else note(`No ${item(m.item).name.toLowerCase()} left on your island.`)
      map.changed = true
    } else if (m.type === 'moved') { game.moved = true; reopen = '' }
    else if (m.type === 'error') { game.finding = 0; asked.clear(); note(m.text) }
  },
  bytes(v) {
    if (v.getUint8(0) === 1) {
      const key = `${v.getInt32(1, true)},${v.getInt32(5, true)}`
      asked.delete(key)
      chunks.set(key, { cx: v.getInt32(1, true), cy: v.getInt32(5, true), tiles: new Uint8Array(v.buffer, v.byteOffset + 9), version: 0 })
    } else if (v.getUint8(0) === 3) map.picture = paintWorld(new Uint8Array(v.buffer, v.byteOffset + 1))
    else if (v.getUint8(0) === 4) {
      const at = performance.now()
      for (let n = 1; n < v.byteLength; n += 5) states.set(v.getUint32(n, true), { byte: v.getUint8(n + 4), at })
    } else for (let at = 1; at < v.byteLength; at += 9) setTile(v.getInt32(at, true), v.getInt32(at + 4, true), v.getUint8(at + 8))
    map.changed = true
  },
})

/** Chunks overlap by a tile, so an edge tile lives in more than one. */
function setTile(x: number, y: number, packed: number) {
  const cx = Math.floor(x / SIZE), cy = Math.floor(y / SIZE)
  for (let j = cy - 1; j <= cy + 1; j++) for (let i = cx - 1; i <= cx + 1; i++) {
    const c = chunks.get(`${i},${j}`), tx = x - i * SIZE + 1, ty = y - j * SIZE + 1
    if (!c || tx < 0 || ty < 0 || tx >= SIDE || ty >= SIDE) continue
    c.tiles[(ty * SIDE + tx) * 2] = packed
    c.version++
  }
}

/** The land at a tile, if that piece of the map has arrived. */
export function landAt(x: number, y: number) {
  const cx = Math.floor(x / SIZE), cy = Math.floor(y / SIZE), c = chunks.get(`${cx},${cy}`)
  if (!c) return null
  const v = c.tiles[((y - cy * SIZE + 1) * SIDE + x - cx * SIZE + 1) * 2]
  return { ground: v & 15, deposit: v >> 4 }
}
const WOOD = 1, OIL = 8, SAND = 10, WET = 2, SANDY = 3, SOIL = [4, 5]
export const padAt = (x: number, y: number) => game.pads.some(p => x >= p.x && y >= p.y && x < p.x + p.w && y < p.y + p.h)
/** Is there anything here for an empty hand to pick? Plain ground isn't. */
export function worthPicking(x: number, y: number) {
  if (thingAt(x, y) || padAt(x, y)) return true
  const l = landAt(x, y)
  if (!l) return false
  return creative() ? l.deposit > WOOD : l.deposit > 0 || !SOIL.includes(l.ground)
}
/** Would this fit here? The server has the last word; this colours the outline. */
export function fits(kind: string, x: number, y: number) {
  const b = building(kind), ore = new Map<number, number>()
  let ok = !(kind === 'tank' && game.hasTank), sand = 0
  for (let n = 0; n < b.size ** 2; n++) {
    const tx = x + n % b.size, ty = y + Math.floor(n / b.size), l = landAt(tx, ty), old = thingAt(tx, ty), pad = padAt(tx, ty)
    if (!l) continue
    if (l.ground <= WET || (b.pad && !pad) || (kind === 'drill' && pad) || (old && !(isFlat(kind) && isFlat(old.kind)))) ok = false
    if (l.deposit > WOOD && l.deposit !== OIL) ore.set(l.deposit, (ore.get(l.deposit) ?? 0) + 1)
    else if (!l.deposit && l.ground === SANDY) sand++
  }
  if (kind !== 'drill') return { ok, digs: 0, share: 0 }
  const [digs, tiles] = [...ore].sort((a, c) => c[1] - a[1])[0] ?? [SAND, sand]
  return { ok: ok && tiles > 0, digs, share: tiles / b.size ** 2 }
}

/** Asks for whichever of these map pieces we don't have, closest first. */
export function need(wanted: [number, number][]) {
  const now = performance.now()
  const list = wanted.filter(([x, y]) => !chunks.has(`${x},${y}`) && now - (asked.get(`${x},${y}`) ?? -1e9) > 8000).slice(0, 48)
  if (!list.length || !game.online) return
  for (const [x, y] of list) asked.set(`${x},${y}`, now)
  link.send({ type: 'chunks', list })
  if (chunks.size > 1200) {
    const far = (c: Chunk) => Math.hypot(c.cx * SIZE - camera.x, c.cy * SIZE - camera.y)
    for (const [key] of [...chunks].sort((a, b) => far(b[1]) - far(a[1])).slice(0, 400)) chunks.delete(key)
  }
}

/** Tells the server which part is on screen, so it only sends changes there. */
let lastView = ''
export function look(x0: number, y0: number, x1: number, y1: number) {
  const round = (n: number, up: number) => (Math.floor(n / 16) + up) * 16
  const view = { x0: round(x0, 0), y0: round(y0, 0), x1: round(x1, 1), y1: round(y1, 1) }
  const key = Object.values(view).join()
  if (key === lastView || !game.online || !game.world) return
  lastView = key
  link.send({ type: 'view', ...view })
}

// ---- picking things and tiles

function pick(tile: TileInfo | null) { game.tile = tile; game.thing = tile ? thingAt(tile.x, tile.y) ?? null : null }
export const unpick = () => pick(null)
export function select(x: number, y: number) {
  pick({ x, y, ground: -1, item: 0, left: null, can: false, abroad: false, pad: false, thing: null })
  link.send({ type: 'look', x, y })
}
setInterval(() => { if (game.thing && game.tile && !document.hidden) link.send({ type: 'look', x: game.tile.x, y: game.tile.y }) }, 400)
export const gather = () => { if (game.tile?.can) link.send({ type: 'gather', x: game.tile.x, y: game.tile.y }) }

// ---- building

function counted() { game.empty = !things.size; game.hasTank = [...things.values()].some(t => t.kind === 'tank') }
export function startBuilding(tool: Tool = 'pick') { pick(null); game.window = ''; game.building = true; game.tool = tool }
export function stopBuilding() { game.building = false; game.tool = 'pick'; game.wireFrom = 0 }
export const build = (list: { kind: string; x: number; y: number; r: number; choice?: Choice }[]) => { if (list.length) link.send({ type: 'build', list }) }
export const layPad = (p: Pad) => link.send({ type: 'pad', ...p })
export const liftPad = (x: number, y: number) => link.send({ type: 'unpad', x, y })
export const erase = (list: [number, number][]) => { if (list.length) link.send({ type: 'remove', list }) }
export const turnThing = (id: number) => link.send({ type: 'turn', id })
export const choose = (t: Thing, change: Partial<Choice>) => link.send({ type: 'choose', id: t.id, choice: { ...$state.snapshot(t.choice), ...change } })
export const example = () => link.send({ type: 'example' })
export function wire(to: Thing | undefined) {
  if (!to) game.wireFrom = 0
  else if (!game.wireFrom) game.wireFrom = to.id
  else { if (to.id !== game.wireFrom) link.send({ type: 'wire', from: game.wireFrom, to: to.id }); game.wireFrom = 0 }
  map.changed = true
}

/** Groups pads that share an edge. */
export function sheets(): Sheet[] {
  const left = [...game.pads], found: Sheet[] = []
  const touch = (a: Pad, b: Pad) => {
    const x = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x), y = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)
    return (x === 0 && y > 0) || (y === 0 && x > 0)
  }
  while (left.length) {
    const pads = [left.pop()!]
    for (let n = 0; n < pads.length; n++) for (let k = left.length - 1; k >= 0; k--) if (touch(pads[n], left[k])) pads.push(...left.splice(k, 1))
    found.push({ pads, x0: Math.min(...pads.map(p => p.x)), y0: Math.min(...pads.map(p => p.y)), x1: Math.max(...pads.map(p => p.x + p.w)), y1: Math.max(...pads.map(p => p.y + p.h)) })
  }
  return found
}
export const padHas = (s: Sheet, x: number, y: number) => s.pads.some(p => x >= p.x && y >= p.y && x < p.x + p.w && y < p.y + p.h)
function setPads(pads: Pad[]) {
  game.pads = pads
  const open = game.sheet
  if (open) game.sheet = sheets().find(s => padHas(s, open.pads[0].x, open.pads[0].y)) ?? null
}
export function openSheet(s: Sheet) {
  stopBuilding(); pick(null)
  game.window = ''
  game.sheet = s
  game.building = true
  const zoom = Math.min(48, (innerWidth - 60) / (s.x1 - s.x0), (innerHeight - 370) / (s.y1 - s.y0))
  // The tools cover the bottom, so sit the pad in the space above them.
  camera.goto = { x: (s.x0 + s.x1) / 2, y: (s.y0 + s.y1) / 2 + 75 / zoom, zoom }
  map.changed = true
}
export function closeSheet() { game.sheet = null; stopBuilding(); pick(null); map.changed = true }

/** Glides there, zooming in if we're looking from far away. */
export function goTo(x: number, y: number) {
  camera.goto = { x: x + 0.5, y: y + 0.5, zoom: Math.max(10, camera.zoom) }
}
export function find(id: number) {
  game.finding = id
  game.window = ''
  link.send({ type: 'find', item: id, x: Math.floor(camera.x), y: Math.floor(camera.y) })
}
export const newWorld = (seed: string, mode: string) => link.send({ type: 'new', seed, mode })
export const openWorld = (code: string) => { game.moved = false; link.send({ type: 'open', code }) }
export function leaveWorld() {
  reopen = ''
  game.world = null; game.moved = false; game.window = ''
  closeSheet()
  link.send({ type: 'leave' })
}
