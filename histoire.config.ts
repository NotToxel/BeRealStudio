import { defineConfig } from 'histoire';
import { HstSvelte } from '@histoire/plugin-svelte';

export default defineConfig({
  plugins: [HstSvelte()],
  setupFile: './src/histoire.setup.ts',
  theme: {
    title: 'BeReal Studio UI',
  },
  backgroundPresets: [
    { label: 'Studio Main', color: '#070709', contrastColor: '#ffffff' },
    { label: 'Studio Card', color: '#0e0e13', contrastColor: '#ffffff' },
  ],
});
