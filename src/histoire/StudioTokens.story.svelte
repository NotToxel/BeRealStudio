<script>
  export let Hst;
  const colors = ['bg-main', 'bg-card', 'bg-card-hover', 'bg-card-subtle', 'bg-input', 'text-main', 'text-secondary', 'text-muted', 'border-subtle', 'border-medium', 'accent-yellow', 'accent-violet', 'accent-emerald', 'accent-cyan', 'status-success', 'status-warning', 'status-error', 'status-info'];
  const type = ['type-page', 'type-section', 'type-control', 'type-support', 'type-caption'];
</script>

<Hst.Story title="Studio/Design tokens">
  <Hst.Variant title="Colors">
    <section class="tokens">
      <h1>Studio colors</h1><p>The application’s live CSS variables from src/styles/global.css.</p>
      <div class="swatches">
        {#each colors as token}
          <div class="swatch"><div class="color" style:background="var(--{token})"></div><code>--{token}</code></div>
        {/each}
      </div>
    </section>
  </Hst.Variant>
  <Hst.Variant title="Typography">
    <section class="tokens">
      <h1>Studio typography</h1><p>Inter with the application’s responsive type scale.</p>
      {#each type as token}
        <div class="type-row"><code>--{token}</code><p style:font-size="var(--{token})">Your memories, together.</p></div>
      {/each}
    </section>
  </Hst.Variant>
  <Hst.Variant title="Shape and focus">
    <section class="tokens">
      <h1>Shape and focus</h1><p>Shared surfaces, corner radii, button states, and keyboard focus.</p>
      <div class="swatches">
        {#each ['radius-sm', 'radius-md', 'radius-lg', 'radius-full'] as token}
          <div class="shape" style:border-radius="var(--{token})"><code>--{token}</code></div>
        {/each}
      </div>
      <div class="actions"><button class="btn btn-primary">Primary action</button><button class="btn btn-secondary">Secondary action</button><button class="btn btn-primary" disabled>Disabled</button></div>
    </section>
  </Hst.Variant>
</Hst.Story>

<style>
  .tokens { padding: 24px; background: var(--bg-main); color: var(--text-main); font-family: var(--font-ui); min-height: 100vh; }
  h1 { font-size: var(--type-page); font-weight: 750; line-height: 1.15; margin: 0 0 12px; }
  p { font-size: 14px; line-height: 1.6; color: var(--text-secondary); margin: 0 0 24px; }
  .swatches { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 16px; }
  .swatch { border: 1px solid var(--border-medium); border-radius: var(--radius-md); overflow: hidden; }
  .color { height: 80px; border-bottom: 1px solid var(--border-medium); }
  code { display: block; padding: 12px; font-size: var(--type-caption); color: var(--text-secondary); overflow-wrap: anywhere; }
  .type-row { padding: 16px 0; border-bottom: 1px solid var(--border-medium); }
  .type-row code { padding: 0 0 12px; }
  .type-row p { color: var(--text-main); margin: 0; }
  .shape { min-height: 100px; display: grid; place-items: center; background: var(--bg-card); border: 1px solid var(--border-medium); }
  .actions { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 24px; }
</style>
