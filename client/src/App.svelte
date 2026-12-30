<script lang="ts">
  import { isPreview } from '$link'
  import Icon from './Icon.svelte'
  import Map from './Map.svelte'
  import ThingCard from './ThingCard.svelte'
  import Tools from './Tools.svelte'
  import Window from './Window.svelte'
  import { anyPicked, board, closeSheet, demolish, dropPicked, erase, lift, things, creative, example, find, game, gather, item, leaveWorld, liftPad, newWorld, openSheet, openWorld, padHas, sheets, startBuilding, stopBuilding, TABS, unpick } from './game.svelte'

  const GROUND = ['Deep sea', 'Shallow sea', 'Fresh water', 'Sand', 'Grassland', 'Dry earth', 'Rock', 'Snow']
  let seed = $state(''), mode = $state('creative')
  let map: Map | undefined = $state()
  let holding: ReturnType<typeof setInterval> | undefined

  const era = $derived(game.rules?.eras[game.rules.era])
  const tile = $derived(game.tile && game.tile.ground >= 0 ? game.tile : null)
  const found = $derived(tile?.item ? item(tile.item) : null)
  const pad = $derived(tile?.pad ? sheets().find(s => padHas(s, tile.x, tile.y)) : undefined)
  const locked = $derived(!!game.rules && !creative() && game.rules.era < game.rules.blueprint.era)
  const groups = $derived(['Raw', 'Materials', 'Parts'].map(name => ({ name, items: game.rules?.items.filter(i => i.group === name && (creative() || i.era <= game.rules!.era || game.tanks[i.id])) ?? [] })).filter(g => g.items.length))
  const wild = $derived(game.rules?.items.filter(i => i.group === 'Raw') ?? [])

  function hold() { stop(); gather(); holding = setInterval(gather, 210) }
  function stop() { clearInterval(holding); holding = undefined }
  function make(e: SubmitEvent) { e.preventDefault(); newWorld(seed, mode); seed = '' }
  function blueprint() {
    const all = sheets()
    if (!locked && all.length === 1) openSheet(all[0]); else game.window = 'blueprint'
  }
  /** Everything leaving a pad, added up by item. */
  const leaving = $derived.by(() => {
    const sum = new globalThis.Map<number, number>()
    if (pad) for (const [id, list] of Object.entries(game.meters)) { const t = things.get(+id); if (t && padHas(pad, t.x, t.y)) for (const [i, n] of list) sum.set(i, (sum.get(i) ?? 0) + n) }
    return [...sum]
  })
  /** The key pressed, even where a typing helper or another alphabet hides the letter. */
  function pressed(e: KeyboardEvent) {
    if (/^[!-~]$/.test(e.key)) return e.key.toLowerCase()
    if (e.key.length > 1 && !['Process', 'Unidentified', 'Dead'].includes(e.key)) return e.key
    return e.code.replace(/^(Key|Digit|Numpad)(?=.$)/, '').toLowerCase().replace('escape', 'Escape')
  }
  /** A setting that was just changed shouldn't go on catching keys. */
  function settled(e: Event) { if (e.target instanceof HTMLSelectElement || (e.target instanceof HTMLInputElement && e.target.type === 'number')) e.target.blur() }
  function keys(e: KeyboardEvent) {
    if (!game.world || game.window || e.target instanceof HTMLInputElement || (e.target instanceof HTMLSelectElement && e.key !== 'Escape') || e.altKey) return
    const key = pressed(e)
    if (e.ctrlKey || e.metaKey) {
      if (key === 'c' && game.tool === 'area' && anyPicked()) { lift(false); e.preventDefault() }
      if (key === 'v' && board.clip) { game.building = true; game.tool = 'stamp'; e.preventDefault() }
      return
    }
    // Buttons keep Enter and Space for themselves.
    if (e.key === 'Enter' && e.target instanceof HTMLButtonElement) return
    if (map?.nudge(key)) return e.preventDefault()
    if (game.far && key !== 'm' && key !== 'Escape') return
    const tab = TABS[+key - 1]
    if (tab) { if (!game.building) startBuilding(); game.tab = tab }
    if (key === 'c') { startBuilding({ kind: 'belt' }); game.tab = 'Logistics' }
    if (key === 'v') { startBuilding('wire'); game.tab = 'Logic' }
    if (key === 'h') startBuilding('area')
    if (key === 'Delete' || key === 'Backspace') { if (game.tool === 'area') demolish(); else if (game.thing) erase([[game.thing.x, game.thing.y]]) }
    if (key === 'x') startBuilding('erase')
    if (key === 'q') map?.copy()
    if (key === 'g') gather()
    if (key === 'i') game.window = 'storage'
    if (key === 'r') map?.turnHere(e.shiftKey ? -1 : 1)
    if (key === 'b' && !game.building) startBuilding()
    if (key === 'm' && !game.sheet) map?.toggleFar()
    if (key === 'Escape') { if (game.tool !== 'pick') { game.tool = 'pick'; game.wireFrom = 0; dropPicked() } else if (game.tile) unpick(); else if (game.sheet) closeSheet(); else stopBuilding() }
  }
</script>

{#snippet glyph(path: string)}
  <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d={path} /></svg>
{/snippet}

<svelte:window onkeydown={keys} onchange={settled} onblur={stop} onpointerup={stop} />

{#if !game.rules}
  <main class="menu"><p role="status">Connecting to the server…</p></main>
{:else if !game.world}
  <main class="menu">
    <div class="sheet">
      <h1>{era?.name}</h1>
      <p>{era?.goal}.</p>
      <form onsubmit={make}>
        <label for="seed">Seed</label>
        <input id="seed" bind:value={seed} maxlength="40" placeholder="Any word or number" autocomplete="off" />
        <fieldset>
          <legend>Mode</legend>
          <label><input type="radio" bind:group={mode} value="creative" /><span><b>Creative</b>Everything unlocked, endless storage</span></label>
          <label><input type="radio" bind:group={mode} value="story" /><span><b>Story</b>Gather by hand. Just the first steps so far</span></label>
        </fieldset>
        <button class="go">Create world</button>
        <small>The same seed always makes the same world. Leave it empty for a surprise.</small>
      </form>
      {#if game.worlds.length}
        <h2>Your worlds</h2>
        <ul>
          {#each game.worlds as w (w.code)}
            <li><button onclick={() => openWorld(w.code)}><b>{w.seed}</b><span>{w.mode === 'creative' ? 'Creative' : 'Story'}</span></button></li>
          {/each}
        </ul>
      {/if}
      {#if isPreview}<small>This preview keeps worlds in this browser only.</small>{/if}
    </div>
  </main>
{:else}
  <Map bind:this={map} />
  <header>
    {#if game.sheet}
      <div class="world"><b>Blueprint</b><span>{game.sheet.x1 - game.sheet.x0} × {game.sheet.y1 - game.sheet.y0} pad</span></div>
      <button class="shut" onclick={closeSheet}>Close</button>
    {:else}
      <button class="world" onclick={leaveWorld} aria-label="Back to your worlds">
        <b>{creative() ? 'Creative' : era?.name}</b><span>Seed: {game.world.seed}</span>
      </button>
    {/if}
  </header>
  {#if game.sheet}
    <div class="layers" role="group" aria-label="Layers">
      {#each Object.keys(game.layers) as l}<button aria-pressed={game.layers[l]} onclick={() => (game.layers[l] = !game.layers[l])}>{l}</button>{/each}
    </div>
  {/if}

  {#if !game.online}<p class="note" role="status">Lost the server. Reconnecting…</p>
  {:else if game.moved}<div class="note" role="alert">This world was opened in another tab. <button onclick={() => openWorld(game.world!.code)}>Play here</button></div>
  {:else if game.note}<p class="note" role="status">{game.note}</p>
  {:else if game.finding}<p class="note" role="status">Looking for {item(game.finding).name.toLowerCase()}…</p>{/if}

  <footer>
    {#if game.far}
      <p class="hint">Tap anywhere to go there</p>
    {:else if game.thing}
      <ThingCard thing={game.thing} live={game.tile?.thing?.id === game.thing.id ? game.tile.thing : null} />
    {:else if tile && pad && !game.building}
      <section class="thing" aria-label="Concrete pad">
        <div class="head">
          <Icon id={16} size={44} />
          <div><h2>Concrete pad</h2><p>{pad.x1 - pad.x0} × {pad.y1 - pad.y0} tiles</p></div>
          <button class="small bad" onclick={() => { liftPad(tile.x, tile.y); unpick() }}>Remove</button>
        </div>
        {#if leaving.length}
          <table>
            <thead><tr><th>Leaving this pad</th><th>A minute</th></tr></thead>
            <tbody>{#each leaving as [id, n]}<tr><td>{item(id).name}</td><td>{n}</td></tr>{/each}</tbody>
          </table>
        {/if}
        <p class="tip">Drag the white handles to make it bigger or smaller.</p>
        <button class="go wide" onclick={() => openSheet(pad)}>Open blueprint</button>
      </section>
    {:else if tile && !game.building}
      <section aria-label="Picked tile">
        {#if found}<Icon id={found.id} size={44} />{/if}
        <div>
          <h2>{found?.name ?? GROUND[tile.ground]}</h2>
          <p>{#if found}{tile.left === null ? 'Never runs out' : `${tile.left.toLocaleString()} left`} · {GROUND[tile.ground]}{:else if tile.abroad}Across the sea{:else}Open ground, good for building{/if}</p>
          {#if found && !creative()}<p class="have">You have <b>{(game.tanks[found.id] ?? 0).toLocaleString()}</b> of {game.rules.tank}</p>{/if}
        </div>
        {#if tile.can}
          <button class="go" onpointerdown={hold} onpointerleave={stop} onpointercancel={stop} onclick={e => { if (e.detail === 0) gather() }} oncontextmenu={e => e.preventDefault()}>Gather</button>
        {:else if tile.abroad}
          <p class="locked">Needs a<br><b>bridge or tunnel</b></p>
        {:else if found && !creative()}
          <p class="locked">Opens in the<br><b>{game.rules.eras[found.era].name} era</b></p>
        {/if}
      </section>
    {/if}
    {#if !creative() && !game.hasTank && !game.building && !game.far}
      <button class="go first" onclick={() => { game.tab = 'General'; startBuilding({ kind: 'tank' }) }}>Place your free inventory tank</button>
    {/if}
    {#if game.building}
      <Tools place={() => map?.place()} turn={() => map?.turn()} />
    {:else}
      <nav aria-label="Main">
        <button onclick={() => (game.window = 'storage')}>{@render glyph('M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6M5 6c0 1.7 3.1 3 7 3s7-1.3 7-3-3.1-3-7-3-7 1.3-7 3zM5 12c0 1.700 3.1 3 7 3s7-1.3 7-3')}Storage</button>
        <button onclick={() => { if (!creative()) game.tab = 'General'; startBuilding() }}>{@render glyph('M14 6l4 4M4 20l9.500-9.500M12 4l8 8-2.500 2.500-8-8z')}Build</button>
        <button class={{ off: locked }} onclick={blueprint}>{@render glyph(locked ? 'M5 11h14v9H5zM8 11V7.5a4 4 0 0 1 8 0V11' : 'M4 4h16v16H4zM4 10h16M10 10v10')}Blueprint</button>
        <button onclick={() => (game.window = 'find')}>{@render glyph('M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5L20.5 20.5')}Find</button>
        <button aria-pressed={game.far} onclick={() => map?.toggleFar()}>{@render glyph('M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14')}{game.far ? 'Go back' : 'Map'}</button>
      </nav>
    {/if}
  </footer>

  {#if game.window === 'storage'}
    <Window title="Storage" close={() => (game.window = '')}>
      {#each groups as g (g.name)}
        <h3>{g.name}</h3>
        <ul class="slots tanks">
          {#each g.items as i (i.id)}
            {@const n = game.tanks[i.id] ?? 0}
            <li style="--full:{creative() ? 100 : Math.min(100, n / game.rules.tank * 100)}%;--tint:{i.color}">
              <Icon id={i.id} size={40} /><b>{creative() ? '∞' : n.toLocaleString()}</b><span>{i.name}</span></li>
          {/each}
        </ul>
      {/each}
      <p class="foot">{creative() ? 'Creative mode: storage is endless, so building is free.' : `Your inventory tank holds up to ${game.rules.tank} of each item. Building takes what it costs from here.`}</p>
    </Window>
  {:else if game.window === 'find'}
    <Window title="Find the nearest" close={() => (game.window = '')}>
      <ul class="slots">
        {#each wild as i (i.id)}
          <li><button onclick={() => find(i.id)}><Icon id={i.id} size={44} /><span>{i.name}</span></button></li>
        {/each}
      </ul>
    </Window>
  {:else if game.window === 'blueprint'}
    <Window title="Blueprint" close={() => (game.window = '')}>
      {#if locked}
        <p class="lead">Unlocks with <b>{game.rules.blueprint.needs}</b>, in the {game.rules.eras[game.rules.blueprint.era].name} era.</p>
        <p>Lay a concrete pad on the map, then open its blueprint to place machines and logistics on it. Belts and other logistics can also go straight on the ground.</p>
      {:else}
        {#if game.pads.length}
          <p>Pick a pad to open.</p>
          <ul class="list">
            {#each sheets() as s, n}
              {@const w = s.x1 - s.x0}{@const h = s.y1 - s.y0}
              <li><button onclick={() => openSheet(s)}>
                <svg viewBox="{s.x0 - 0.5} {s.y0 - 0.5} {w + 1} {h + 1}" width="56" height="44" aria-hidden="true">{#each s.pads as p}<rect x={p.x} y={p.y} width={p.w} height={p.h} fill="#fff" stroke="#22303c" stroke-width="0.4" />{/each}</svg>
                <b>Pad {n + 1}</b><span>{w} × {h}</span></button></li>
            {/each}
          </ul>
        {:else}
          <p class="lead">Lay a concrete pad first. Its blueprint is where machines go.</p>
        {/if}
        <button class="go wide" onclick={() => { startBuilding('pad'); game.tab = 'Building' }}>Lay a new pad</button>
        <button class="plain wide" onclick={() => { game.window = ''; example() }}>Build a working example</button>
      {/if}
    </Window>
  {/if}
{/if}
