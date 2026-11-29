<script lang="ts">
  // Sign in with GitHub (#339): the account's label and what Hyper may reach, then a short code
  // the user types on GitHub's page while HyperMe waits; or a pasted fine-grained token instead.
  // There is no client step: HyperMe's own GitHub app has a public client ID and no secret.
  import { onDestroy } from 'svelte';
  import { commands, type DeviceStart, type SignInResult } from '../../lib/ipc';
  import { noMark, testing, useSettings, type Mark } from '../state.svelte';

  let {
    connector,
    label: known = '',
    features: wanted = null,
    onclose,
  }: { connector: string; label?: string; features?: string[] | null; onclose: () => void } = $props();
  const s = useSettings();

  const PRESETS = ['personal', 'work'];
  const LABELS: [string, string][] = [
    ['personal', 'Personal'],
    ['work', 'Work'],
    ['other', 'Other…'],
  ];
  const preset = s.connectors?.sheets.find((x) => x.connector === connector);
  // svelte-ignore state_referenced_locally
  let choice = $state<string | null>(PRESETS.includes(known) ? known : known ? 'other' : null);
  // svelte-ignore state_referenced_locally
  let other = $state(choice === 'other' ? known : '');
  const features = $state(Object.fromEntries((preset?.features ?? []).map((f) => [f.id, wanted ? wanted.includes(f.id) : f.on_by_default])));
  let mode = $state<'choose' | 'code' | 'paste'>('choose');
  let start = $state<DeviceStart | null>(null);
  let token = $state('');
  let wait = $state<Mark>(noMark);
  let waiting = $state(false);
  let copied = $state(false);
  let done = $state<SignInResult | null>(null);
  let otherField = $state<HTMLInputElement>();

  const word = $derived(choice === 'other' ? other.trim() : (choice ?? ''));
  const picked = () => Object.keys(features).filter((id) => features[id]);

  async function signIn() {
    if (!preset) return;
    wait = testing;
    waiting = true;
    try {
      const chosen = picked();
      start = await commands.connectorsDeviceStart(preset.connector, chosen);
      mode = 'code';
      wait = { text: 'Waiting for you to approve on GitHub…', tone: 'warn' };
      done = await commands.connectorsDeviceWait(preset.connector, word, chosen);
      await s.refreshConnectors();
      wait = noMark;
    } catch (e) {
      const err = e as { message?: string };
      wait = { text: err?.message || String(e), tone: 'bad' };
      mode = 'choose';
    } finally {
      waiting = false;
    }
  }

  async function saveToken() {
    if (!preset || !token.trim()) return;
    wait = testing;
    waiting = true;
    try {
      done = await commands.connectorsPasteToken(preset.connector, word, token);
      token = '';
      await s.refreshConnectors();
      wait = noMark;
    } catch (e) {
      const err = e as { message?: string };
      wait = { text: err?.message || String(e), tone: 'bad' };
    } finally {
      waiting = false;
    }
  }

  async function copyCode() {
    if (!start) return;
    await navigator.clipboard.writeText(start.user_code);
    copied = true;
  }

  // Closing the dialog while GitHub waits stops the waiting, so an approval given later
  // adds no account unseen (review of PR 342).
  onDestroy(() => {
    if (waiting) commands.connectorsCancelSignIn().catch(s.fail);
  });

  const open = (which: string) => commands.connectorsOpenUrl(connector, which).catch(s.fail);

  function pickLabel(value: string) {
    choice = value;
    if (value === 'other') queueMicrotask(() => otherField?.focus());
  }
</script>

{#if preset}
  <div id="connectors-device">
    <div class="dialog" role="dialog" aria-labelledby="device-title">
      <header class="dialog-head">
        <span class="glyph" aria-hidden="true">{preset.name.slice(0, 1)}</span>
        <h1 id="device-title">Connect {preset.name}</h1>
      </header>
      <div class="dialog-body">
        <div class:hidden={mode === 'code' || !!done}>
          <fieldset class="choice">
            <legend>What do you call this account?</legend>
            <div class="chips">
              {#each LABELS as [value, title] (value)}
                <label
                  ><input
                    type="radio"
                    name="device-label-choice"
                    {value}
                    checked={choice === value}
                    disabled={!!known}
                    onchange={() => pickLabel(value)}
                  />{title}</label
                >
              {/each}
            </div>
            <input
              type="text"
              class:hidden={choice !== 'other'}
              aria-label="Account name, one word"
              placeholder="One word, such as oss"
              disabled={!!known}
              bind:value={other}
              bind:this={otherField}
            />
          </fieldset>
        </div>
        <div class:hidden={mode !== 'choose' || !!done}>
          <fieldset class="choice">
            <legend>What can Hyper reach?</legend>
            <div class="checks">
              {#each preset.features as f (f.id)}
                <label data-words="scope {f.label}"
                  ><input
                    type="checkbox"
                    class="ui-checkbox"
                    bind:checked={features[f.id]}
                  /><span>{f.label}</span></label
                >
              {/each}
            </div>
          </fieldset>
          <p class="lead small">
            You approve on GitHub with a short code; HyperMe never sees your password. Your token stays in the macOS keychain.
          </p>
        </div>
        <div class:hidden={mode !== 'code' || !!done}>
          <p class="lead">Type this code on the GitHub page that just opened, then approve HyperMe.</p>
          <p class="code" aria-label="Your code">{start?.user_code ?? ''}</p>
          <p class="lead small">
            <button onclick={copyCode}>{copied ? 'Copied' : 'Copy code'}</button>
            <a class="link" href="#device" onclick={(e) => (e.preventDefault(), open('device'))}>Open GitHub again</a>
          </p>
        </div>
        <div class:hidden={mode !== 'paste' || !!done}>
          <label class="field"
            ><span>Token <small>Kept in the macOS keychain, never shown again.</small></span><input
              type="password"
              autocomplete="off"
              placeholder="Paste a fine-grained token"
              bind:value={token}
            /></label
          >
          <p class="lead small">
            A fine-grained token can be limited to the repositories you choose. Give it Issues: read and write. <a
              class="link"
              href="#token"
              onclick={(e) => (e.preventDefault(), open('token'))}>Make one on GitHub</a
            >
          </p>
        </div>
        {#if done}
          <div>
            <p class="ok">Signed in as {done.account}.</p>
            {#each done.checks as c, i (i)}<p class="lead">{c}</p>{/each}
          </div>
        {/if}
      </div>
      <footer class="dialog-foot">
        <button onclick={onclose}>{done ? 'Done' : 'Cancel'}</button>
        <span class="state {wait.tone}">{wait.text}</span>
        <button class:hidden={!waiting || mode !== 'code'} onclick={() => commands.connectorsCancelSignIn()}>Stop waiting</button>
        <button class:hidden={mode !== 'choose' || !!done} onclick={() => ((mode = 'paste'), (wait = noMark))}>Paste a token instead</button>
        <button class:hidden={mode !== 'paste' || !!done} onclick={() => ((mode = 'choose'), (wait = noMark))}>Back</button>
        <button class="main" class:hidden={mode !== 'choose' || !!done} disabled={!word || waiting} onclick={signIn}>Sign in with GitHub</button>
        <button class="main" class:hidden={mode !== 'paste' || !!done} disabled={!word || !token.trim() || waiting} onclick={saveToken}
          >Save token</button
        >
      </footer>
    </div>
  </div>
{/if}

<style>
  #connectors-device { display: flex; justify-content: center; padding-top: var(--space-2); }
  .dialog {
    width: 100%; max-width: 520px; border: 1px solid var(--color-separator); border-radius: var(--radius-sheet); background: var(--color-card-bg);
    display: flex; flex-direction: column; overflow: hidden; box-shadow: var(--shadow-popover);
  }
  .dialog-head { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-4) var(--space-5); border-bottom: 1px solid var(--color-separator); }
  .dialog-head h1 { flex: 1; margin: 0; font-size: var(--text-title3); }
  .glyph {
    width: 28px; height: 28px; border-radius: var(--radius-control); background: var(--color-separator); display: flex; align-items: center;
    justify-content: center; font-weight: 700;
  }
  .dialog-body { padding: var(--space-4) var(--space-5); display: flex; flex-direction: column; gap: var(--space-4); }
  .dialog-body .lead { margin: 0; }
  .dialog-body .small { font-size: var(--text-callout); display: flex; align-items: center; gap: var(--space-3); flex-wrap: wrap; }
  .code { margin: 0; font-size: var(--text-title1); font-weight: 700; letter-spacing: 0.08em; font-variant-numeric: tabular-nums; text-align: center; user-select: all; }
  .field { display: flex; flex-direction: column; gap: var(--space-2); }
  .field span { font-weight: 600; }
  .field small { font-weight: 400; color: var(--color-label-secondary); }
  .field input { width: 100%; padding: var(--space-2) var(--space-3); border-radius: var(--radius-control); }
  .choice { border: 0; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
  .choice legend { padding: 0; margin-bottom: var(--space-2); font-weight: 600; }
  .chips { display: flex; gap: var(--space-2); }
  .chips label {
    flex: 1; display: flex; align-items: center; justify-content: center; gap: var(--space-2); height: 34px; border-radius: var(--radius-control);
    border: 1.5px solid var(--color-control-border);
  }
  .chips label:has(input:checked) { border-color: var(--color-accent); background: var(--color-accent-soft); font-weight: 600; }
  .chips input { margin: 0; accent-color: var(--color-accent); }
  .checks { border: 1px solid var(--color-separator); border-radius: var(--radius-card); overflow: hidden; }
  .checks label { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-4); border-top: 1px solid var(--color-separator); }
  .checks label:first-child { border-top: 0; }
  .checks input { margin: 0; accent-color: var(--color-accent); }
  .dialog-foot { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-5); border-top: 1px solid var(--color-separator); }
  .dialog-foot .state { flex: 1; text-align: right; }
  header.dialog-head { justify-content: flex-start; margin-bottom: 0; }
</style>
