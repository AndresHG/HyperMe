<script lang="ts">
  // Setup check: what HyperMe needs before dictation works, and every fallback whose key went
  // missing (specs/96, R-24a), and the connector accounts that need you.
  import { commands, type WritingPermission } from '../lib/ipc';
  import ConnectorRows from './connectors/ConnectorRows.svelte';
  import StateMark from './StateMark.svelte';
  import { thisCopy } from '../lib/this-copy';
  import { mark, useSettings } from './state.svelte';

  let { on }: { on: boolean } = $props();
  const s = useSettings();
  const v = $derived(s.view);
  const host = $derived(v?.setup.host_app);
  // The name to find in System Settings: "HyperMe Dev" in the dev app (#849).
  let name = $state('');
  // What this macOS calls the permission to paste (#1550).
  let writing = $state<WritingPermission | null>(null);
  thisCopy().then((c) => ({ name, writing } = c), () => {});
  // Issue 692: a permission dictation needs is off, for HyperMe.app (a terminal has its own note).
  const off = $derived(v && !host ? [!v.setup.accessibility, !v.setup.input_monitoring, v.setup.microphone_blocked].filter(Boolean).length : 0);
</script>

<section id="setup" class:on>
  <h1>Setup check</h1>
  <p class="lead">What HyperMe needs before dictation works.</p>
  <p class="lead" id="host-note">
    {host && name ? `${name} is running from ${host}, so macOS lists ${host} instead of ${name}: turn ${host} on, then quit it (⌘Q) and open it again.` : ''}
  </p>
  {#if off && name}
    <!-- The walkthrough's own hint (onboarding/Permissions.svelte): after an update that changed
         the signer, the old entry holds the switch. -->
    <div class="ui-callout callout" id="reopen-row">
      <span>
        <b>Switched {off > 1 ? 'them' : 'it'} on already?</b> macOS sometimes passes a permission on only after a restart.
        Still not allowed after that? An older copy of {name} holds the switch: in System Settings, select {name} in
        the list, remove it with −, then reopen {name} and turn it on again.
      </span>
      <button id="reopen" onclick={() => commands.appRestart()}>Reopen {name}</button>
    </div>
  {/if}
  <div class="row" data-words="accessibility paste permission system app protection override">
    <div class="what">{writing?.name ?? 'Accessibility'}<small>Needed to paste at the cursor.{v && !v.setup.accessibility && writing?.steps ? ` ${writing.steps}` : ''}</small></div>
    <span><StateMark mark={v && mark(v.setup.accessibility, 'Allowed', 'Not allowed')} /> <button onclick={() => commands.settingsOpen('request-accessibility')}>Allow</button> <button onclick={() => commands.settingsOpen('accessibility')}>Open</button></span>
  </div>
  <div class="row" data-words="input monitoring hotkey keyboard permission">
    <div class="what">Input Monitoring<small>Needed to see the hotkey.</small></div>
    <span><StateMark mark={v && mark(v.setup.input_monitoring, 'Allowed', 'Not allowed')} /> <button onclick={() => commands.settingsOpen('request-input-monitoring')}>Allow</button> <button onclick={() => commands.settingsOpen('input-monitoring')}>Open</button></span>
  </div>
  <div class="row" data-words="microphone permission">
    <div class="what">Microphone<small>{v?.setup.microphone_blocked ? (name ? `Turned off for ${name} in System Settings.` : '') : 'macOS asks the first time you dictate.'}</small></div>
    <span>{#if v?.setup.microphone_blocked}<StateMark mark={mark(false, 'Allowed', 'Not allowed')} />{/if} <button onclick={() => commands.settingsOpen('microphone')}>Open</button></span>
  </div>
  <div class="row" data-words="speech key speechmatics">
    <div class="what">Speech key<small>{v?.config?.speech_provider ?? ''}</small></div>
    <StateMark mark={v && mark(v.keys.speech, 'Key saved', 'No key')} />
  </div>
  <div class="row" data-words="cleanup key groq">
    <div class="what">Cleanup key<small>{v?.config?.cleanup_provider ?? ''}</small></div>
    <StateMark mark={v && mark(v.keys.cleanup, 'Key saved', 'No key')} />
  </div>
  <div>
    {#each v?.roles ?? [] as r (r.role)}
      {#if r.fallback}
        <div class="row">
          <div class="what">{r.label} fallback<small>{r.fallback.name} · {r.fallback.model}</small></div>
          <StateMark mark={mark(r.fallback.ready, 'Key saved', 'No key: skipped until you add it')} />
        </div>
      {/if}
    {/each}
  </div>
  {#if v?.config_warnings?.length}
    <!-- #327: keys a newer HyperMe (or a typo) wrote, which this version keeps and ignores. -->
    <div class="row" data-words="config settings file unknown keys newer version">
      <div class="what">
        Settings this version doesn't know{#each v.config_warnings as w (w)}<small>{w}</small>{/each}
      </div>
      <StateMark mark={{ text: 'Kept, ignored', tone: 'warn' }} />
    </div>
  {/if}
  <div>
    <ConnectorRows rows={s.connectors?.setup ?? []} words="connector account setup" onpick={(r) => commands.connectorsOpenLink(r.link).catch(s.fail)} />
  </div>
</section>

<style>
  .callout { margin: 0 0 var(--space-4); }
</style>
