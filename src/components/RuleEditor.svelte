<script lang="ts">
  import NavigationState from '$components/NavigationState.svelte';
  import { slide } from 'svelte/transition';
  import type { LocationRule } from '$lib/types';
  import CountryCodePicker from '$components/CountryCodePicker.svelte';
  import FilterSelect from '$components/FilterSelect.svelte';
  import { processingSettingsSaveStatus } from '$lib/stores';
  import { openUrl } from '$lib/tauri';
  import Plus from 'lucide-svelte/icons/plus';
  import Trash2 from 'lucide-svelte/icons/trash-2';
  import ArrowUp from 'lucide-svelte/icons/arrow-up';
  import ArrowDown from 'lucide-svelte/icons/arrow-down';
  import MapPin from 'lucide-svelte/icons/map-pin';
  import Sparkles from 'lucide-svelte/icons/sparkles';
  import ChevronDown from 'lucide-svelte/icons/chevron-down';
  import ChevronUp from 'lucide-svelte/icons/chevron-up';
  import Lightbulb from 'lucide-svelte/icons/lightbulb';
  import Globe from 'lucide-svelte/icons/globe';
  import ExternalLink from 'lucide-svelte/icons/external-link';

  export let rules: LocationRule[] = [];

  let isExpanded = false;

  const conditionFields = [
    { value: 'country_code', label: 'Country' },
    { value: 'state', label: 'State or region' },
    { value: 'city', label: 'City' },
  ];

  const conditionExamples: Record<string, string> = {
    state: 'e.g. California',
    city: 'e.g. New York',
  };

  async function openIsoGuide() {
    try {
      await openUrl('https://en.wikipedia.org/wiki/ISO_3166-1_alpha-2');
    } catch {
      window.open('https://en.wikipedia.org/wiki/ISO_3166-1_alpha-2', '_blank');
    }
  }

  // Ensure there is always a default fallback rule
  $: if (!rules.some((r) => r.condition === 'Default')) {
    rules = [
      ...rules,
      {
        comment: 'Default fallback',
        condition: 'Default',
        format: '{city}, {country}',
      },
    ];
  }

  // Separate match rules and fallback rule
  $: matchRules = rules.filter((r) => r.condition !== 'Default');
  $: defaultRule = rules.find((r) => r.condition === 'Default') || {
    comment: 'Default fallback',
    condition: 'Default' as const,
    format: '{city}, {country}',
  };

  const TOKENS = [
    { label: '{city}', desc: 'City or Town Name' },
    { label: '{suburb}', desc: 'Neighborhood or Suburb' },
    { label: '{state}', desc: 'State / County / Region' },
    { label: '{country}', desc: 'Full Country Name' },
    { label: '{country_code}', desc: 'Two-Letter Country Code' },
  ];

  function addRule() {
    insertRule({ comment: '', condition: { country_code: '' }, format: '' });
  }

  function addExampleSuggestion() {
    insertRule({
      comment: 'United States — city + state',
      condition: { country_code: 'us' },
      format: '{city}, {state}',
    });
  }

  function insertRule(rule: LocationRule) {
    rules = [...matchRules, rule, defaultRule];
  }

  function removeRule(globalIndex: number) {
    rules = rules.filter((_, i) => i !== globalIndex);
  }

  function moveRule(fromIdx: number, direction: 'up' | 'down') {
    const toIdx = direction === 'up' ? fromIdx - 1 : fromIdx + 1;
    if (toIdx < 0 || toIdx >= matchRules.length) return;
    const newMatch = [...matchRules];
    const [moved] = newMatch.splice(fromIdx, 1);
    newMatch.splice(toIdx, 0, moved);
    rules = [...newMatch, defaultRule];
  }

  function getConditionField(cond: LocationRule['condition']): string {
    if (cond === 'Default') return 'country_code';
    return Object.keys(cond)[0] || 'country_code';
  }

  function getConditionValue(cond: LocationRule['condition']): string {
    if (cond === 'Default') return '';
    return Object.values(cond)[0] || '';
  }

  function updateRule(index: number, changes: Partial<LocationRule>) {
    rules = rules.map((rule, ruleIndex) => ruleIndex === index ? { ...rule, ...changes } : rule);
  }

  function updateCondition(index: number, field: string, value: string) {
    updateRule(index, { condition: { [field]: value } });
  }

  function insertTokenAt(index: number, rule: LocationRule, token: string) {
    const separator = rule.format.length > 0 && !rule.format.endsWith(' ') ? ' ' : '';
    updateRule(index, { format: rule.format + separator + token });
  }

  // Live simulation helper
  const sampleData: Record<string, string> = {
    city: 'New York',
    suburb: 'Manhattan',
    state: 'New York',
    country: 'United States',
    country_code: 'us',
  };

  function simulateFormatting(rule: LocationRule): string {
    let res = rule.format;
    for (const [k, v] of Object.entries(sampleData)) {
      res = res.replaceAll(`{${k}}`, v);
    }
    return res;
  }
</script>

<NavigationState record={false} name="location-rules" bind:value={isExpanded} initial={false} layer={true} />

<div class="rule-editor card">
  <!-- Collapsible Header -->
  <button
    type="button"
    class="accordion-header"
    on:click={() => (isExpanded = !isExpanded)}
    aria-expanded={isExpanded}
  >
    <div class="header-left">
      <MapPin size={15} class="text-sky-400" />
      <span class="title-sm font-semibold">Advanced location formatting rules</span>
      {#if matchRules.length > 0}
        <span class="badge badge-sky tabular-nums">{matchRules.length} custom rule{matchRules.length > 1 ? 's' : ''}</span>
      {:else}
        <span class="badge badge-neutral tabular-nums">Default fallback only</span>
      {/if}
    </div>

    <div class="header-right">
      <span class="toggle-text">{isExpanded ? 'Collapse' : 'Customize rules'}</span>
      {#if isExpanded}
        <ChevronUp size={14} />
      {:else}
        <ChevronDown size={14} />
      {/if}
    </div>
  </button>

  {#if isExpanded}
    <div class="accordion-body" transition:slide={{ duration: 240 }}>
      <div class="header-actions">
        <span class="priority-note">
          Rules evaluate <strong>top-to-bottom</strong>. The first matching rule applies.
        </span>

        <div class="header-tools">
          <button type="button" class="btn-link-help" on:click={openIsoGuide} title="Open ISO 3166-1 Country Codes List on Wikipedia">
            <Globe size={12} class="text-sky-400" />
            <span>ISO country codes</span>
            <ExternalLink size={10} />
          </button>
          <button type="button" class="btn btn-secondary btn-sm" on:click={addRule}>
            <Plus size={13} />
            <span>Add custom rule</span>
          </button>
        </div>
      </div>

      {#if $processingSettingsSaveStatus === 'cached' || $processingSettingsSaveStatus === 'error'}
        <div class="save-status">
          <p role="status">
            {$processingSettingsSaveStatus === 'cached'
              ? 'Changes are cached. The settings file update is pending.'
              : 'Could not read or save settings.'}
          </p>
          <button type="button" class="btn btn-secondary btn-sm"
            on:click={() => window.dispatchEvent(new Event('retry-processing-settings'))}>
            Retry save
          </button>
        </div>
      {/if}

      <!-- Single Clear Suggestion if no custom rules exist -->
      {#if matchRules.length === 0}
        <div class="suggestion-banner">
          <div class="suggestion-icon">
            <Lightbulb size={16} class="text-amber-400" />
          </div>
          <div class="suggestion-content">
            <span class="suggestion-title">Example format</span>
            <span class="suggestion-desc">
              By default, locations show as <code>{'{city}, {country}'}</code>. You can add a rule for specific countries like the US to show <code>{'{city}, {state}'}</code>.
            </span>
          </div>
          <button type="button" class="btn btn-secondary btn-sm suggestion-btn" on:click={addExampleSuggestion}>
            <Plus size={12} />
            <span>Add US example rule</span>
          </button>
        </div>
      {/if}

      <!-- Match Rules List -->
      <div class="rules-list">
        {#each matchRules as rule, idx}
          {@const globalIdx = rules.indexOf(rule)}
          {@const field = getConditionField(rule.condition)}
          {@const val = getConditionValue(rule.condition)}
          <div class="rule-card match-card">
            <!-- Rule Header Row -->
            <div class="rule-head">
              <div class="priority-indicator">
                <span class="priority-num">{idx + 1}</span>
                <span class="rule-type-tag">Custom match rule</span>
              </div>

              <div class="rule-actions">
                <button
                  type="button"
                  class="btn-icon"
                  disabled={idx === 0}
                  on:click={() => moveRule(idx, 'up')}
                  title="Increase Priority (Move Up)"
                >
                  <ArrowUp size={13} />
                </button>
                <button
                  type="button"
                  class="btn-icon"
                  disabled={idx === matchRules.length - 1}
                  on:click={() => moveRule(idx, 'down')}
                  title="Decrease Priority (Move Down)"
                >
                  <ArrowDown size={13} />
                </button>
                <button
                  type="button"
                  class="btn-icon btn-delete"
                  on:click={() => removeRule(globalIdx)}
                  title="Delete Rule"
                >
                  <Trash2 size={13} />
                </button>
              </div>
            </div>

            <!-- Condition Controls Row -->
            <div class="condition-row">
              <span class="cond-prefix">If</span>
              <div class="select-field">
                <FilterSelect
                  label={`Rule ${idx + 1} match field`}
                  options={conditionFields}
                  value={field === 'country' ? 'country_code' : field}
                  onValueChange={(nextField) => updateCondition(globalIdx, nextField, '')}
                />
              </div>

              <span class="cond-op">equals</span>

              {#if field === 'country_code' || field === 'country'}
                <div class="country-value">
                  <CountryCodePicker
                    value={field === 'country_code' ? val.toUpperCase() : ''}
                    legacyName={field === 'country' ? val : ''}
                    label={`Rule ${idx + 1} country`}
                    onChange={(code) => updateCondition(globalIdx, 'country_code', code)}
                  />
                </div>
              {:else}
                <input
                  type="text"
                  class="input-text input-val"
                  aria-label={`Rule ${idx + 1} match value`}
                  autocomplete="off"
                  spellcheck={false}
                  value={val}
                  placeholder={conditionExamples[field]}
                  on:input={(e) => updateCondition(globalIdx, field, e.currentTarget.value)}
                  on:blur={(e) => {
                    const trimmed = e.currentTarget.value.trim();
                    if (trimmed !== e.currentTarget.value) updateCondition(globalIdx, field, trimmed);
                  }}
                />
              {/if}

              <input
                type="text"
                class="input-text input-comment"
                aria-label={`Rule ${idx + 1} description`}
                value={rule.comment}
                on:input={(e) => updateRule(globalIdx, { comment: e.currentTarget.value })}
                placeholder="Description (optional)"
              />
            </div>

            <!-- Format Pattern Row with Insertable Token Pills -->
            <div class="format-row">
              <div class="format-input-group">
                <label for="format-{idx}" class="format-label">Format:</label>
                <input
                  id="format-{idx}"
                  type="text"
                  class="input-text input-format tabular-nums"
                  value={rule.format}
                  on:input={(e) => updateRule(globalIdx, { format: e.currentTarget.value })}
                  placeholder="{'{city}, {state}'}"
                />
              </div>

              <!-- Token Pills -->
              <div class="tokens-group">
                <span class="tokens-label">Insert:</span>
                {#each TOKENS as tok}
                  <button
                    type="button"
                    class="token-pill"
                    title="{tok.desc}"
                    on:click={() => insertTokenAt(globalIdx, rule, tok.label)}
                  >
                    {tok.label}
                  </button>
                {/each}
              </div>
            </div>

            <!-- Live Preview -->
            <div class="preview-line">
              <Sparkles size={11} class="text-sky-400" />
              <span class="preview-label">Sample result ({sampleData.city}, {sampleData.country_code.toUpperCase()}):</span>
              <span class="preview-value tabular-nums">{simulateFormatting(rule)}</span>
            </div>
          </div>
        {/each}

        <!-- Default fallback rule Card -->
        <div class="rule-card fallback-card">
          <div class="rule-head">
            <div class="priority-indicator">
              <span class="priority-num fallback-badge">&infin;</span>
              <span class="rule-type-tag fallback-tag">Default fallback rule</span>
            </div>
            <span class="fallback-hint">Applies to all other memories</span>
          </div>

          <div class="format-row">
            <div class="format-input-group">
              <label for="format-default" class="format-label">Format:</label>
              <input
                id="format-default"
                type="text"
                class="input-text input-format tabular-nums"
                value={defaultRule.format}
                on:input={(e) => updateRule(rules.indexOf(defaultRule), { format: e.currentTarget.value })}
                placeholder="{'{city}, {country}'}"
              />
            </div>

            <div class="tokens-group">
              <span class="tokens-label">Insert:</span>
              {#each TOKENS as tok}
                <button
                  type="button"
                  class="token-pill"
                  title="{tok.desc}"
                  on:click={() => insertTokenAt(rules.indexOf(defaultRule), defaultRule, tok.label)}
                >
                  {tok.label}
                </button>
              {/each}
            </div>
          </div>

          <div class="preview-line">
            <Sparkles size={11} class="text-sky-400" />
            <span class="preview-label">Sample result (fallback):</span>
            <span class="preview-value tabular-nums">{simulateFormatting(defaultRule)}</span>
          </div>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .rule-editor {
    display: flex;
    flex-direction: column;
    background: #0f0f14;
    padding: 0;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-subtle);
    overflow: hidden;
  }

  .accordion-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 12px 16px;
    background: transparent;
    border: none;
    cursor: pointer;
    width: 100%;
    color: inherit;
    text-align: left;
    transition: background var(--transition-fast);
  }

  .accordion-header:hover {
    background: #14141c;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--type-support);
    color: var(--text-muted);
  }

  .accordion-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px 16px 16px;
    border-top: 1px solid var(--border-subtle);
    background: #0b0b10;
  }

  .header-actions {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .header-tools {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .btn-link-help {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: rgba(56, 189, 248, 0.08);
    border: 1px solid rgba(56, 189, 248, 0.25);
    color: #38bdf8;
    padding: 4px 9px;
    border-radius: var(--radius-sm);
    font-size: var(--type-caption);
    font-weight: 500;
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .btn-link-help:hover {
    background: rgba(56, 189, 248, 0.18);
    border-color: rgba(56, 189, 248, 0.45);
    color: #7dd3fc;
  }

  .priority-note {
    font-size: var(--type-support);
    color: var(--text-secondary);
  }

  .priority-note strong {
    color: #38bdf8;
  }

  /* Suggestion Banner */
  .suggestion-banner {
    display: flex;
    align-items: center;
    gap: 12px;
    background: rgba(255, 230, 0, 0.04);
    border: 1px dashed rgba(255, 230, 0, 0.28);
    border-radius: var(--radius-md);
    padding: 10px 14px;
    flex-wrap: wrap;
  }

  .suggestion-icon {
    flex-shrink: 0;
  }

  .suggestion-content {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 200px;
  }

  .suggestion-title {
    font-size: var(--type-support);
    font-weight: 600;
    color: #ffe600;
  }

  .suggestion-desc {
    font-size: var(--type-caption);
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .suggestion-desc code {
    background: #181822;
    padding: 1px 4px;
    border-radius: 3px;
    font-variant-numeric: tabular-nums;
    color: #38bdf8;
  }

  .suggestion-btn {
    white-space: nowrap;
    border-color: rgba(255, 230, 0, 0.3);
    color: #ffe600;
  }

  .suggestion-btn:hover {
    background: rgba(255, 230, 0, 0.12);
  }

  /* Rules List */
  .rules-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .rule-card {
    background: #0e0e13;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-md);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .match-card {
    border-left: 3px solid rgba(56, 189, 248, 0.5);
  }

  .fallback-card {
    border-left: 3px solid rgba(255, 230, 0, 0.5);
    background: #0a0a0e;
  }

  .rule-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .priority-indicator {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .priority-num {
    width: 20px;
    height: 20px;
    background: #181822;
    border: 1px solid var(--border-subtle);
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: var(--type-caption);
    font-weight: 700;
    color: var(--text-main);
  }

  .fallback-badge {
    color: #ffe600;
    border-color: rgba(255, 230, 0, 0.3);
  }

  .rule-type-tag {
    font-size: var(--type-caption);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .fallback-tag {
    color: #ffe600;
  }

  .fallback-hint {
    font-size: var(--type-caption);
    color: var(--text-muted);
    font-style: italic;
  }

  .rule-actions {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .btn-icon {
    width: 26px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    border-radius: var(--radius-sm);
    transition: all var(--transition-fast);
  }

  .btn-icon:hover:not(:disabled) {
    background: #1c1c24;
    color: var(--text-main);
  }

  .btn-icon:disabled {
    opacity: 0.25;
    cursor: not-allowed;
  }

  .btn-delete:hover:not(:disabled) {
    background: rgba(239, 68, 68, 0.15);
    color: #f87171;
  }

  /* Condition row */
  .condition-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .cond-prefix,
  .cond-op {
    font-size: var(--type-support);
    color: var(--text-muted);
    font-weight: 500;
  }

  .save-status {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px 12px;
    color: var(--text-secondary);
    font-size: var(--type-support);
  }

  .save-status p {
    margin: 0;
  }

  .save-status [role="status"] {
    color: var(--text-main);
    font-weight: 600;
  }

  .select-field {
    flex: 0 1 145px;
  }

  .country-value {
    flex: 1 1 195px;
    min-width: 0;
  }

  .input-val {
    flex: 1 1 135px;
    min-width: 0;
    min-height: 36px;
    padding: 4px 8px;
    font-size: var(--type-support);
    background: #14141a;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-main);
  }

  .input-comment {
    flex: 1;
    min-width: 140px;
    padding: 4px 8px;
    font-size: var(--type-support);
    background: transparent;
    border: 1px dashed var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
  }

  .input-comment:focus {
    color: var(--text-main);
    border-style: solid;
  }

  /* Format row */
  .format-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .format-input-group {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
    min-width: 200px;
  }

  .format-label {
    font-size: var(--type-support);
    font-weight: 600;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .input-format {
    flex: 1;
    padding: 5px 10px;
    font-size: var(--type-control);
    background: #14141a;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-main);
  }

  .tokens-group {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
  }

  .tokens-label {
    font-size: var(--type-caption);
    color: var(--text-muted);
  }

  .token-pill {
    padding: 2px 6px;
    font-size: var(--type-caption);
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
    background: #181822;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    cursor: pointer;
    transition: all var(--transition-fast);
  }

  .token-pill:hover {
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.12);
    border-color: rgba(56, 189, 248, 0.3);
  }

  /* Preview line */
  .preview-line {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-top: 4px;
    border-top: 1px solid rgba(255, 255, 255, 0.04);
  }

  .preview-label {
    font-size: var(--type-caption);
    color: var(--text-muted);
  }

  .preview-value {
    font-size: var(--type-support);
    color: #38bdf8;
    font-weight: 600;
  }

  .badge-neutral {
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-muted);
  }
</style>
