<script lang="ts">
  import Modal from './Modal.svelte';

  export let open = false;
  export let withinView = false;
  $: if (!open) status = '';
  let status = '';
  const request = 'Please send me a full copy of my BeReal account data, including my photos and videos.';
  async function copyRequest() {
    try {
      await navigator.clipboard.writeText(request);
      status = 'Request copied';
    } catch {
      status = 'Select the message above to copy it manually.';
    }
  }
</script>

<Modal bind:open {withinView} title="How to get your BeReal archive" maxWidth="560px">
  <p>Request your data in the BeReal mobile app. Menu names may vary by app version.</p>
  <ol class="gdpr-step-list">
    {#each [
      'Open your profile and tap Settings.',
      'Go to Help → Contact Us → Ask a Question.',
      'Choose Troubleshooting → Other and tap Contact Us below the article.',
      'Under Topic, choose “I’d like to request a copy of my data”.',
      'Submit a message like this one.'
    ] as step, index}
      <li><span class="step-badge" aria-hidden="true">{index + 1}</span>{step}</li>
    {/each}
  </ol>
  <p class="request">{request}</p>
  <div><button type="button" class="btn btn-secondary btn-sm" on:click={copyRequest}>Copy request</button> <span role="status">{status}</span></div>
  <p>When BeReal emails you a download link, save the ZIP. In Studio, go to <strong>Memories → Open ZIP</strong> or choose the extracted folder containing <code>posts.json</code>.</p>
</Modal>

<style>
  .request { user-select: text; background: var(--bg-card-subtle); border-radius: var(--radius-sm); padding: 12px; }
  .gdpr-step-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0;
    margin: 0;
    list-style: none;
  }

  .gdpr-step-list li {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-secondary);
  }

  .step-badge {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: rgba(56, 189, 248, 0.14);
    color: #38bdf8;
    border: 1px solid rgba(56, 189, 248, 0.35);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 700;
    flex-shrink: 0;
    margin-top: 1px;
  }

</style>
