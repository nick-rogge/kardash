<!-- The map: drag to move, pinch or scroll to zoom, tap a tile to pick it. -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { SIZE, paint } from './draw'
  import { INK, MEASURE, PAPER } from './kit'
  import { LOGIC, MOVE_MS, SENDS, DX, DY, beltPoint, beltShadow, drawCargo, drawFlat, drawThing, forget, isFlat, type State, type Thing } from './things'
  import { EDGE, build, building, cameFrom, camera, chunks, erase, game, goTo, join, layPad, look, map, need, padHas, recipe, select, states, thingAt, things, unpick, wire } from './game.svelte'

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

  $effect(() => { void [game.tile?.x, game.tile?.y, game.sheet, game.tool, game.turn, game.wireFrom, game.layers.Logistics, game.layers.Machines, game.layers.Logic]; path = []; map.changed = true })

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
    const fade = (t: Thing) => !sheet ? 1 : !game.layers[building(t.kind).group] ? 0.12 : padHas(sheet, t.x, t.y) ? 1 : 0.4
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
  const kind = () => typeof game.tool === 'object' ? game.tool.kind : ''
  const draws = () => game.building && (game.tool === 'pad' || game.tool === 'erase' || kind() === 'belt')
  const tileAt = (e: PointerEvent): [number, number] => [Math.floor(camera.x + (e.offsetX - width / 2) / camera.zoom), Math.floor(camera.y + (e.offsetY - height / 2) / camera.zoom)]

  /** Extends the path to a tile one step at a time, and backs up if you go back over it. */
  function reach([x, y]: [number, number]) {
    if (game.tool === 'pad') { path = [path[0] ?? [x, y], [x, y]]; return }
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
  function belts() {
    return path.map(([x, y], n) => ({ kind: 'belt', x, y, r: path[n + 1] ? way(path[n], path[n + 1]) : n ? way(path[n - 1], path[n]) : game.turn }))
      .filter(b => { const t = thingAt(b.x, b.y); return !t || t.kind === 'belt' })
  }
  function rectangle() {
    const [[ax, ay], [bx, by]] = path
    const w = Math.min(64, Math.abs(bx - ax) + 1), h = Math.min(64, Math.abs(by - ay) + 1)
    return { x: bx < ax ? ax - w + 1 : ax, y: by < ay ? ay - h + 1 : ay, w, h }
  }
  function finish() {
    if (game.tool === 'pad' && path.length === 2) layPad(rectangle())
    else if (game.tool === 'erase') erase(path)
    else if (kind() === 'belt') build(belts())
    path = []
  }

  /** What you're about to build. */
  function plan(g: CanvasRenderingContext2D, left: number, top: number, z: number) {
    if (!game.building) return
    if (path.length && game.tool === 'pad') {
      const p = rectangle(), x = px(p.x, left, z), y = px(p.y, top, z)
      g.fillStyle = 'rgba(255,255,255,.45)'; g.fillRect(x, y, p.w * z, p.h * z)
      g.strokeStyle = '#17242c'; g.lineWidth = 2 * dpr; g.strokeRect(x, y, p.w * z, p.h * z)
      const label = `${p.w} × ${p.h}`
      g.font = `600 ${20 * dpr}px "Barlow Condensed", sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'
      const cx = x + p.w * z / 2, cy = Math.max(90 * dpr, y - 20 * dpr), wide = g.measureText(label).width + 18 * dpr
      g.fillStyle = '#1d2620'; g.fillRect(cx - wide / 2, cy - 15 * dpr, wide, 30 * dpr)
      g.fillStyle = '#fff'; g.fillText(label, cx, cy + dpr)
    } else if (path.length && game.tool === 'erase') {
      g.fillStyle = 'rgba(217,66,31,.55)'
      for (const [x, y] of path) g.fillRect(px(x, left, z), px(y, top, z), z, z)
    } else if (path.length) {
      g.globalAlpha = 0.75
      let r = -1
      for (const b of belts()) { drawFlat(g, b, r < 0 ? (b.r + 2) % 4 : (r + 2) % 4, 0, px(b.x, left, z), px(b.y, top, z), px(b.x + 1, left, z), px(b.y + 1, top, z), z, !!game.sheet); r = b.r }
      g.globalAlpha = 1
    } else if (hover && kind()) {
      g.globalAlpha = 0.6
      const [x, y] = corner(hover)
      const t = { kind: kind(), r: game.turn, size: building(kind()).size }
      if (isFlat(t.kind)) drawFlat(g, t, (t.r + 2) % 4, 0, px(x, left, z), px(y, top, z), px(x + 1, left, z), px(y + 1, top, z), z, !!game.sheet)
      else drawThing(g, t, 0, SENDS.includes(t.kind) ? [{ side: t.r, at: (t.size - 1) >> 1, out: true }] : [], px(x, left, z), px(y, top, z), z, !!game.sheet, 0, null)
      g.globalAlpha = 1
    }
    const from = things.get(game.wireFrom)
    if (from) { g.strokeStyle = '#1a8f4e'; g.lineWidth = 3 * dpr; g.strokeRect(px(from.x, left, z), px(from.y, top, z), z, z) }
  }
  /** Bigger things are centred on the finger. */
  const corner = ([x, y]: [number, number]): [number, number] => { const m = (building(kind()).size - 1) >> 1; return [x - m, y - m] }

  function tap(at: [number, number]) {
    if (!game.building || game.tool === 'pick') {
      if (game.sheet && !thingAt(...at)) return unpick()
      return select(...at)
    }
    if (game.tool === 'wire') return wire(thingAt(...at))
    if (typeof game.tool === 'object') { const [x, y] = corner(at); build([{ kind: game.tool.kind, x, y, r: game.turn }]) }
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
    canvas.setPointerCapture(e.pointerId)
    if (!fingers.size) moved = 0
    fingers.set(e.pointerId, { x: e.offsetX, y: e.offsetY })
    camera.goto = null
    hover = null
    // One finger draws; a second means they want to move the map instead.
    path = []
    if (draws() && fingers.size === 1 && e.button === 0 && !game.far) { drawing = true; reach(tileAt(e)); map.changed = true }
    else drawing = false
  }
  function move(e: PointerEvent) {
    const was = fingers.get(e.pointerId)
    if (!was) {
      if (e.pointerType === 'mouse' && game.building) { hover = tileAt(e); map.changed = true }
      return
    }
    if (drawing) { reach(tileAt(e)); fingers.set(e.pointerId, { x: e.offsetX, y: e.offsetY }); map.changed = true; return }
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
      if (e.type === 'pointercancel') path = []; else finish()
      map.changed = true
      return
    }
    if (!had || fingers.size || moved > 9 || e.type === 'pointercancel') return
    const [x, y] = tileAt(e)
    if (Math.max(Math.abs(x), Math.abs(y)) >= EDGE) return
    if (game.far) goTo(x, y) // from up here a tap means "take me there"
    else tap([x, y])
  }
  function wheel(e: WheelEvent) {
    e.preventDefault()
    zoomAt(e.offsetX, e.offsetY, Math.exp(-Math.max(-60, Math.min(60, e.deltaY)) * 0.004))
  }
  function key(e: KeyboardEvent) {
    const step = 70 / camera.zoom
    const go = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key]
    if (go) { camera.x += go[0]; camera.y += go[1]; camera.goto = null; map.changed = true }
    else if (e.key === '+' || e.key === '=') zoomAt(width / 2, height / 2, 1.25)
    else if (e.key === '-') zoomAt(width / 2, height / 2, 0.8)
    else if (e.key === 'Enter') select(Math.floor(camera.x), Math.floor(camera.y))
    else return
    e.preventDefault()
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<canvas bind:this={canvas} tabindex="0" role="application"
  aria-label="World map. Arrow keys move, plus and minus zoom, Enter picks the middle tile."
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onpointerleave={() => { hover = null; map.changed = true }} onwheel={wheel} onkeydown={key}></canvas>

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; touch-action: none; cursor: grab; outline-offset: -4px; }
  canvas:active { cursor: grabbing; }
</style>
