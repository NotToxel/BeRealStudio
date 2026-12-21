import { defineConfig, tailwindTokens } from 'histoire';
import { HstSvelte } from '@histoire/plugin-svelte';
import { globSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const studioTokens = tailwindTokens({ cssFile: 'src/styles/global.css' });
const watchTokens = studioTokens.onDev!;
studioTokens.onDev = (api, cleanup) => {
  // The built-in plugin otherwise scans and watches the entire Rust target tree.
  const scopedApi = Object.assign(Object.create(api), {
    watcher: {
      ...api.watcher,
      watch: (...args: Parameters<typeof api.watcher.watch>) => {
        if (args[0] === api.root) args[0] = resolve(api.root, 'src');
        return api.watcher.watch(...args);
      },
    },
  });
  return watchTokens(scopedApi, cleanup);
};

// Prebundle the UI's declared package imports once. Lazy previews must not
// trigger dependency rediscovery and reload an already open component.
const previewDependencies = [...new Set(
  [...globSync('src/**/*.{svelte,ts}')].flatMap(file =>
    [...readFileSync(file, 'utf8').matchAll(/from\s+['"]([^.'"$][^'"]*)['"]/g)]
      .map(match => match[1])
      .filter(id => id === 'bits-ui' || id === 'maplibre-gl' || id.startsWith('lucide-svelte/'))),
)];

export default defineConfig({
  plugins: [studioTokens, HstSvelte()],
  storyMatch: ['src/**/*.story.svelte'],
  storyIgnored: [
    '**/node_modules/**', '**/.git/**', '**/.histoire/**', '**/.svelte-kit/**',
    '**/src-tauri/**', '**/archive/**', '**/scratch/**', '**/build/**', '**/dist/**',
    // Prune directories themselves before Chokidar traverses Rust build output.
    'src-tauri', 'archive', 'scratch', 'build', '.git', '.histoire', '.svelte-kit', 'node_modules',
  ],
  collectMaxThreads: 2,
  vite: {
    publicDir: 'static',
    server: { watch: { ignored: ['**/src-tauri/**', '**/archive/**', '**/scratch/**', '**/.histoire/dist/**', '**/build/**'] } },
    optimizeDeps: { include: previewDependencies, noDiscovery: true },
    plugins: [{
      name: 'studio:histoire-story-transform-order',
      enforce: 'pre',
      configResolved(config) {
        // The app scans every view. The catalog only needs its stories and setup.
        config.optimizeDeps.entries = ['src/**/*.story.svelte', 'src/histoire.setup.ts'];
        // Histoire must read the story source before Svelte compiles it to JS.
        const state = config.plugins.findIndex(plugin => plugin.name === 'histoire:svelte-story-state');
        const compiler = config.plugins.findIndex(plugin => plugin.name === 'vite-plugin-svelte');
        if (state > compiler && compiler !== -1) {
          const [plugin] = config.plugins.splice(state, 1);
          config.plugins.splice(compiler, 0, plugin);
        }
      },
    }],
  },
  setupFile: './src/histoire.setup.ts',
  theme: {
    title: 'BeReal Studio UI',
  },
  backgroundPresets: [
    { label: 'Studio Main', color: '#070709', contrastColor: '#ffffff' },
    { label: 'Studio Card', color: '#0e0e13', contrastColor: '#ffffff' },
  ],
});
