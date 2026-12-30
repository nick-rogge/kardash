import { svelte } from '@sveltejs/vite-plugin-svelte'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

const file = (path: string) => fileURLToPath(new URL(path, import.meta.url))

// "$link" is how the game reaches its world: the server normally, or the
// built-in copy of the map maker for the preview page.
export default defineConfig(({ mode }) => ({
  base: './',
  plugins: [svelte()],
  resolve: { alias: { $link: file(mode === 'preview' ? './src/link-preview.ts' : './src/link-server.ts') } },
  build: mode === 'preview' ? { outDir: 'dist-preview', assetsInlineLimit: 1e7 } : {},
  server: { fs: { allow: ['..'] }, proxy: { '/ws': { target: 'ws://127.0.0.1:3000', ws: true } } },
}))
