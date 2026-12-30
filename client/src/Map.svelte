<!-- The map: drag to move, pinch or scroll to zoom, tap a tile to pick it. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { SIZE, paint } from './draw'
  import { INK, MEASURE, PAPER } from './kit'
  import { LOGIC, MOVE_MS, drawMeter, portsOf, SIGNALS, DX, DY, beltPoint, beltShadow, drawCargo, drawFlat, drawThing, forget, isFlat, type State, type Thing } from './things'
  import { EDGE, board, build, building, cameFrom, camera, chunks, erase, fits, game, goTo, item, join, landAt, layPad, padAt, pickArea, resizePad, stamp, turnClip, type Pad, look, map, need, note, padHas, recipe, select, states, thingAt, things, turnThing, unpick, wire, worthPicking } from './game.svelte'

  let canvas: HTMLCanvasElement
  const MAX = 56
  /** Zoomed all the way out, the whole world just fits. */
  const TOOLBAR = 76
  const min = () => Math.min(width, height - TOOLBAR) / (EDGE * 2)
  /** Past this, single tiles are too small to see, so only the world picture is drawn. */
  const isFar = () => (width / camera.zoom / SIZE + 1) * (height / camera.zoom / SIZE + 1) > 200
  const still = matchMedia('(prefers-reduced-motion: reduce)')
  let width = 0, height = 0, dpr = 1

  interface Picture { image: HTMLCanvasElement; size: number; version: number; source: object; used: number }
  const pictures = new Map<string, Picture>()

  onMount(() => {
    const g = canvas.getContext('2d', { alpha: false })!
    const resize = new ResizeObserver(() => {
      dpr = Math.min(2, devicePixelRatio || 1)
      width = canvas.clientWidth; height = canvas.clientHeight
      canvas.width = width * dpr; canvas.height = height * dpr
      map.changed = true
    })
    resize.observe(canvas)
    // Otherwise the tap that opens a card also presses whatever the card put under the finger.
    canvas.addEventListener('touchend', e => e.preventDefault(), { passive: false })
    document.fonts?.ready.then(() => { pictures.clear(); forget(); map.changed = true })

    let frame = 0
    const loop = (now: number) => {
      frame = requestAnimationFrame(loop)
      glide()
      if (!map.changed) return
      map.changed = false
      draw(g, now)
    }
    frame = requestAnimationFrame(loop)
    const retry = setInterval(() => (map.changed = true), 2000) // asks again for anything that got lost
    return () => { cancelAnimationFrame(frame); clearInterval(retry); resize.disconnect() }
  })

  $effect(() => { void [game.tile, game.turn, game.wireFrom, game.layers.Logistics, game.layers.Machines, game.layers.Logic]; map.changed = true })
  $effect(() => { void [game.sheet, game.tool, game.building]; path = []; pull = null; stretch = null; map.changed = true })
  $effect(() => { void [game.picked, game.meters]; map.changed = true })
  $effect(() => { void game.tool; void game.building; untrack(() => { rested = ''; if (game.aimed) { game.aimed = false; hover = null } }) })

  function glide() {
    const to = camera.goto
    if (!to) return
    const dx = to.x - camera.x, dy = to.y - camera.y
    const grow = to.zoom / camera.zoom
    if (still.matches || (Math.hypot(dx, dy) * camera.zoom < 1 && Math.abs(grow - 1) < 0.01)) Object.assign(camera, { ...to, goto: null })
    else { camera.x += dx * 0.16; camera.y += dy * 0.16; camera.zoom *= grow ** 0.12 }
    map.changed = true
  }

  function draw(g: CanvasRenderingContext2D, now: number) {
    camera.x = Math.max(-EDGE, Math.min(EDGE, camera.x))
    camera.y = Math.max(-EDGE, Math.min(EDGE, camera.y))
    camera.zoom = Math.max(min(), camera.zoom)
    const z = camera.zoom * dpr, far = isFar()
    if (game.far !== far) game.far = far
    const left = camera.x - width / 2 / camera.zoom, top = camera.y - height / 2 / camera.zoom
    const x0 = Math.floor(left / SIZE), x1 = Math.floor((left + width / camera.zoom) / SIZE)
    const y0 = Math.floor(top / SIZE), y1 = Math.floor((top + height / camera.zoom) / SIZE)
    g.fillStyle = game.sheet ? '#dfe3e4' : '#145c76'
    g.fillRect(0, 0, canvas.width, canvas.height)
    if (game.sheet) {
      paper(g, left, top, z)
      built(g, now, left, top, z)
      plan(g, left, top, z)
      picked(g, left, top, z)
      return
    }

    g.imageSmoothingEnabled = true
    if (map.picture) g.drawImage(map.picture, (-EDGE - left) * z, (-EDGE - top) * z, EDGE * 2 * z, EDGE * 2 * z)
    if (far) pins(g, left, top, z)
    else {
      tiles(g, now, left, top, z, x0, y0, x1, y1)
      concrete(g, left, top, z)
      built(g, now, left, top, z)
      plan(g, left, top, z)
    }
    picked(g, left, top, z)
  }

  /** Where you started, and the lands you can't reach yet. */
  function pins(g: CanvasRenderingContext2D, left: number, top: number, z: number) {
    const u = dpr
    const spot = (x: number, y: number, color: string) => {
      g.fillStyle = color; g.strokeStyle = '#fff'; g.lineWidth = 2 * u
      g.beginPath(); g.arc(x, y, 12 * u, 0, 7); g.fill(); g.stroke()
    }
    g.lineCap = g.lineJoin = 'round'
    for (const [lx, ly] of map.lands) {
      const x = (lx - left) * z, y = (ly - top) * z
      spot(x, y, '#17242c')
      g.fillStyle = '#fff'; g.fillRect(x - 5 * u, y - 1 * u, 10 * u, 7 * u)
      g.beginPath(); g.arc(x, y - 1.5 * u, 3.2 * u, Math.PI, 0); g.stroke()
    }
    const x = (map.start[0] - left) * z, y = (map.start[1] - top) * z
    spot(x, y, '#d9421f')
    g.fillStyle = '#fff'
    g.beginPath(); g.moveTo(x - 6 * u, y); g.lineTo(x, y - 6 * u); g.lineTo(x + 6 * u, y); g.lineTo(x + 4 * u, y); g.lineTo(x + 4 * u, y + 5 * u); g.lineTo(x - 4 * u, y + 5 * u); g.lineTo(x - 4 * u, y); g.fill()
  }

  function tiles(g: CanvasRenderingContext2D, now: number, left: number, top: number, z: number, x0: number, y0: number, x1: number, y1: number) {
    const last = EDGE / SIZE
    const seen: [number, number][] = []
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) if (x >= -last && y >= -last && x < last && y < last) seen.push([x, y])
    const mid = (c: [number, number]) => Math.hypot(c[0] - (x0 + x1) / 2, c[1] - (y0 + y1) / 2)
    seen.sort((a, b) => mid(a) - mid(b))
    need(seen)

    // Paint at the size that suits the zoom, a few pieces a frame so moving stays smooth.
    const size = z < 9 ? 4 : z < 24 ? 16 : z < 64 ? 40 : 56
    const start = performance.now()
    for (const [cx, cy] of seen) {
      const key = `${cx},${cy}`, chunk = chunks.get(key)
      if (!chunk) continue
      let p = pictures.get(key)
      const stale = !p || p.size !== size || p.version !== chunk.version || p.source !== chunk
      if (stale) {
        if (performance.now() - start < 9) {
          p = { image: paint(chunk, size), size, version: chunk.version, source: chunk, used: now }
          pictures.set(key, p)
        } else map.changed = true
      }
      if (!p) continue
      p.used = now
      const px = Math.round((cx * SIZE - left) * z), py = Math.round((cy * SIZE - top) * z)
      g.drawImage(p.image, px, py, Math.round(((cx + 1) * SIZE - left) * z) - px, Math.round(((cy + 1) * SIZE - top) * z) - py)
    }
    let pixels = 0
    for (const p of pictures.values()) pixels += p.image.width ** 2
    if (pixels > 2.4e7) for (const [key, p] of [...pictures].sort((a, b) => a[1].used - b[1].used)) {
      if (p.used === now || pixels < 1.8e7) break
      pixels -= p.image.width ** 2
      p.image.width = 0
      pictures.delete(key)
    }
  }

  // ---- what players build

  const px = (n: number, from: number, z: number) => Math.round((n - from) * z)

  function concrete(g: CanvasRenderingContext2D, left: number, top: number, z: number) {
    // All the shadows first, so a pad never darkens the one it joins.
    g.fillStyle = 'rgba(20,28,22,.36)'
    for (const p of game.pads) g.fillRect(px(p.x, left, z) + z * 0.15, px(p.y, top, z) + z * 0.15, p.w * z, p.h * z)
    for (const p of game.pads) {
      const x = px(p.x, left, z), y = px(p.y, top, z), w = px(p.x + p.w, left, z) - x, h = px(p.y + p.h, top, z) - y
      if (x > canvas.width || y > canvas.height || x + w < 0 || y + h < 0) continue
      g.fillStyle = '#c9c8c2'; g.fillRect(x, y, w, h)
      g.strokeStyle = '#b1b0aa'; g.lineWidth = Math.max(1, z / 28)
      if (z > 6) {
        g.beginPath() // slab joints every 4 tiles
        for (let i = 4; i < p.w; i += 4) { const a = px(p.x + i, left, z); g.moveTo(a, y); g.lineTo(a, y + h) }
        for (let i = 4; i < p.h; i += 4) { const a = px(p.y + i, top, z); g.moveTo(x, a); g.lineTo(x + w, a) }
        g.stroke()
      }
      if (z > 6) { g.strokeStyle = 'rgba(255,255,255,.55)'; g.lineWidth = Math.max(1, z / 18); g.beginPath(); g.moveTo(x, y + h); g.lineTo(x, y); g.lineTo(x + w, y); g.stroke() }
      g.strokeStyle = 'rgba(28,35,32,.45)'; g.lineWidth = Math.max(1, z / 40); g.strokeRect(x, y, w, h)
    }
  }

  /** A measurement line with an arrow at each end. */
  function measure(g: CanvasRenderingContext2D, x: number, y: number, long: number, turn: number, text: string) {
    const u = dpr
    g.save(); g.translate(x, y); g.rotate(turn)
    g.strokeStyle = g.fillStyle = MEASURE; g.lineWidth = u
    g.beginPath(); g.moveTo(0, 0); g.lineTo(long, 0)
    for (const [a, d] of [[0, 1], [long, -1]]) { g.moveTo(a, -6 * u); g.lineTo(a, 10 * u); g.moveTo(a + d * 7 * u, -3.5 * u); g.lineTo(a, 0); g.lineTo(a + d * 7 * u, 3.5 * u) }
    g.stroke()
    g.font = `600 ${15 * u}px "Barlow Condensed", sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'
    const wide = g.measureText(text).width + 12 * u
    g.fillStyle = '#dfe3e4'; g.fillRect(long / 2 - wide / 2, -9 * u, wide, 18 * u)
    g.fillStyle = MEASURE; g.fillText(text, long / 2, u)
    g.restore()
  }

  /** The blueprint: an engineering drawing of just the pad, with its measurements. */
  function paper(g: CanvasRenderingContext2D, left: number, top: number, z: number) {
    const s = game.sheet!
    for (const p of s.pads) {
      const x = px(p.x, left, z), y = px(p.y, top, z), x2 = px(p.x + p.w, left, z), y2 = px(p.y + p.h, top, z)
      g.fillStyle = PAPER; g.fillRect(x, y, x2 - x, y2 - y)
      for (const heavy of [false, true]) {
        g.strokeStyle = heavy ? '#cfd8de' : '#e9edf0'; g.lineWidth = 1
        g.beginPath()
        for (let i = 0; i <= p.w; i++) if ((i % 4 === 0) === heavy) { const a = px(p.x + i, left, z) + 0.5; g.moveTo(a, y); g.lineTo(a, y2) }
        for (let i = 0; i <= p.h; i++) if ((i % 4 === 0) === heavy) { const a = px(p.y + i, top, z) + 0.5; g.moveTo(x, a); g.lineTo(x2, a) }
        g.stroke()
      }
      g.strokeStyle = INK; g.lineWidth = 2 * dpr; g.strokeRect(x, y, x2 - x, y2 - y)
      measure(g, x, y - 14 * dpr, x2 - x, 0, `${p.w} tiles`)
      measure(g, x - 14 * dpr, y2, y2 - y, -Math.PI / 2, `${p.h} tiles`)
    }
  }

  /** The item to show on a machine's badge. */
  const makes = (t: { kind: string; choice?: Thing['choice'] }) => !t.choice ? 0 : t.kind === 'outlet' ? t.choice.item : t.kind === 'smelter' || t.kind === 'assembler' ? recipe(t.choice.recipe)?.out[0] ?? 0 : 0

  function built(g: CanvasRenderingContext2D, now: number, left: number, top: number, z: number) {
    const right = left + canvas.width / z, bottom = top + canvas.height / z
    look(left, top, right, bottom)
    if (!things.size) return
    const sheet = game.sheet, wires = z >= 9
    const seen: Thing[] = []
    for (const t of things.values()) if (t.x + t.size > left - 1 && t.y + t.size > top - 1 && t.x < right + 1 && t.y < bottom + 1) seen.push(t)
    const fade = (t: Thing) => !sheet ? 1 : !game.layers[layer(t.kind)] ? 0.12 : padHas(sheet, t.x, t.y) ? 1 : 0.4
    const flats = seen.filter(t => isFlat(t.kind)), others = seen.filter(t => !isFlat(t.kind))
    // Belts everywhere move in step, so one clock does for all of them.
    let last = -1e9
    for (const t of flats) { const s = states.get(t.id); if (s && s.byte & 31 && s.byte >> 5 < 4 && s.at > last) last = s.at }
    const step = still.matches ? 1 : Math.min(1, (now - last) / MOVE_MS)
    if (step < 1) map.changed = true
    // Moving parts are drawn afresh each frame, so only when they're big enough to see.
    const live = !still.matches && !sheet && z >= 18 && others.length < 160
    const show = (logic: boolean) => {
      for (const t of others) if (LOGIC.includes(t.kind) === logic) {
        const byte = states.get(t.id)?.byte ?? 0
        g.globalAlpha = fade(t)
        if (live && byte && RUNS.includes(t.kind)) map.changed = true
        drawThing(g, t, byte, join(t).ports, px(t.x, left, z), px(t.y, top, z), z, !!sheet, z < 9 ? 0 : makes(t), live ? now / 1000 + t.id * 1.3 : null)
      }
    }
    if (!sheet && z >= 9) {
      const under = new Path2D()
      for (const t of flats) if (t.kind === 'belt') beltShadow(under, join(t).from, t.r, px(t.x, left, z), px(t.y, top, z), z)
      g.fillStyle = 'rgba(20,28,22,.36)'; g.fill(under)
    }
    for (const kind of ['belt', 'splitter']) for (const t of flats) if (t.kind === kind) {
      g.globalAlpha = fade(t)
      drawFlat(g, t, join(t).from, step, px(t.x, left, z), px(t.y, top, z), px(t.x + 1, left, z), px(t.y + 1, top, z), z, !!sheet)
    }
    if (z >= 7) for (const t of flats) {
      const s = states.get(t.id)
      if (!s || !(s.byte & 31)) continue
      g.globalAlpha = fade(t)
      const [x, y] = cargo(t, s, now)
      drawCargo(g, s.byte & 31, (x - left) * z, (y - top) * z, z, !!sheet)
    }
    show(false)
    g.globalAlpha = 1
    if (z >= 9) for (const id of Object.keys(game.meters)) {
      const t = things.get(+id)
      if (t && t.x > left - 1 && t.y > top - 1 && t.x < right && t.y < bottom) drawMeter(g, t.r, padOut([t.id]), px(t.x, left, z), px(t.y, top, z), z, !!sheet)
    }
    if (wires && (!sheet || game.layers.Logic)) for (const t of things.values()) for (const id of t.wires) {
      const to = things.get(id)
      if (!to || Math.max(t.x, to.x) < left || Math.min(t.x, to.x) > right || Math.max(t.y, to.y) < top || Math.min(t.y, to.y) > bottom) continue
      const on = (states.get(t.id)?.byte ?? 0) > 0
      const ax = (t.x + 0.5 - left) * z, ay = (t.y + 0.5 - top) * z, bx = (to.x + to.size / 2 - left) * z, by = (to.y + to.size / 2 - top) * z
      const sag = Math.hypot(bx - ax, by - ay) * 0.14
      const along = (w: number, c: string) => { g.strokeStyle = c; g.lineWidth = w; g.lineCap = 'round'; g.beginPath(); g.moveTo(ax, ay); g.quadraticCurveTo((ax + bx) / 2, (ay + by) / 2 + sag, bx, by); g.stroke() }
      const c = sheet ? (on ? '#1a8f4e' : '#7d8a95') : on ? '#4be08a' : '#f0785a'
      if (!sheet) { g.save(); g.translate(z * 0.1, z * 0.12); along(z * 0.1, 'rgba(20,28,22,.36)'); g.restore(); along(z * 0.13, '#1c2320') }
      along(z * 0.07, c)
      g.fillStyle = c; g.beginPath(); g.arc(bx, by, z * 0.13, 0, 7); g.fill()
    }
    show(true) // on top of the wires, so gates stay readable
    g.globalAlpha = 1
  }
  const padOut = (ids: number[]) => ids.reduce((sum, id) => sum + (game.meters[id] ?? []).reduce((n, m) => n + m[1], 0), 0)
  const layer = (kind: string) => { const g = building(kind).group; return g in game.layers ? g : 'Machines' }
  const RUNS = ['drill', 'smelter', 'assembler']

  /** Where an item is right now: half its step is on the tile it left, half on this one. */
  function cargo(t: Thing, s: State, now: number): [number, number] {
    const way = s.byte >> 5, done = way > 3 || still.matches ? 1 : Math.min(1, (now - s.at) / MOVE_MS)
    const on = (o: Thing, from: number, r: number, u: number): [number, number] => { const [x, y] = beltPoint(from, r, u); return [o.x + x / 100, o.y + y / 100] }
    const rest = (o: Thing) => o.kind === 'belt' ? on(o, join(o).from, o.r, 0.5) : [o.x + 0.5, o.y + 0.5] as [number, number]
    const between = (a: [number, number], b: [number, number], k: number): [number, number] => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
    if (done === 1) return rest(t)
    const edge: [number, number] = [t.x + 0.5 - DX[way] / 2, t.y + 0.5 - DY[way] / 2], back = cameFrom(t, way)
    if (done < 0.5) return back?.kind === 'belt' ? on(back, join(back).from, back.r, 0.5 + done) : between([edge[0] - DX[way] / 2, edge[1] - DY[way] / 2], edge, done * 2)
    return t.kind === 'belt' && join(t).from === (way + 2) % 4 ? on(t, join(t).from, t.r, done - 0.5) : between(edge, rest(t), done * 2 - 1)
  }

  // ---- drawing with a finger: belts, pads and the eraser

  /** The tiles covered so far, in order. */
  let path: [number, number][] = []
  let hover: [number, number] | null = null
  /** The tile where something was just put down: no outline there until the mouse moves on. */
  let rested = ''
  const resting = () => !!hover && hover.join() === rested
  const kind = () => typeof game.tool === 'object' ? game.tool.kind : ''
  /** Tools that drag out a box. */
  const boxes = () => game.tool === 'pad' || game.tool === 'area' || kind() === 'fence'
  /** Something is in hand, waiting to be put down. */
  const holding = () => !!kind() || (game.tool === 'stamp' && !!board.clip)
  const draws = () => game.building && (boxes() || game.tool === 'erase' || kind() === 'belt')
  const tileAt = (e: PointerEvent): [number, number] => [Math.floor(camera.x + (e.offsetX - width / 2) / camera.zoom), Math.floor(camera.y + (e.offsetY - height / 2) / camera.zoom)]

  /** Extends the path to a tile one step at a time, and backs up if you go back over it. */
  function reach([x, y]: [number, number]) {
    if (boxes()) { path = [path[0] ?? [x, y], [x, y]]; return }
    if (!path.length) { path.push([x, y]); return }
    for (let guard = 0; guard < 400; guard++) {
      const [a, b] = path[path.length - 1]
      if (a === x && b === y) return
      const across = Math.abs(x - a) >= Math.abs(y - b)
      const next: [number, number] = across ? [a + Math.sign(x - a), b] : [a, b + Math.sign(y - b)]
      const before = path[path.length - 2]
      if (before && before[0] === next[0] && before[1] === next[1]) path.pop()
      else path.push(next)
    }
  }
  const way = (a: [number, number], b: [number, number]) => b[0] > a[0] ? 0 : b[1] > a[1] ? 1 : b[0] < a[0] ? 2 : 3
  /** The belts this path makes, on from `base` if that's given. */
  function belts(base?: [number, number]) {
    const line = base ? [base, ...path] : path, end = line[line.length - 1], before = line[line.length - 2]
    const mine = (x: number, y: number) => pull?.trail.some(t => t.x === x && t.y === y)
    // Drawn up to another line, it joins that line instead of turning it.
    const joins = before && thingAt(...end)?.kind === 'belt' && !mine(...end) && thingAt(...before)?.kind !== 'belt' || (base && before && thingAt(...end)?.kind === 'belt' && !mine(...end))
    return line.map(([x, y], n) => ({ kind: 'belt', x, y, r: line[n + 1] ? way(line[n], line[n + 1]) : n ? way(line[n - 1], line[n]) : game.turn }))
      .slice(0, joins ? -1 : undefined)
      .filter(b => { const t = thingAt(b.x, b.y); return !t || t.kind === 'belt' })
  }

  // ---- pulling a belt's end: forward to go on, back to erase

  /** The line being pulled, from its end backwards, and how many of those tiles have been taken back. */
  let pull: { trail: Thing[]; cut: number } | null = null
  const ahead = (t: Thing): [number, number] => [t.x + DX[t.r], t.y + DY[t.r]]
  const isEnd = (t: Thing | undefined): t is Thing => t?.kind === 'belt' && !thingAt(...ahead(t)) && (landAt(...ahead(t))?.ground ?? 9) > 2
  const same = (a: [number, number], b: [number, number]) => a[0] === b[0] && a[1] === b[1]
  /** Belt ends that show a handle: the picked one, or all of them while the belt tool is out. */
  function ends(): Thing[] {
    if (game.building && kind() === 'belt') return [...things.values()].filter(isEnd)
    return (!game.building || game.tool === 'pick') && game.thing && isEnd(things.get(game.thing.id)) ? [things.get(game.thing.id)!] : []
  }
  function grab(at: [number, number]) {
    const end = ends().find(t => same([t.x, t.y], at)) ?? ends().find(t => same(ahead(t), at))
    if (!end) return false
    const trail = [end]
    for (let t = end; trail.length < 400;) {
      const from = join(t).from, back = thingAt(t.x + DX[from], t.y + DY[from])
      if (back?.kind !== 'belt' || back.r !== (from + 2) % 4 || trail.includes(back)) break
      trail.push(t = back)
    }
    pull = { trail, cut: 0 }
    path = same(ahead(end), at) ? [at] : []
    return true
  }
  function tug(to: [number, number]) {
    const { trail } = pull!, last = trail[trail.length - 1], from = join(last).from
    const spot = (n: number): [number, number] => n < trail.length ? [trail[n].x, trail[n].y] : [last.x + DX[from], last.y + DY[from]]
    for (let guard = 0; guard < 400; guard++) {
      // Back over the line, however fast the finger went.
      const k = trail.findIndex(t => t.x === to[0] && t.y === to[1]), p = path.findIndex(q => same(q, to))
      if (k >= 0) { pull!.cut = k; path = []; return }
      if (p >= 0) { path.length = p + 1; return }
      const cut = pull!.cut, [a, b] = path[path.length - 1] ?? spot(cut)
      if (same([a, b], to)) return
      const across = Math.abs(to[0] - a) >= Math.abs(to[1] - b)
      const next: [number, number] = across ? [a + Math.sign(to[0] - a), b] : [a, b + Math.sign(to[1] - b)]
      if (path.length) { if (same(next, path[path.length - 2] ?? spot(cut))) path.pop(); else path.push(next) }
      else if (cut < trail.length && same(next, spot(cut + 1))) pull!.cut++
      else if (cut < trail.length) path.push(next)
      else return
    }
  }
  /** What letting go now would build and take away. */
  function pulled() {
    const { trail, cut } = pull!, base = trail[cut]
    const add = base && path.length ? belts([base.x, base.y]) : []
    return { add, gone: trail.slice(0, cut).filter(t => !add.some(b => b.x === t.x && b.y === t.y)).map(t => [t.x, t.y] as [number, number]) }
  }
  function letGo() {
    const { add, gone } = pulled(), end = add[add.length - 1] ?? pull!.trail[pull!.cut]
    if (!add.length && !gone.length) return false
    erase(gone); build(add)
    if (kind() !== 'belt') { if (end) select(end.x, end.y); else unpick() }
    return true
  }
  function rectangle() {
    const [[ax, ay], [bx, by]] = path, most = game.tool === 'area' ? 512 : 64
    const w = Math.min(most, Math.abs(bx - ax) + 1), h = Math.min(most, Math.abs(by - ay) + 1)
    return { x: bx < ax ? ax - w + 1 : ax, y: by < ay ? ay - h + 1 : ay, w, h }
  }
  /** Fence goes round the edge of the box, wherever there's room. */
  function posts() {
    const b = rectangle(), list = []
    for (let n = 0; n < b.w * b.h; n++) {
      const i = n % b.w, j = Math.floor(n / b.w), x = b.x + i, y = b.y + j
      if ((!i || !j || i === b.w - 1 || j === b.h - 1) && !thingAt(x, y) && (landAt(x, y)?.ground ?? 9) > 2) list.push({ kind: 'fence', x, y, r: 0 })
    }
    return list
  }

  // ---- pulling a pad's edges to make it bigger or smaller

  interface Grip { pad: Pad; sx: number; sy: number }
  let stretch: (Grip & { to: Pad }) | null = null
  function grips(): Grip[] {
    if (game.thing || (game.building && game.tool !== 'pick')) return []
    const at = game.tile, pads = game.sheet ? game.sheet.pads : at && !game.building ? game.pads.filter(p => at.x >= p.x && at.y >= p.y && at.x < p.x + p.w && at.y < p.y + p.h) : []
    // None where another pad is joined on.
    return pads.flatMap(pad => [-1, 0, 1].flatMap(sx => [-1, 0, 1].map(sy => ({ pad, sx, sy })))).filter(({ pad: p, sx, sy }) => (sx || sy) && !padAt(p.x + (sx < 0 ? -1 : sx ? p.w : p.w >> 1), p.y + (sy < 0 ? -1 : sy ? p.h : p.h >> 1)))
  }
  /** Where a handle sits, in tiles. */
  const gripAt = ({ pad: p, sx, sy }: Grip, off: number): [number, number] => [p.x + p.w * (sx + 1) / 2 + sx * off, p.y + p.h * (sy + 1) / 2 + sy * off]
  function grabGrip(e: PointerEvent) {
    const reachable = e.pointerType === 'mouse' ? 13 : 24
    const hit = grips().find(k => { const [x, y] = gripAt(k, 14 / camera.zoom); return Math.hypot((x - camera.x) * camera.zoom + width / 2 - e.offsetX, (y - camera.y) * camera.zoom + height / 2 - e.offsetY) < reachable })
    if (hit) stretch = { ...hit, to: { ...hit.pad } }
    return !!hit
  }
  function stretchTo([x, y]: [number, number]) {
    const { pad: p, sx, sy, to } = stretch!
    const side = (s: number, at: number, from: number, long: number): [number, number] => {
      if (!s) return [from, long]
      if (s > 0) return [from, Math.max(1, Math.min(64, at - from + 1))]
      const start = Math.max(from + long - 64, Math.min(at, from + long - 1))
      return [start, from + long - start]
    }
    ;[to.x, to.w] = side(sx, x, p.x, p.w); [to.y, to.h] = side(sy, y, p.y, p.h)
  }

  function finish(more: boolean) {
    if (stretch) {
      const { pad: p, to } = stretch
      if (p.x !== to.x || p.y !== to.y || p.w !== to.w || p.h !== to.h) resizePad({ ...p }, to)
      stretch = null
      return
    }
    if (game.tool === 'area' && path.length === 2) { pickArea(rectangle(), more); path = []; return }
    if (kind() === 'fence' && path.length === 2) { build(posts()); rested = path[1].join(); path = []; return }
    if (pull) {
      letGo()
      pull = null; path = []
      return
    }
    if (game.tool === 'pad' && path.length === 2) layPad(rectangle())
    else if (game.tool === 'erase') erase(path)
    else if (kind() === 'belt') build(belts())
    path = []
  }

  /** What you're about to build. */
  function plan(g: CanvasRenderingContext2D, left: number, top: number, z: number) {
    if (pull) {
      const { add, gone } = pulled()
      g.fillStyle = 'rgba(217,66,31,.6)'
      for (const [x, y] of gone) g.fillRect(px(x, left, z), px(y, top, z), z, z)
      ghosts(g, add, left, top, z, 0.8)
      return
    }
    if (stretch) return sized(g, stretch.to, left, top, z)
    for (const k of grips()) {
      const [x, y] = gripAt(k, 14 * dpr / z), s = 6 * dpr
      g.fillStyle = '#fff'; g.strokeStyle = '#1c5fa8'; g.lineWidth = 2.5 * dpr
      g.beginPath(); g.roundRect((x - left) * z - s, (y - top) * z - s, 2 * s, 2 * s, 2 * dpr); g.fill(); g.stroke()
    }
    if (game.building && (game.tool === 'area' || game.tool === 'stamp')) group(g, left, top, z)
    if (!path.length && z >= 9) for (const t of ends()) {
      const [x, y] = ahead(t)
      if (x < left - 1 || y < top - 1 || x > left + canvas.width / z || y > top + canvas.height / z) continue
      ghosts(g, [{ kind: 'belt', x, y, r: t.r }], left, top, z, 0.5)
      placedArrow(g, px(x, left, z) + z / 2, px(y, top, z) + z / 2, t.r, Math.max(z * 0.3, 9 * dpr))
    }
    if (!game.building) return
    if (path.length && game.tool === 'pad') sized(g, rectangle(), left, top, z)
    else if (path.length && game.tool === 'area') {
      const b = rectangle()
      g.fillStyle = 'rgba(28,95,168,.16)'; g.fillRect(px(b.x, left, z), px(b.y, top, z), b.w * z, b.h * z)
      g.setLineDash([8 * dpr, 6 * dpr]); g.strokeStyle = '#1c5fa8'; g.lineWidth = 2 * dpr; g.strokeRect(px(b.x, left, z), px(b.y, top, z), b.w * z, b.h * z); g.setLineDash([])
    } else if (path.length && kind() === 'fence') {
      const list = posts(), has = new Set(list.map(p => `${p.x},${p.y}`)), near = (x: number, y: number) => has.has(`${x},${y}`) || thingAt(x, y)?.kind === 'fence'
      g.globalAlpha = 0.75
      for (const p of list) drawThing(g, { ...p, size: 1 }, 0, [0, 1, 2, 3].filter(s => near(p.x + DX[s], p.y + DY[s])).map(side => ({ side, at: 0, out: false })), px(p.x, left, z), px(p.y, top, z), z, !!game.sheet, 0, null)
      g.globalAlpha = 1
    }
    else if (path.length && game.tool === 'erase') {
      g.fillStyle = 'rgba(217,66,31,.55)'
      for (const [x, y] of path) g.fillRect(px(x, left, z), px(y, top, z), z, z)
    } else if (path.length) {
      ghosts(g, belts(), left, top, z, 0.75)
    } else if (hover && kind() && !resting()) {
      const [x, y] = corner(hover)
      g.globalAlpha = 0.7
      const t = { kind: kind(), r: game.turn, size: building(kind()).size }
      if (isFlat(t.kind)) drawFlat(g, t, (t.r + 2) % 4, 0, px(x, left, z), px(y, top, z), px(x + 1, left, z), px(y + 1, top, z), z, !!game.sheet)
      else drawThing(g, t, 0, portsOf(t.kind, t.r, t.size), px(x, left, z), px(y, top, z), z, !!game.sheet, 0, null)
      g.globalAlpha = 1
      frame(g, t, x, y, left, top, z)
    }
    const from = things.get(game.wireFrom)
    if (from) { g.strokeStyle = '#1a8f4e'; g.lineWidth = 3 * dpr; g.strokeRect(px(from.x, left, z), px(from.y, top, z), z, z) }
  }
  /** A pad being laid or resized, with its size. */
  function sized(g: CanvasRenderingContext2D, p: Pad, left: number, top: number, z: number) {
    const x = px(p.x, left, z), y = px(p.y, top, z)
    g.fillStyle = 'rgba(255,255,255,.45)'; g.fillRect(x, y, p.w * z, p.h * z)
    g.strokeStyle = '#17242c'; g.lineWidth = 2 * dpr; g.strokeRect(x, y, p.w * z, p.h * z)
    const label = `${p.w} × ${p.h}`
    g.font = `600 ${20 * dpr}px "Barlow Condensed", sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'
    const cx = x + p.w * z / 2, cy = Math.max(90 * dpr, y - 20 * dpr), wide = g.measureText(label).width + 18 * dpr
    g.fillStyle = '#1d2620'; g.fillRect(cx - wide / 2, cy - 15 * dpr, wide, 30 * dpr)
    g.fillStyle = '#fff'; g.fillText(label, cx, cy + dpr)
  }
  /** Which parts of the group in hand don't fit here. Worked out again only when it moves. */
  let checked = { key: '', bad: new Set<number>(), pads: new Set<number>() }
  function check(x: number, y: number) {
    const c = board.clip!, key = `${x},${y},${board.version},${things.size},${game.pads.length}`
    if (checked.key === key) return checked
    const ids = new Set(c.moving ? c.things.map(t => t.id) : []), gone = c.moving ? c.pads.map(p => p.from) : []
    const stay = game.pads.filter(p => !gone.some(f => f[0] === p.x && f[1] === p.y)), inside = (p: Pad, tx: number, ty: number) => tx >= p.x && ty >= p.y && tx < p.x + p.w && ty < p.y + p.h
    const old = (tx: number, ty: number) => stay.some(p => inside(p, tx, ty)), onPad = (tx: number, ty: number) => old(tx, ty) || c.pads.some(p => inside(p, tx - x, ty - y))
    checked = { key, bad: new Set(c.things.flatMap((t, n) => fits(t.kind, t.x + x, t.y + y, { ids, onPad }).ok ? [] : [n])), pads: new Set() }
    c.pads.forEach((p, n) => { for (let k = 0; k < p.w * p.h; k++) { const tx = x + p.x + k % p.w, ty = y + p.y + Math.floor(k / p.w), l = landAt(tx, ty); if (old(tx, ty) || (l && (l.ground <= 2 || l.deposit > 1))) { checked.pads.add(n); break } } })
    return checked
  }
  /** What's highlighted, or the group in hand. */
  function group(g: CanvasRenderingContext2D, left: number, top: number, z: number) {
    const c = game.tool === 'stamp' ? board.clip : null
    if (!c || c.moving) {
      const mark = (x: number, y: number, w: number, h: number) => { g.fillStyle = 'rgba(40,120,220,.28)'; g.fillRect(px(x, left, z), px(y, top, z), w * z, h * z); g.strokeStyle = '#1c5fa8'; g.lineWidth = 2 * dpr; g.strokeRect(px(x, left, z), px(y, top, z), w * z, h * z) }
      for (const p of game.picked.pads) mark(p.x, p.y, p.w, p.h)
      for (const id of game.picked.ids) { const t = things.get(id); if (t) mark(t.x, t.y, t.size, t.size) }
    }
    if (!c || !hover || resting()) return
    const [x, y] = corner(hover), { bad, pads } = check(x, y), ok = !bad.size && !pads.size
    c.pads.forEach((p, n) => { g.fillStyle = pads.has(n) ? 'rgba(217,66,31,.45)' : 'rgba(225,224,218,.7)'; g.fillRect(px(p.x + x, left, z), px(p.y + y, top, z), p.w * z, p.h * z); g.strokeStyle = '#17242c'; g.lineWidth = dpr; g.strokeRect(px(p.x + x, left, z), px(p.y + y, top, z), p.w * z, p.h * z) })
    c.things.forEach((t, n) => {
      const ax = px(t.x + x, left, z), ay = px(t.y + y, top, z)
      g.globalAlpha = 0.7
      if (isFlat(t.kind)) drawFlat(g, t, (t.r + 2) % 4, 0, ax, ay, px(t.x + x + 1, left, z), px(t.y + y + 1, top, z), z, !!game.sheet)
      else drawThing(g, t, 0, portsOf(t.kind, t.r, t.size), ax, ay, z, !!game.sheet, z < 9 ? 0 : makes(t), null)
      g.globalAlpha = 1
      if (bad.has(n)) { g.fillStyle = 'rgba(217,66,31,.5)'; g.fillRect(ax, ay, t.size * z, t.size * z) }
    })
    g.strokeStyle = '#fff'; g.lineWidth = 5 * dpr; g.strokeRect(px(x, left, z), px(y, top, z), c.w * z, c.h * z)
    g.strokeStyle = ok ? '#1a8f4e' : '#d9421f'; g.lineWidth = 2.5 * dpr; g.strokeRect(px(x, left, z), px(y, top, z), c.w * z, c.h * z)
  }
  function ghosts(g: CanvasRenderingContext2D, list: { kind: string; x: number; y: number; r: number }[], left: number, top: number, z: number, alpha: number) {
    g.globalAlpha = alpha
    let r = -1
    for (const b of list) { drawFlat(g, b, r < 0 ? (b.r + 2) % 4 : (r + 2) % 4, 0, px(b.x, left, z), px(b.y, top, z), px(b.x + 1, left, z), px(b.y + 1, top, z), z, !!game.sheet); r = b.r }
    g.globalAlpha = 1
  }
  function placedArrow(g: CanvasRenderingContext2D, x: number, y: number, r: number, s: number, color = '#17242c') {
    g.save(); g.translate(x, y); g.rotate(r * Math.PI / 2)
    g.fillStyle = color; g.strokeStyle = '#fff'; g.lineWidth = Math.max(1.5 * dpr, s * 0.14)
    g.beginPath(); g.arc(0, 0, s, 0, 7); g.fill(); g.stroke()
    g.lineCap = g.lineJoin = 'round'; g.lineWidth = s * 0.24
    g.beginPath(); g.moveTo(-s * 0.42, 0); g.lineTo(s * 0.42, 0); g.moveTo(s * 0.06, -s * 0.38); g.lineTo(s * 0.45, 0); g.lineTo(s * 0.06, s * 0.38); g.stroke()
    g.restore()
  }
  /** The outline round something about to be placed: whether it fits, and which way items go in and out. */
  function frame(g: CanvasRenderingContext2D, t: { kind: string; r: number; size: number }, x: number, y: number, left: number, top: number, z: number) {
    const { ok, digs, share } = fits(t.kind, x, y), c = ok ? '#1a8f4e' : '#d9421f'
    const ax = px(x, left, z), ay = px(y, top, z), w = t.size * z
    g.fillStyle = ok ? 'rgba(75,224,138,.16)' : 'rgba(217,66,31,.3)'; g.fillRect(ax, ay, w, w)
    g.strokeStyle = '#fff'; g.lineWidth = 5 * dpr; g.strokeRect(ax, ay, w, w)
    g.strokeStyle = c; g.lineWidth = 2.5 * dpr; g.strokeRect(ax, ay, w, w)
    const ports = portsOf(t.kind, t.r, t.size), s = Math.max(z * 0.3, 8 * dpr)
    if (isFlat(t.kind) || t.kind === 'sensor') ports.push({ side: t.r, at: 0, out: true })
    for (const p of ports) {
      const along = (p.at + 0.5) * z, off = s * 1.25
      const cx = ax + [w + off, along, -off, along][p.side], cy = ay + [along, w + off, along, -off][p.side]
      placedArrow(g, cx, cy, p.out ? p.side : (p.side + 2) % 4, s, p.out ? '#b9661a' : '#1c5fa8')
    }
    if (t.kind !== 'drill') return
    const label = share ? `${item(digs).name} · ${Math.round(share * 100)}% speed` : 'Needs ore or sand'
    g.font = `600 ${18 * dpr}px "Barlow Condensed", sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'
    const wide = g.measureText(label).width + 18 * dpr, cx = ax + w / 2, cy = ay - s * 2.6 - 16 * dpr
    g.fillStyle = '#1d2620'; g.fillRect(cx - wide / 2, cy - 14 * dpr, wide, 28 * dpr)
    g.fillStyle = '#fff'; g.fillText(label, cx, cy + dpr)
  }
  /** Bigger things are centred on the finger. */
  const corner = ([x, y]: [number, number]): [number, number] => { if (game.tool === 'stamp') return [x - ((board.clip?.w ?? 1) >> 1), y - ((board.clip?.h ?? 1) >> 1)]; const m = (building(kind()).size - 1) >> 1; return [x - m, y - m] }

  function tap(at: [number, number], mouse: boolean) {
    if (!game.building || game.tool === 'pick') {
      if (game.sheet || game.building ? !thingAt(...at) : !worthPicking(...at)) return unpick()
      return select(...at)
    }
    if (game.tool === 'wire') return wire(thingAt(...at))
    if (!holding()) return
    if (mouse) { hover = at; return place() }
    // By touch, a tap puts the outline down. Tapping it again turns it, and Place builds it.
    const [x, y] = hover ? corner(hover) : [0, 0], [w, h] = kind() ? [building(kind()).size, building(kind()).size] : [board.clip!.w, board.clip!.h]
    if (hover && game.aimed && at[0] >= x && at[1] >= y && at[0] < x + w && at[1] < y + h) return turn()
    hover = at
    game.aimed = true
  }
  export function turn(by = 1) { rested = ''; if (game.tool === 'stamp') turnClip(by); else game.turn = (game.turn + by + 4) % 4; map.changed = true }
  /** Builds what's outlined, where it's outlined. */
  export function place() {
    if (!hover || !holding() || game.far) return
    if (game.tool === 'stamp') { const at = corner(hover), c = check(...at); if (!c.bad.size && !c.pads.size) { rested = hover.join(); stamp(...at) } else { note('Something in the group doesn\'t fit there.'); return }; if (game.aimed) { game.aimed = false; hover = null }; map.changed = true; return }
    if (typeof game.tool !== 'object') return
    const [x, y] = corner(hover), { kind, choice } = game.tool
    if (kind === 'tank' && fits(kind, x, y).ok) { game.tool = 'pick'; if (!game.sheet) game.building = false }
    rested = hover.join()
    build([{ kind, x, y, r: game.turn, choice: choice && $state.snapshot(choice) as typeof choice }])
    if (game.aimed) { game.aimed = false; hover = null }
    map.changed = true
  }
  /** Turns the outline, or else the thing that's picked or under the mouse. */
  export function turnHere(by: number) {
    if (holding()) return turn(by)
    const t = game.thing ?? (hover && thingAt(...hover))
    if (t && !(SIGNALS.includes(t.kind) && t.kind !== 'sensor')) for (let n = by < 0 ? 3 : 1; n--;) turnThing(t.id)
  }
  /** Picks up the same kind of thing, set the same way, as the one under the mouse. */
  export function copy() {
    const t = (hover && thingAt(...hover)) || game.thing
    if (!t || t.kind === 'tank') return
    unpick()
    game.building = true; game.turn = t.r; game.tab = building(t.kind).group
    game.tool = { kind: t.kind, choice: $state.snapshot(t.choice) as typeof t.choice }
  }

  function picked(g: CanvasRenderingContext2D, left: number, top: number, z: number) {
    const t = game.tile
    if (t) {
      const o = game.thing ?? { x: t.x, y: t.y, size: 1 }
      const s = Math.max(z * o.size, 10 * dpr), x = (o.x + o.size / 2 - left) * z - s / 2, y = (o.y + o.size / 2 - top) * z - s / 2, c = Math.min(s * 0.3, z * 0.5)
      for (const [w, color] of [[5, '#14202a'], [2.5, '#fff']] as const) {
        g.strokeStyle = color; g.lineWidth = w * dpr; g.lineCap = 'round'
        g.beginPath()
        for (const [a, b] of [[0, 0], [1, 0], [0, 1], [1, 1]]) {
          const ax = x + a * s, ay = y + b * s, u = a ? -c : c, v = b ? -c : c
          g.moveTo(ax + u, ay); g.lineTo(ax, ay); g.lineTo(ax, ay + v)
        }
        g.stroke()
      }
    }
  }

  let back = { x: 0, y: 0, zoom: 10 }
  /** Shows the whole world, or goes back to where you were. */
  export function toggleFar() {
    if (game.far) camera.goto = back
    else {
      back = { x: camera.x, y: camera.y, zoom: camera.zoom }
      unpick()
      camera.goto = { x: 0, y: TOOLBAR / 2 / min(), zoom: min() }
    }
    map.changed = true
  }

  // ---- fingers, mouse and keys
  const fingers = new Map<number, { x: number; y: number }>()
  let moved = 0, drawing = false

  function zoomAt(x: number, y: number, by: number) {
    const next = Math.max(min(), Math.min(MAX, camera.zoom * by))
    const dx = x - width / 2, dy = y - height / 2
    camera.x += dx / camera.zoom - dx / next
    camera.y += dy / camera.zoom - dy / next
    camera.zoom = next
    camera.goto = null
    map.changed = true
  }
  function down(e: PointerEvent) {
    const mouse = e.pointerType === 'mouse'
    if (mouse) hover = tileAt(e)
    if (mouse && (e.button === 2 || (e.button === 0 && e.ctrlKey))) { if (holding()) turn(); return }
    if (mouse && e.button > 1) return
    canvas.setPointerCapture(e.pointerId)
    canvas.focus({ preventScroll: true })
    if (!fingers.size) moved = 0
    fingers.set(e.pointerId, { x: e.offsetX, y: e.offsetY })
    camera.goto = null
    // One finger draws; a second means they want to move the map instead.
    path = []; pull = null; stretch = null
    if (fingers.size === 1 && e.button === 0 && !game.far && (grabGrip(e) || grab(tileAt(e)))) { drawing = true; map.changed = true }
    else if (draws() && fingers.size === 1 && e.button === 0 && !game.far) { drawing = true; reach(tileAt(e)); map.changed = true }
    else drawing = false
  }
  function move(e: PointerEvent) {
    const was = fingers.get(e.pointerId)
    if (!was) {
      if (e.pointerType === 'mouse') {
        hover = tileAt(e)
        // In a frame, keys only arrive once the game has the page's attention.
        if (game.building) { map.changed = true; if (!document.hasFocus()) { window.focus(); canvas.focus({ preventScroll: true }) } }
      }
      return
    }
    if (e.pointerType === 'mouse') hover = tileAt(e)
    if (drawing) { if (stretch) stretchTo(tileAt(e)); else if (pull) tug(tileAt(e)); else reach(tileAt(e)); fingers.set(e.pointerId, { x: e.offsetX, y: e.offsetY }); map.changed = true; return }
    const at = { x: e.offsetX, y: e.offsetY }
    const other = [...fingers].find(([id]) => id !== e.pointerId)?.[1]
    const share = other ? 0.5 : 1
    camera.x -= (at.x - was.x) * share / camera.zoom
    camera.y -= (at.y - was.y) * share / camera.zoom
    moved += Math.hypot(at.x - was.x, at.y - was.y)
    if (other) {
      moved += 20
      const before = Math.hypot(was.x - other.x, was.y - other.y), after = Math.hypot(at.x - other.x, at.y - other.y)
      if (before > 10) zoomAt((at.x + other.x) / 2, (at.y + other.y) / 2, after / before)
    }
    fingers.set(e.pointerId, at)
    map.changed = true
  }
  function up(e: PointerEvent) {
    const had = fingers.delete(e.pointerId)
    if (drawing) {
      drawing = false
      if (e.type === 'pointercancel') { path = []; pull = null; stretch = null } else finish(e.shiftKey)
      map.changed = true
      return
    }
    if (!had || fingers.size || moved > 9 || e.type === 'pointercancel') return
    const [x, y] = tileAt(e)
    if (Math.max(Math.abs(x), Math.abs(y)) >= EDGE) return
    if (game.far) goTo(x, y) // from up here a tap means "take me there"
    else tap([x, y], e.pointerType === 'mouse')
  }
  function wheel(e: WheelEvent) {
    e.preventDefault()
    zoomAt(e.offsetX, e.offsetY, Math.exp(-Math.max(-60, Math.min(60, e.deltaY)) * 0.004))
  }
  /** Moves or zooms for a key, and says whether it did. */
  export function nudge(name: string) {
    const step = 70 / camera.zoom
    const go = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step], a: [-step, 0], d: [step, 0], w: [0, -step], s: [0, step] }[name]
    if (go) { camera.x += go[0]; camera.y += go[1]; camera.goto = null; map.changed = true }
    else if (name === '+' || name === '=') zoomAt(width / 2, height / 2, 1.25)
    else if (name === '-') zoomAt(width / 2, height / 2, 0.8)
    else if (name === 'Enter') { if (holding()) place(); else select(Math.floor(camera.x), Math.floor(camera.y)) }
    else return false
    return true
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<canvas bind:this={canvas} tabindex="0" role="application"
  aria-label="World map. Arrow keys move, plus and minus zoom, Enter picks the middle tile."
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onpointerleave={e => { if (e.pointerType === 'mouse') { hover = null; map.changed = true } }} oncontextmenu={e => e.preventDefault()} onwheel={wheel}></canvas>

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; cursor: grab; outline: none; }
  canvas:active { cursor: grabbing; }
</style>
