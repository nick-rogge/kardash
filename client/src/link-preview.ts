// Preview only: runs the real game code (compiled for the browser) in place of
// the server. Worlds are kept in this browser.
import rules from '../../game.json'
import wasmUrl from './game.wasm?url'
import type { Link, Listener } from './link-server'
export type { Link, Listener } from './link-server'
export const isPreview = true

interface Saved { version?: number; code: string; seed: string; mode?: string; save?: any; bag?: Record<string, number>; left?: unknown }
const KEY = 'genesis-worlds'
let worlds: Saved[] = []
try { worlds = JSON.parse(localStorage.getItem(KEY) ?? '[]') } catch {}
const store = () => { try { localStorage.setItem(KEY, JSON.stringify(worlds.slice(0, 20))) } catch {} }

export function connect(on: Listener): Link {
  let run: any, world: Saved | undefined
  const list = () => worlds.map(({ code, seed, mode }) => ({ code, seed, mode: mode ?? 'story' }))
  const read = (size: number) => new Uint8Array(run.memory.buffer).slice(run.buffer(), run.buffer() + size)

  const ask = (m: object) => {
    const text = new TextEncoder().encode(JSON.stringify(m))
    const at = run.input(text.length)
    new Uint8Array(run.memory.buffer).set(text, at)
    run.ask()
    deliver()
  }
  const deliver = () => {
    for (let size; (size = run.next()); ) {
      const msg = read(size)
      if (msg[0]) on.bytes(new DataView(msg.buffer, 1))
      else on.text(JSON.parse(new TextDecoder().decode(msg.subarray(1))))
    }
  }
  const keep = () => {
    const size = world ? run.save() : 0
    if (size) { world!.save = JSON.parse(new TextDecoder().decode(read(size))); store() }
  }
  const enter = (w: Saved) => {
    keep()
    // Worlds from earlier previews had a bag instead of storage tanks.
    if (w.bag) { w.save = { storage: { tanks: w.bag } }; delete w.bag; delete w.left }
    else if (w.version !== run.version()) w.save = { storage: w.save?.storage ?? { tanks: {} } }
    w.version = run.version()
    world = w
    worlds = [w, ...worlds.filter(o => o !== w)]
    store()
    ask({ type: 'enter', ...w, save: w.save ?? {} })
  }
  const answer = (m: any) => {
    if (m.type === 'new') enter({ code: Math.random().toString(36).slice(2, 8).toUpperCase(), seed: m.seed.trim().slice(0, 40) || String(Math.floor(Math.random() * 2 ** 32)), mode: m.mode, version: run.version(), save: {} })
    else if (m.type === 'open') { const w = worlds.find(w => w.code === m.code); if (w) enter(w) }
    else if (m.type === 'leave') { keep(); world = undefined; ask(m); on.text({ type: 'worlds', worlds: list() }) }
    else if (m.type === 'chunks') for (const [cx, cy] of m.list) setTimeout(() => ask({ type: 'chunk', cx, cy }))
    else setTimeout(() => ask(m))
  }

  load().then(made => {
    run = made
    on.up()
    on.text({ type: 'hello', rules, worlds: list() })
    if (!worlds.some(w => w.mode === 'creative')) { answer({ type: 'new', seed: 'genesis', mode: 'creative' }); ask({ type: 'example' }) }
    let last = performance.now()
    setInterval(() => {
      // Browsers slow this down in the background; don't race to catch up.
      const now = performance.now()
      last = Math.max(last, now - 200)
      for (; last + 50 <= now; last += 50) run.tick()
      deliver()
    }, 25)
    setInterval(keep, 5000)
    addEventListener('pagehide', keep)
    document.addEventListener('visibilitychange', () => { if (document.hidden) keep() })
  })
  return { send: m => { if (run) answer(m) } }
}

async function load() {
  // The file is built into the page as text, so unpack it by hand.
  const raw = atob(wasmUrl.slice(wasmUrl.indexOf(',') + 1))
  const { instance } = await WebAssembly.instantiate(Uint8Array.from(raw, c => c.charCodeAt(0)))
  return instance.exports
}
