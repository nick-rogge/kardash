<!-- The build squares along the bottom, on the map and in a blueprint. -->
<script lang="ts">
  import Icon from './Icon.svelte'
  import { SIGNALS } from './things'
  import { TABS, building, creative, game, item, stopBuilding, things, type Tool } from './game.svelte'
  let { place }: { place: () => void } = $props()

  const touch = matchMedia('(pointer: coarse)').matches
  const GLYPHS: Record<string, string> = {
    Extraction: 'M12 3v11M8 6h8M9 10h6M9 14h6l-3 7z',
    Production: 'M3 20V10l6 4v-4l6 4V5h5v15zM7 17h2M12 17h2',
    Logistics: 'M3 8h13M12 4l4 4-4 4M21 16H8M12 12l-4 4 4 4',
    Power: 'M13 3L5 14h6l-1 7 8-11h-6z',
    Logic: 'M8 5h4a7 7 0 0 1 0 14H8zM3 9h5M3 15h5M19 12h3',
    General: 'M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8',
    Pick: 'M6 3l12 9-5.500 1 3 6-2.500 1.200-3-6L6 18z',
    Wire: 'M4 18c0-9 16-3 16-12M4 18v3M20 6V3',
    Erase: 'M9 19l-5-5L14 4l6 6-9 9zM8 10l6 6M7 21h13',
    Turn: 'M19 12a7 7 0 1 1-2-5M17 3v4h-4',
    Place: 'M5 12.500l5 5L20 7',
    Done: 'M6 6l12 12M18 6L6 18',
  }
  const list = $derived(game.rules!.buildings.filter(b => b.group === game.tab && !(game.sheet && b.kind === 'drill') && !(b.kind === 'tank' && game.hasTank)))
  const kind = $derived(typeof game.tool === 'object' ? game.tool.kind : '')
  const open = (era: number) => creative() || era <= game.rules!.era
  const cost = (c: Record<number, number>) => Object.entries(c).map(([id, n]) => `${n} ${item(+id).name.toLowerCase()}`).join(', ')
  const turns = $derived(!!kind && (!SIGNALS.includes(kind) || kind === 'sensor'))
  const help = $derived.by(() => {
    if (game.tool === 'pick') return 'Pick something to build, or tap something to change it.'
    if (game.tool === 'erase') return 'Drag over things to remove them.'
    if (game.tool === 'wire') return game.wireFrom ? `From the ${building(things.get(game.wireFrom)!.kind).name.toLowerCase()}: now tap where it goes.` : 'Tap a switch, sensor or gate, then what it should control.'
    if (game.tool === 'pad') return 'Drag out a rectangle.'
    if (kind === 'belt') return touch ? 'Drag to draw. Pull an end to go on, or drag it back to erase.' : 'Drag to draw. Pull an end to go on, or drag it back to erase. Click to turn, right click to place one.'
    const b = building(kind), how = touch ? game.aimed ? 'Tap the outline to turn it, then Place.' : 'Tap where it should go.' : `Right click to place${turns ? ', left click to turn' : ''}.`
    return `${how} ${b.about}${creative() ? '' : Object.keys(b.cost).length ? ` Costs ${cost(b.cost)}.` : ' Free.'}`
  })
  function use(t: Tool) { game.tool = t; game.wireFrom = 0 }
</script>

{#snippet face(name: string, key = '')}
  <svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d={GLYPHS[name]} /></svg>
  <span>{name}</span>{#if key}<kbd aria-hidden="true">{key}</kbd>{/if}
{/snippet}

<div class="tools">
  <p class="help" role="status">{help}</p>
  <div class="row">
    <button class="sq" aria-pressed={game.tool === 'pick'} onclick={() => use('pick')}>{@render face('Pick')}</button>
    <button class="sq" aria-pressed={game.tool === 'wire'} onclick={() => use('wire')}>{@render face('Wire', 'V')}</button>
    <button class="sq" aria-pressed={game.tool === 'erase'} onclick={() => use('erase')}>{@render face('Erase', 'X')}</button>
    <button class="sq" disabled={!turns} onclick={() => (game.turn = (game.turn + 1) % 4)} aria-label="Turn. Facing {['right', 'down', 'left', 'up'][game.turn]}">{@render face('Turn', 'R')}</button>
    {#if game.aimed}<button class="sq yes" onclick={place}>{@render face('Place')}</button>
    {:else if !game.sheet}<button class="sq" onclick={stopBuilding}>{@render face('Done')}</button>{/if}
  </div>
  <div class="row items">
    {#if game.tab === 'General' && !game.sheet}
      <button class="sq" aria-pressed={game.tool === 'pad'} disabled={!open(game.rules!.blueprint.era)} onclick={() => use('pad')}><Icon id={16} size={40} /><span>Concrete pad</span></button>
    {/if}
    {#each list as b (b.kind)}
      <button class="sq" aria-pressed={kind === b.kind} disabled={!open(b.era)} onclick={() => use({ kind: b.kind })}><Icon kind={b.kind} tiles={b.size} size={40} /><span>{b.name}</span>{#if b.kind === 'belt'}<kbd aria-hidden="true">C</kbd>{/if}</button>
    {/each}
    {#if game.tab === 'Power'}<p class="none">Generators and wires come in the next update.</p>
    {:else if game.tab === 'Extraction' && game.sheet}<p class="none">Drills go on the map, straight on ore or sand.</p>{/if}
  </div>
  <div class="row" role="tablist" aria-label="Kinds of things to build">
    {#each TABS as t, n}<button class="sq" role="tab" aria-selected={game.tab === t} onclick={() => (game.tab = t)}>{@render face(t, `${n + 1}`)}</button>{/each}
  </div>
</div>
