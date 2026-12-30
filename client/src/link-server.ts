// The connection to the game server. It reconnects by itself if it drops.
export interface Link { send(msg: object): void }
export interface Listener { up(): void; down(): void; text(msg: any): void; bytes(data: DataView): void }
export const isPreview = false

function token() {
  const make = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, '0')).join('')
  try {
    const kept = localStorage.getItem('player') ?? make()
    localStorage.setItem('player', kept)
    return kept
  } catch { return make() }
}

export function connect(on: Listener): Link {
  const me = token()
  let socket: WebSocket
  let tries = 0
  const open = () => {
    socket = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws`)
    socket.binaryType = 'arraybuffer'
    socket.onopen = () => { tries = 0; socket.send(JSON.stringify({ type: 'hello', token: me })); on.up() }
    socket.onmessage = e => typeof e.data === 'string' ? on.text(JSON.parse(e.data)) : on.bytes(new DataView(e.data))
    socket.onclose = () => { on.down(); setTimeout(open, Math.min(8, ++tries) * 700) }
  }
  open()
  return { send: msg => { if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify(msg)) } }
}
