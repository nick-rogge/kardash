<!-- An item, or a building, as a small picture. -->
<script lang="ts">
  import { drawItem } from './items'
  import { thingPicture } from './things'
  let { id = 0, kind = '', tiles = 1, size = 28 }: { id?: number; kind?: string; tiles?: number; size?: number } = $props()
  let canvas: HTMLCanvasElement
  $effect(() => {
    const g = canvas.getContext('2d')!
    g.clearRect(0, 0, 96, 96)
    if (kind) g.drawImage(thingPicture(kind, tiles), 0, 0, 96, 96)
    else if (id) drawItem(g, id, 96)
  })
</script>

<canvas bind:this={canvas} width="96" height="96" style="width:{size}px;height:{size}px" aria-hidden="true"></canvas>
