<!-- The build tools along the bottom, on the map and in a blueprint. -->
<script lang="ts">
  import Icon from './Icon.svelte'
  import { SIGNALS } from './things'
  import { building, creative, game, item, stopBuilding, things, type Tool } from './game.svelte'

  let tab = $state('')
  const tabs = $derived(game.sheet ? ['Machines', 'Logistics', 'Logic'] : ['Ground', 'Logistics', 'Logic'])
  const shown = $derived(tabs.includes(tab) ? tab : tabs[0])
  const list = $derived(game.rules!.buildings.filter(b =>
    shown === 'Ground' ? b.kind === 'drill' : b.group === shown && b.kind !== 'drill'))
  const kind = $derived(typeof game.tool === 'object' ? game.tool.kind : '')
  const open = (era: number) => creative() || era <= game.rules!.era
  const cost = (c: Record<number, number>) => Object.entries(c).map(([id, n]) => `${n} ${item(+id).name.toLowerCase()}`).join(', ')
  const help = $derived.by(() => {
    if (game.tool === 'pick') return 'Tap something to see it or change it.'
    if (game.tool === 'erase') return 'Drag over things to remove them. Two fingers move the view.'
    if (game.tool === 'wire') return game.wireFrom ? `From the ${building(things.get(game.wireFrom)!.kind).name.toLowerCase()}: now tap where it goes.` : 'Tap a switch, sensor or gate, then what it should control.'
    if (game.tool === 'pad') return 'Drag out a rectangle. Two fingers move the map.'
    if (kind === 'belt') return 'Drag to draw a belt. Two fingers move the view.'
    const b = building(kind)
    return b.about + (creative() ? '' : ` Costs ${cost(b.cost)}.`)
  })
  function use(t: Tool) { game.tool = t; game.wireFrom = 0 }
</script>

<div class="tools">
  <p class="help" role="status">{help}</p>
  <div class="modes">
    <button aria-pressed={game.tool === 'pick'} onclick={() => use('pick')}>Pick</button>
    <button aria-pressed={game.tool === 'wire'} onclick={() => use('wire')}>Wire</button>
    <button aria-pressed={game.tool === 'erase'} onclick={() => use('erase')}>Erase</button>
    <button disabled={!kind || (SIGNALS.includes(kind) && kind !== 'sensor')} onclick={() => (game.turn = (game.turn + 1) % 4)} aria-label="Turn. Facing {['right', 'down', 'left', 'up'][game.turn]}">
      Turn <span class="arrow" style="rotate:{game.turn * 90}deg">➜</span></button>
    {#if !game.sheet}<button class="done" onclick={stopBuilding}>Done</button>{/if}
  </div>
  <div class="tabs" role="tablist">
    {#each tabs as t}<button role="tab" aria-selected={shown === t} onclick={() => (tab = t)}>{t}</button>{/each}
  </div>
  <div class="strip">
    {#if shown === 'Ground'}
      <button aria-pressed={game.tool === 'pad'} disabled={!open(game.rules!.blueprint.era)} onclick={() => use('pad')}><Icon id={16} size={40} /><span>Concrete pad</span></button>
    {/if}
    {#each list as b (b.kind)}
      <button aria-pressed={kind === b.kind} disabled={!open(b.era)} onclick={() => use({ kind: b.kind })}><Icon kind={b.kind} tiles={b.size} size={40} /><span>{b.name}</span></button>
    {/each}
  </div>
</div>
