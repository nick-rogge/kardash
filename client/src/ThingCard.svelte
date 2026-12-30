<!-- What a picked machine, belt or gate is doing, and its settings. -->
<script lang="ts">
  import Icon from './Icon.svelte'
  import { SIGNALS, type Thing } from './things'
  import { building, choose, erase, flick, game, item, recipe, turnThing, type Live } from './game.svelte'
  let { thing, live }: { thing: Thing; live: Live | null } = $props()

  const b = $derived(building(thing.kind))
  const low = (id: number) => item(id).name.toLowerCase()
  const solid = $derived(game.rules!.items.filter(i => !i.fluid))
  const recipes = $derived(game.rules!.recipes.filter(r => r.machine === thing.kind))
  const switches = $derived(['drill', 'smelter', 'assembler', 'buffer', 'tank', 'outlet'].includes(thing.kind))
  const leaving = $derived(game.meters[thing.id])
  const stats = $derived(live?.stats)
  const flows = $derived(!stats ? [] : ([['Input', stats.in], ['Production', stats.made], ['Output', stats.out]] as const).flatMap(([name, f]) => f ? [{ name: thing.kind === 'belt' ? 'Carrying' : name, now: f[0], most: f[1] }] : []).slice(thing.kind === 'belt' ? 1 : 0))
  const status = $derived.by(() => {
    if (!live) return ' '
    if (thing.off) return 'Turned off'
    const k = thing.kind, [out, n] = live.out
    if (k === 'belt' || k === 'splitter') return live.held ? `Carrying ${low(live.held)}` : 'Empty'
    if (k === 'buffer') return n ? `${n} of 200 ${low(out)}` : 'Empty'
    if (k === 'outlet') return thing.choice.item ? `Sending out ${low(thing.choice.item)}` : 'Pick an item'
    if (k === 'inlet') return `${live.total.toLocaleString()} items stored`
    if (k === 'tank') { const list = thing.choice.send.filter(s => s[0]); return !list.length ? 'Not sending anything out' : n ? `Sending out ${low(out)}` : `Waiting for ${list.map(s => low(s[0])).join(' or ')}` }
    if (k === 'drill') return live.ground[1] ? `${n >= 5 ? 'Full, needs somewhere to send' : 'Digging'} ${low(live.ground[0])} at ${Math.round(live.ground[1] / thing.size ** 2 * 100)}% speed · ${live.total.toLocaleString()} dug` : 'Nothing here to dig'
    if (k === 'smelter' || k === 'assembler') {
      const r = recipe(thing.choice.recipe)!
      if (live.working) return `Working · ${live.total.toLocaleString()} made`
      const short = Object.keys(r.in).map(Number).find(id => (live.stock.find(s => s[0] === id)?.[1] ?? 0) < r.in[id])
      return short ? `Waiting for ${low(short)}` : n ? 'Full, needs somewhere to send' : 'Stopped'
    }
    return live.on ? 'On' : 'Off'
  })
  const text = (parts: Record<number, number>) => Object.entries(parts).map(([id, n]) => `${n} ${low(+id)}`).join(' + ')
  const turns = $derived(['belt', 'splitter', 'buffer', 'outlet', 'drill', 'smelter', 'assembler', 'sensor', 'tank'].includes(thing.kind))
  const blend = $derived(Object.keys(recipe(thing.choice.recipe)?.in ?? {}).length > 1)
  /** The organizer shows the rows in use and one more. */
  const used = $derived((thing.choice.send ?? []).reduce((n, s, i) => s[0] ? i + 1 : n, 0))
  const all = $derived(game.rules!.recipes)
  function send(slot: number, id: number, n: number) {
    const list = [0, 1, 2, 3].map(s => [...(thing.choice.send[s] ?? [0, 0])] as [number, number])
    list[slot] = id ? [id, Math.max(1, Math.min(50, n || 1))] : [0, 0]
    choose(thing, { send: list })
  }
  function sendFor(id: number) {
    const needs = Object.entries(recipe(id)?.in ?? {})
    choose(thing, { send: [0, 1, 2, 3].map(s => needs[s] ? [+needs[s][0], needs[s][1]] : [0, 0]) })
  }
  const val = (e: Event) => +(e.currentTarget as HTMLSelectElement).value
</script>

<section class="thing" aria-label={b.name}>
  <div class="head">
    <Icon kind={thing.kind} tiles={b.size} size={44} />
    <div><h2>{b.name}</h2><p>{status}</p></div>
    {#if turns}<button class="small" onclick={() => turnThing(thing.id)}>Turn</button>{/if}
 <button class="small bad" onclick={() => erase([[thing.x, thing.y]])}>Remove</button>
  </div>
  {#if switches}<button class="flick" role="switch" aria-checked={!thing.off} onclick={() => flick(thing)}><i></i>{thing.off ? 'Off' : 'On'}{#if stats?.power}<span>Needs {stats.power} kW to run</span>{/if}</button>{/if}
  {#if flows.length}
    <table>
      <thead><tr><th>Items a minute</th><th>Now</th><th>Most</th></tr></thead>
      <tbody>{#each flows as f}<tr><td>{f.name}</td><td>{f.now}</td><td>{f.most}</td></tr>{/each}</tbody>
    </table>
  {/if}
  {#if stats && (stats.loaded.length || (stats.cap > 1 && live))}
    <table>
      <thead><tr><th>Loaded inside</th><th>Now</th><th>Most</th></tr></thead>
      <tbody>
        {#each stats.loaded as [id, n, most]}<tr><td>Input: {low(id)}</td><td>{n}</td><td>{most}</td></tr>{/each}
        {#if stats.cap > 1 && live}<tr><td>Output{live.out[1] ? `: ${low(live.out[0])}` : ''}</td><td>{live.out[1]}</td><td>{stats.cap}</td></tr>{/if}
      </tbody>
    </table>
  {/if}
  {#if leaving}
    <table>
      <thead><tr><th>Leaving the pad here</th><th>A minute</th></tr></thead>
      <tbody>{#each leaving as [id, n]}<tr><td>{item(id).name}</td><td>{n}</td></tr>{:else}<tr><td>Nothing yet</td><td>0</td></tr>{/each}</tbody>
    </table>
  {/if}
  {#if thing.kind === 'lever'}
    <button class="go wide" onclick={() => choose(thing, { n: thing.choice.n ? 0 : 1 })}>{thing.choice.n ? 'Turn off' : 'Turn on'}</button>
  {:else if recipes.length}
    <label>Makes
      <select value={thing.choice.recipe} onchange={e => choose(thing, { recipe: val(e) })}>
        {#each recipes as r (r.id)}<option value={r.id}>{item(r.out[0]).name}{r.out[1] > 1 ? ` ×${r.out[1]}` : ''} from {text(r.in)}</option>{/each}
      </select></label>
    {#if blend}<p class="tip">This needs a mixed belt. The inventory tank can send one in the right amounts.</p>{/if}
  {:else if thing.kind === 'tank'}
    <div class="send">
      {#each [0, 1, 2, 3].slice(0, 1 + used) as s}
        {@const [id, n] = thing.choice.send[s] ?? [0, 0]}
        <select aria-label="Item {s + 1} to send" value={id} onchange={e => send(s, val(e), n)}>
          <option value={0}>{s ? 'And…' : 'Pick what to send out'}</option>
          {#each solid as i (i.id)}<option value={i.id}>{i.name}</option>{/each}
        </select>
        <input type="number" aria-label="How many of item {s + 1}" min="1" max="50" disabled={!id} value={id ? n : ''} onchange={e => send(s, id, +e.currentTarget.value)} />
      {/each}
    </div>
    <label>Or send the ingredients for
      <select value={0} onchange={e => { sendFor(val(e)); e.currentTarget.value = '0' }}>
        <option value={0}>Pick something to make</option>
        {#each all as r (r.id)}<option value={r.id}>{item(r.out[0]).name}</option>{/each}
      </select></label>
    <button class="small" onclick={() => (game.window = 'storage')}>See what's inside</button>
  {:else if thing.kind === 'outlet'}
    <label>Item
      <select value={thing.choice.item} onchange={e => choose(thing, { item: val(e) })}>
        {#each solid as i (i.id)}<option value={i.id}>{i.name}</option>{/each}
      </select></label>
  {:else if thing.kind === 'splitter'}
    <div class="three">
      {#each ['Left', 'Front', 'Right'] as side, n}
        <label>{side}
          <select value={thing.choice.sides[n]} onchange={e => { const sides = [...thing.choice.sides]; sides[n] = val(e); choose(thing, { sides }) }}>
            <option value={0}>Anything</option><option value={254}>Overflow</option><option value={255}>Nothing</option>
            {#each solid as i (i.id)}<option value={i.id}>{i.name}</option>{/each}
          </select></label>
      {/each}
    </div>
  {:else if thing.kind === 'sensor'}
    <label>If it faces a buffer, on when it holds at least
      <select value={thing.choice.n} onchange={e => choose(thing, { n: val(e) })}>
        {#each [...new Set([1, 10, 20, 50, 100, 150, 200, thing.choice.n])].sort((a, b) => a - b) as n}<option value={n}>{n}</option>{/each}
      </select></label>
  {:else if thing.kind === 'clock'}
    <label>Changes every
      <select value={thing.choice.n} onchange={e => choose(thing, { n: val(e) })}>
        {#each [...new Set([2, 5, 10, 20, 40, 100, 200, thing.choice.n])].sort((a, b) => a - b) as n}<option value={n}>{n / 20} seconds</option>{/each}
      </select></label>
  {/if}
  {#if SIGNALS.includes(thing.kind) && !thing.wires.length}<p class="tip">Not wired to anything yet. Use Wire, under Logic.</p>{/if}
</section>
