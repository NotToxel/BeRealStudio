<script lang="ts">
  import { Combobox } from 'bits-ui';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import NavigationState from '$components/NavigationState.svelte';

  export let value = '';
  export let label: string;
  export let legacyName = '';
  export let onChange: (code: string) => void;

  const isoCodes = `
    AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ
    BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ
    CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ
    DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR
    GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY
    HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP
    KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY
    MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ
    NA NC NE NF NG NI NL NO NP NR NU NZ OM
    PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW
    SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ
    TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ
    UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW
  `.trim().split(/\s+/);
  const names = new Intl.DisplayNames(['en'], { type: 'region' });
  const countries = isoCodes.map((code) => ({ code, name: names.of(code) ?? code }))
    .sort((a, b) => a.name.localeCompare(b.name));

  let open = false;
  let searchText: string | null = null;
  $: query = searchText?.trim().toUpperCase() ?? '';
  $: matches = countries.filter(({ code, name }) => code.startsWith(query) || name.toUpperCase().includes(query));
  $: selectedCountry = countries.find(({ code }) => code === value);
  $: selectedLabel = selectedCountry ? `${selectedCountry.name} (${value})` : legacyName || value;
  $: if (!open) searchText = null;
</script>

<NavigationState name="country-code:{label}" bind:value={open} />

<Combobox.Root
  type="single"
  bind:open
  value={value}
  inputValue={searchText ?? selectedLabel}
  allowDeselect={false}
  onValueChange={(code) => onChange(code === 'clear' ? '' : code)}
>
  <div class="country-input">
    <Combobox.Input
      aria-label={label}
      placeholder="Search countries or codes"
      autocomplete="off"
      spellcheck={false}
      oninput={(event) => {
        searchText = event.currentTarget.value;
        open = true;
      }}
    >
      {#snippet child({ props })}
        <input {...props} value={searchText ?? selectedLabel} />
      {/snippet}
    </Combobox.Input>
    <Combobox.Trigger aria-label="Show countries"><ChevronDown size={14} /></Combobox.Trigger>
  </div>
  <Combobox.Portal>
    <Combobox.Content class="filter-select-menu country-menu" sideOffset={5} align="start" collisionPadding={10}>
      {#if (value || legacyName) && !query}
        <Combobox.Item class="filter-select-option" value="clear" label="">Clear country</Combobox.Item>
      {/if}
      {#each matches as { code, name } (code)}
        <Combobox.Item class="filter-select-option" value={code} label={code}>
          <span>{name}</span><span class="country-code">{code}</span>
        </Combobox.Item>
      {/each}
      {#if matches.length === 0}
        <p class="empty" role="status">No matching countries</p>
      {/if}
    </Combobox.Content>
  </Combobox.Portal>
</Combobox.Root>

<style>
  .country-input { position: relative; }
  .country-input :global(input) {
    width: 100%;
    min-height: 36px;
    padding: 8px 34px 8px 10px;
    border: 1px solid var(--border-medium);
    border-radius: var(--radius-sm);
    background: var(--bg-main);
    color: var(--text-main);
    font: inherit;
    font-size: 12px;
  }
  .country-input :global(button) {
    position: absolute;
    inset: 1px 1px 1px auto;
    display: grid;
    place-items: center;
    width: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .country-input :global(input:focus-visible), .country-input :global(button:focus-visible) {
    outline: 2px solid var(--status-info);
    outline-offset: 2px;
  }
  :global(.filter-select-menu.country-menu) {
    width: min(300px, calc(100vw - 20px));
    max-height: min(280px, var(--bits-select-content-available-height, 280px));
  }
  .country-code { color: var(--text-secondary); }
  .empty { padding: 7px 9px; }
</style>
