<script lang="ts">
  // A connector account's page, in named groups (#1362): Account (on or off, its sign-in);
  // Permissions (what an older sign-in lacks, spec 232, and the approvals its servers wait on,
  // specs/166); Calendar ("Default for events") or Tickets (repositories, or a tracker's teams with
  // a default and the name the user says, spec 382 R-15); Tools (each tool's access, and beside it
  // the sync it stops or narrows, #745). Today's requests come last. A group with no row is hidden
  // by settings.css.
  import { onMount } from 'svelte';
  import { commands, type ConnectorPage, type DestinationEntry, type ToolAccess } from '../../lib/ipc';
  import { tone, useSettings } from '../state.svelte';

  let { page, onsignin }: { page: ConnectorPage; onsignin: (features: string[]) => void } = $props();
  const s = useSettings();
  const connector = $derived(page.id.split(':')[0] ?? page.id);
  const name = $derived(page.title.split(' · ')[0]);
  let token = $state('');
  // svelte-ignore state_referenced_locally
  let defaultRepo = $state(page.default_repo);
  // svelte-ignore state_referenced_locally
  let otherRepos = $state(page.repos.join(', '));
  let repoState = $state('');

  async function saveRepos() {
    try {
      const others = otherRepos.split(',').map((r) => r.trim()).filter(Boolean);
      await commands.connectorsSetRepos(page.id, defaultRepo, others);
      repoState = 'Saved';
      await refresh();
    } catch (e) {
      repoState = String(e);
    }
  }
  // The teams: the saved ones, then any the account lists that are not saved yet.
  type Team = DestinationEntry & { use: boolean };
  // svelte-ignore state_referenced_locally
  let teams = $state<Team[]>(page.destinations.map((d) => ({ ...d, said: d.said ?? '', use: true })));
  // svelte-ignore state_referenced_locally
  let defaultTeam = $state(page.default_destination);
  let teamState = $state('');

  async function loadTeams() {
    teamState = 'Loading…';
    try {
      const { teams: listed, more } = await commands.connectorsDestinations(page.id);
      for (const t of listed) {
        const kept = teams.find((k) => k.id === t.id);
        if (kept) kept.name = t.name;
        else teams.push({ id: t.id, name: t.name, said: '', use: false });
      }
      teamState = !listed.length ? 'This account sees no teams.' : more ? `More teams than ${listed.length} were not shown.` : '';
    } catch (e) {
      teamState = String(e);
    }
  }

  async function saveTeams() {
    const used = teams.filter((t) => t.use);
    // The default is always a ticked team: unticking it moves it to the next one (R-15).
    if (!used.some((t) => t.id === defaultTeam)) defaultTeam = used[0]?.id ?? '';
    try {
      const picked = used.map((t) => ({ id: t.id, name: t.name, said: t.said?.trim() ? t.said.trim() : null }));
      await commands.connectorsSetDestinations(page.id, defaultTeam, picked);
      teamState = 'Saved';
      await refresh();
    } catch (e) {
      teamState = String(e);
    }
  }
  // The list is read when the page opens on an account with none saved yet (design.md,
  // "Settings → Connectors" step 2).
  onMount(() => {
    if (page.account && page.destination_label && teams.length === 0) loadTeams();
  });
  const reviewed = s.reviewed;
  let checking = $state<string | null>(null);

  const WORDS = 'approval needs your ok not allowed blocked held back review ask again';
  const ACCESS: [ToolAccess, string][] = [
    ['read', 'Read'],
    ['ask', 'Ask before'],
    ['off', 'Off'],
  ];
  // A Review that cleared its state leaves no row: its result shows on its own.
  const cleared = $derived(
    [...reviewed].filter(([key]) => {
      const [account, server] = key.split(' ');
      return account === page.id && !page.approvals.some((l) => l.server === server);
    }),
  );

  const refresh = () => s.refreshConnectors().catch(s.fail);

  async function review(server: string) {
    const key = page.id + ' ' + server;
    checking = key;
    try {
      reviewed.set(key, await commands.connectorsReview(page.id, server));
    } catch (e) {
      reviewed.set(key, String(e));
    }
    checking = null;
    await refresh();
  }

  async function saveToken() {
    if (!token.trim()) return;
    try {
      await commands.connectorsSetToken(page.id, token);
      token = '';
      await refresh();
    } catch (e) {
      s.fail(e);
    }
  }

  // The first tool that stops a sync, with its menu ready for the keyboard.
  let root: HTMLElement;
  function showStopped() {
    const row = root.querySelector('.sync-off.stopped')?.closest('.row');
    row?.scrollIntoView({ block: 'center' });
    row?.querySelector('select')?.focus({ preventScroll: true });
  }

  async function disconnect() {
    // Spec 381 R-31 and spec 922 R-22: Google is the one kind of account a chat is about for now; a
    // to-do comes from any.
    const chats = connector === 'google'
      ? " Chats about this account's mail or calendar, or that used a to-do from it, are deleted too."
      : ' Chats that used a to-do from it are deleted too.';
    const kept = ' Commands you asked for, added or not, stay in Commands for as long as Keep for says, or for 30 days with Dictation history off.';
    const note = chats + kept + (page.disconnect_note ? ` ${page.disconnect_note}` : '');
    if (!confirm(`Disconnect ${page.title}? This removes access and deletes what HyperMe cached from this account.${note}`)) return;
    try {
      await commands.connectorsDisconnect(page.id);
      s.go('connectors');
      await refresh();
    } catch (e) {
      s.fail(e);
      await refresh();
    }
  }
</script>

<div bind:this={root}>
  <p><a class="link" href="#connectors" onclick={(e) => (e.preventDefault(), s.go('connectors'))}>‹ Connectors</a></p>
  <h1>{page.title}</h1>
  <p class="lead">
    <span class="state {tone(page.tone)}">{page.state}</span>
    <!-- Not beside "Not signed in": that is fixed first, and not under Tools. -->
    {#if page.state.includes('not updating')}
      <a class="link" href="#tools" onclick={(e) => (e.preventDefault(), showStopped())}>See Tools</a>
    {/if}
  </p>
  <div class="rows-group">
    <h2>Account</h2>
    <div class="rows-card">
      <div class="row" class:hidden={!page.account} data-words="connector account on off">
        <div class="what">Use this account<small>Off keeps the sign-in but stops using it.</small></div>
        <input
          type="checkbox"
          checked={page.enabled}
          onchange={(e) => commands.connectorsSetEnabled(page.id, e.currentTarget.checked).then(refresh).catch(s.fail)}
        />
      </div>
      <div class="row" class:hidden={page.account || page.state !== 'Not signed in'} data-words="connector bearer token">
        <div class="what">Bearer token<small>Kept in the macOS keychain, never shown again.</small></div>
        <span><input type="password" placeholder="Paste a token" autocomplete="off" bind:value={token} /> <button onclick={saveToken}>Save</button></span>
      </div>
      <div class="row" class:hidden={!(page.account && page.oauth)} data-words="sign in again disconnect account">
        <div class="what">Account<small>Disconnect removes access and deletes what HyperMe cached from this account.</small></div>
        <span style="white-space:nowrap"><button onclick={() => onsignin(page.features)}>Sign in again</button> <button onclick={disconnect}>Disconnect</button></span>
      </div>
    </div>
  </div>
  <div class="rows-group">
    <h2>Permissions</h2>
    <div class="rows-card">
      <!-- Spec 232 R-33: an older account may read events but not add them until it signs in again;
           #668: one connected without mail may not read it; #990: one whose Drafts Google did not grant
           may not save drafts. The line's sheet opens with what is missing ticked; the app never asks
           on its own. -->
      {#each page.sign_in_lines as line (line.line)}
        <div class="row" data-words="sign in again add events calendar write read mail save drafts">
          <div class="what">{line.line}<small>Google adds the new access only with a new sign-in.</small></div>
          <button onclick={() => onsignin(line.features)}>Sign in</button>
        </div>
      {/each}
      {#each page.approvals as line, i (i)}
        {#if !line.action}
          <div class="row" data-words={WORDS}><div class="what"><small>{line.text}</small></div></div>
        {:else}
          {@const key = page.id + ' ' + line.server}
          <div class="row" data-words={WORDS}>
            <div class="what">{line.text}<small>{checking === key ? 'Checking…' : (reviewed.get(key) ?? '')}</small></div>
            <button disabled={checking === key} onclick={() => review(line.server)}>{line.action}</button>
          </div>
        {/if}
      {/each}
      {#each cleared as [key, text] (key)}
        <div class="row" data-words="review result"><div class="what"><small>{text}</small></div></div>
      {/each}
    </div>
  </div>
  <div class="rows-group">
    <h2>Calendar</h2>
    <div class="rows-card">
      <!-- Spec 232 R-26: events said with no calendar named go to this account. -->
      {#if page.account && page.default_events}
        <div class="row" data-words="default events calendar account">
          <div class="what">{page.default_events.label}<small>Events you say with no calendar named go to this account.</small></div>
          <input
            type="checkbox"
            aria-label={page.default_events.label}
            checked={page.default_events.on}
            onchange={(e) => commands.connectorsSetDefaultEvents(page.id, e.currentTarget.checked).then(refresh).catch(s.fail)}
          />
        </div>
      {/if}
    </div>
  </div>
  <div class="rows-group">
    <h2>Tickets</h2>
    <div class="rows-card">
      {#if page.account && page.tickets}
        <div class="row" data-words="ticket issue default repository">
          <div class="what">Tickets go to<small>“Hyper, create a ticket for this” uses this repository, as owner/name.</small></div>
          <input type="text" placeholder="owner/name" autocomplete="off" bind:value={defaultRepo} onchange={saveRepos} />
        </div>
        <div class="row" data-words="ticket issue other repositories">
          <div class="what">Other repositories<small>Say one by name: “…in mobile app”. Separate with commas. {repoState}</small></div>
          <input type="text" placeholder="owner/other, team/mobile-app" autocomplete="off" bind:value={otherRepos} onchange={saveRepos} />
        </div>
      {/if}
      {#if page.account && page.destination_label}
        <div class="row" data-words="ticket issue teams default team spoken name">
          <div class="what">
            Tickets go to<small
              >“Hyper, create a ticket for this in {name}” uses the default; say another {page.destination_label?.toLowerCase()} by
              its name. {teamState}</small
            >
          </div>
          <button onclick={loadTeams}>{teams.length ? 'Check for new teams' : 'Load teams'}</button>
        </div>
        {#each teams as t (t.id)}
          <div class="row team" data-words="ticket team {t.name} {t.said ?? ''}">
            <label class="what"
              ><span><input type="checkbox" class="ui-checkbox" bind:checked={t.use} onchange={saveTeams} /> {t.name}</span><small>{t.id}</small></label
            >
            <span class="team-controls">
              <input type="text" aria-label="Say {t.name} as" placeholder="Say it as" autocomplete="off" bind:value={t.said} onchange={saveTeams} />
              <label><input type="radio" name="default-team-{page.id}" value={t.id} bind:group={defaultTeam} onchange={() => ((t.use = true), saveTeams())} /> Default</label>
            </span>
          </div>
        {/each}
      {/if}
    </div>
  </div>
  <div class="rows-group">
    <h2>Tools{#if page.account || !page.tools_verified}<span class="note"
          >{#if page.account}For all your {name} accounts{/if}{page.account && !page.tools_verified ? ' · ' : ''}{#if !page.tools_verified}<span class="warn"
              >{page.account ? 'names' : 'Names'} not checked against the live server yet</span
            >{/if}</span
        >{/if}</h2>
    <div class="rows-card">
      {#each page.tools as t (t.name)}
        <div class="row tool" data-words="tool {t.name}{page.sync_off.some((off) => off.tool === t.name) ? ' sync off not updating read' : ''}">
          <div class="what">
            <code>{t.name}</code>
            <!-- #1362 (#745): beside the menu that fixes it, and in the row, so the search keeps both. -->
            {#each page.sync_off.filter((off) => off.tool === t.name) as off, i (i)}
              <p class="sync-off" class:stopped={off.stopped}>
                {#if off.stopped}
                  <svg aria-hidden="true" viewBox="0 0 16 16"><path d="M8 2.2 14.3 13.3H1.7Z" /><path d="M8 6.4v3.3M8 11.4v.1" /></svg>
                {/if}
                <span>{off.line}</span>
              </p>
            {/each}
          </div>
          <select
            aria-label={t.name}
            value={t.access}
            onchange={(e) => commands.connectorsSetTool(connector, t.name, e.currentTarget.value as ToolAccess).then(refresh).catch(s.fail)}
          >
            {#each ACCESS.filter(([value]) => value !== 'read' || t.read_allowed) as [value, title] (value)}<option {value}>{title}{value === t.default ? ' (default)' : ''}</option>{/each}
          </select>
        </div>
      {:else}
        <div class="row" data-words="tools"><div class="what faint">Tools appear after the first connection.</div></div>
      {/each}
    </div>
  </div>
  {#each page.requests as line, i (i)}
    <p class="usage" data-search data-words="requests quota today">{line}</p>
  {/each}
</div>

<style>
  h2 { margin: var(--space-6) 0 var(--space-2); font: 600 var(--text-headline) var(--font-system); }
  .note { margin-left: var(--space-2); font-size: var(--text-callout); font-weight: var(--weight-regular); text-transform: none; letter-spacing: normal; color: var(--color-label-secondary); }
  a.link { color: var(--color-accent-text); font-size: var(--text-callout); }
  .lead a.link { margin-left: var(--space-2); }
  .usage { margin: 0; font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  /* The menu's words on the name's line, with a warning under it or not. */
  .tool { align-items: baseline; }
  .tool .what { min-width: 0; }
  .tool code { overflow-wrap: anywhere; }
  .tool select { flex: none; }
  .sync-off { display: flex; align-items: flex-start; gap: var(--space-2); margin: var(--space-2) 0 0; font-size: var(--text-callout); color: var(--color-label-secondary); }
  .sync-off.stopped { padding: var(--space-2) var(--space-3); border-radius: var(--radius-control); background: var(--color-orange-soft); color: var(--color-label); }
  .sync-off svg { flex: none; width: var(--space-4); height: var(--space-4); fill: none; stroke: var(--color-orange-text); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
  .team-controls { display: flex; align-items: center; gap: var(--space-3); white-space: nowrap; }
  .team-controls label { display: flex; align-items: center; gap: var(--space-1); }
  .team .what span { display: flex; align-items: center; gap: var(--space-2); }
</style>
