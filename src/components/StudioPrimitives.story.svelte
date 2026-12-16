<script>
  export let Hst;
</script>

<Hst.Story title="Studio/Primitives & Controls" layout={{ type: 'grid', width: 420 }}>
  <Hst.Variant title="Buttons">
    <div style="display: flex; flex-wrap: wrap; gap: 10px; padding: 12px;">
      <button type="button" class="btn btn-primary btn-sm">Primary</button>
      <button type="button" class="btn btn-secondary btn-sm">Secondary</button>
      <button type="button" class="btn btn-ghost btn-sm">Ghost</button>
      <button type="button" class="btn btn-danger btn-sm">Danger</button>
      <button type="button" class="btn btn-accent-yellow btn-sm">Yellow</button>
      <button type="button" class="btn btn-accent-violet btn-sm">Violet</button>
    </div>
  </Hst.Variant>
</Hst.Story>
