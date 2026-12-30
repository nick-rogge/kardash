<!-- The build squares along the bottom, on the map and in a blueprint. -->
<script lang="ts">
  import Icon from './Icon.svelte'
  import { SIGNALS } from './things'
  import { TABS, anyPicked, board, clipCost, demolish, lift, building, creative, game, item, stopBuilding, things, type Tool } from './game.svelte'
  let { place, turn }: { place: () => void; turn: () => void } = $props()

  const touch = matchMedia('(pointer: coarse)').matches
  const GLYPHS: Record<string, string> = {
    Extraction: 'M12 3v11M8 6h8M9 10h6M9 14h6l-3 7z',
    Production: 'M3 20V10l6 4v-4l6 4V5h5v15zM7 17h2M12 17h2',
    Logistics: 'M3 8h13M12 4l4 4-4 4M21 16H8M12 12l-4 4 4 4',
    Power: 'M13 3L5 14h6l-1 7 8-11h-6z',
    Logic: 'M8 5h4a7 7 0 0 1 0 14H8zM3 9h5M3 15h5M19 12h3',
    Building: 'M3 21V9M21 21V9M9 21V9M15 21V9M3 12h18M3 17h18',
    Highlight: 'M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 9h6v6H9z',
    Copy: 'M8 8h12v12H8zM16 8V4H4v12h4',
    Paste: 'M8 4h8v4H8zM8 6H5v15h14V6h-3M9 14h6M12 11v6',
    Move: 'M12 3v18M3 12h18M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3',
    Delete: 'M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6M14 11v6',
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
  const turns = $derived(game.tool === 'stamp' || !!kind && kind !== 'fence' && kind !== 'inlet' && (!SIGNALS.includes(kind) || kind === 'sensor'))
  const stampCost = $derived.by(() => { void [game.hasClip, game.tool]; const c = clipCost(); return creative() || board.clip?.moving || !Object.keys(c).length ? '' : ` Costs ${cost(c)}.` })
  const help = $derived.by(() => {
    if (game.tool === 'pick') return 'Pick something to build, or tap something to change it.'
    if (game.tool === 'erase') return 'Drag over things to remove them.'
    if (game.tool === 'area') return anyPicked() ? `${touch ? '' : 'Hold Shift to add more. '}Copy, move or delete what's highlighted.` : `Drag a box, or ${touch ? 'tap' : 'click'} one thing${game.sheet ? '' : ' or a pad'}.`
    if (game.tool === 'stamp') return `${touch ? game.aimed ? 'Tap the group to turn it, then Place.' : 'Tap where it should go.' : 'Left click to put it down, right click to turn it.'}${stampCost}`
    if (game.tool === 'wire') return game.wireFrom ? `From the ${building(things.get(game.wireFrom)!.kind).name.toLowerCase()}: now tap where it goes.` : 'Tap a switch, sensor or gate, then what it should control. Logic only: machines get power lines later.'
    if (game.tool === 'pad') return 'Drag out a rectangle.'
    if (kind === 'belt') return touch ? 'Drag to draw. Pull an end to go on, or drag it back to erase.' : 'Drag to draw. Pull an end to go on, or drag it back to erase. Right click to turn.'
    if (kind === 'fence') return `Drag out a rectangle, or a straight line.${creative() ? '' : ' Costs 1 wood a post.'}`
    const b = building(kind), how = touch ? game.aimed ? 'Tap the outline to turn it, then Place.' : 'Tap where it should go.' : `Left click to place${turns ? ', right click to turn' : ''}.`
    return `${how} ${b.about}${creative() ? '' : Object.keys(b.cost).length ? ` Costs ${cost(b.cost)}.` : ' Free.'}`
  })
  function use(t: Tool) { game.tool = t; game.wireFrom = 0 }
</script>

{#snippet face(name: string, key = '')}
  <svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><path d={GLYPHS[name]} /></svg>
  <span>{name}</span>{#if key}<kbd aria-hidden="true">{key}</kbd>{/if}
{/snippet}

<div class={["tools", { slim: game.thing }]}>
  <p class="help" role="status">{help}</p>
  <div class="row">
    <button class="sq" aria-pressed={game.tool === 'pick'} onclick={() => use('pick')}>{@render face('Pick')}</button>
    <button class="sq" aria-pressed={game.tool === 'area'} onclick={() => use('area')}>{@render face('Highlight', 'H')}</button>
    <button class="sq" aria-pressed={game.tool === 'erase'} onclick={() => use('erase')}>{@render face('Erase', 'X')}</button>
    <button class="sq" disabled={!turns} onclick={turn} aria-label="Turn. Facing {['right', 'down', 'left', 'up'][game.turn]}">{@render face('Turn', 'R')}</button>
    {#if game.aimed}<button class="sq yes" onclick={place}>{@render face('Place')}</button>
    {:else if !game.sheet}<button class="sq" onclick={stopBuilding}>{@render face('Done')}</button>{/if}
  </div>
  <div class="row items">
    {#if game.tool === 'area' || game.tool === 'stamp'}
      <button class="sq" disabled={!anyPicked() || game.tool === 'stamp'} onclick={() => lift(false)}>{@render face('Copy', '^C')}</button>
      <button class="sq" disabled={!anyPicked() || game.tool === 'stamp'} onclick={() => lift(true)}>{@render face('Move')}</button>
      <button class="sq" disabled={!game.hasClip} aria-pressed={game.tool === 'stamp'} onclick={() => use('stamp')}>{@render face('Paste', '^V')}</button>
      <button class="sq" disabled={!anyPicked() || game.tool === 'stamp'} onclick={demolish}>{@render face('Delete', 'Del')}</button>
    {:else}
    {#if game.tab === 'Logic'}<button class="sq" aria-pressed={game.tool === 'wire'} onclick={() => use('wire')}>{@render face('Wire', 'V')}</button>{/if}
    {#if game.tab === 'Building' && !game.sheet}
      <button class="sq" aria-pressed={game.tool === 'pad'} disabled={!open(game.rules!.blueprint.era)} onclick={() => use('pad')}><Icon id={16} size={40} /><span>Concrete pad</span></button>
    {/if}
    {#each list as b (b.kind)}
      <button class="sq" aria-pressed={kind === b.kind} disabled={!open(b.era)} onclick={() => use({ kind: b.kind })}><Icon kind={b.kind} tiles={b.size} size={40} /><span>{b.name}</span>{#if b.kind === 'belt'}<kbd aria-hidden="true">C</kbd>{/if}</button>
    {/each}
    {#if game.tab === 'Power'}<p class="none">Generators and power lines come in the next update.</p>
    {:else if game.tab === 'Extraction' && game.sheet}<p class="none">Drills go on the map, straight on ore or sand.</p>{/if}
    {/if}
  </div>
  <div class="row tabs" role="tablist" aria-label="Kinds of things to build">
    {#each TABS as t, n}<button class="sq" role="tab" aria-selected={game.tab === t} onclick={e => { game.tab = t; if (game.tool === 'area' || game.tool === 'stamp') use('pick'); e.currentTarget.scrollIntoView({ inline: 'nearest', block: 'nearest' }) }}>{@render face(t, `${n + 1}`)}</button>{/each}
  </div>
</div>
