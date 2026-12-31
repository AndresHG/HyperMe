<script lang="ts">
  // The Home window (docs/UX.md, "Home"; R-5, R-6): the sidebar and one section at a time, chosen
  // by the address's hash (`#history`, `#home/brief`). Settings opens as a sheet over it.
  import { onMount } from 'svelte';
  import { commands, on, tell, type HomeInfo, type Section } from '../lib/ipc';
  import { Sheet } from '../lib/ui';
  import Dictionary from './Dictionary.svelte';
  import History from './History.svelte';
  import { hold } from './player.svelte';
  import { stateOf, say } from './rows.svelte';
  import { closeSettings, openSettings, sheet } from './settings.svelte';
  import Sidebar from './Sidebar.svelte';
  import TodayPage from './TodayPage.svelte';

  let sections = $state<Section[]>([]);
  let info = $state<HomeInfo>({ history: true, dictionary: false, unknown_settings: 0, dictation_key: 'Fn' });
  let attention = $state(false);
  let ready = $state(false);
  // Spec 12, R-122: how many facts wait, for Home's line and the dot.
  let facts = $state(0);
  let hash = $state(location.hash);
  // A new value redraws the section from scratch (`home://refresh`).
  let generation = $state(0);
  // The generation the app asked for, not the user: Today does not count it as opened.
  let redrawn = $state(-1);
  let dictError = $state('');
  let scroller = $state<HTMLElement>();

  const route = $derived.by(() => {
    const [section = '', block] = hash.replace(/^#/, '').split('/');
    const id = sections.some((s) => s.id === section) ? section : 'home';
    return { id, block: block ?? null };
  });

  // Spec 391, R-29: `#chat/42` opens Chat at thread 42, the answer card's own thread; spec 1049
  // R-12: `#history/41` opens History at dictation 41.
  function blockId(block: string | null): number | null {
    const id = Number(block);
    return Number.isInteger(id) && id > 0 ? id : null;
  }

  // Rust reaches the sheet through these.
  const w = window as Window & {
    openSettings?: (s: string) => void;
    closeSettings?: () => void;
    openAt?: (target: string) => void;
    homeAsked?: () => void;
  };
  w.openSettings = openSettings;
  w.closeSettings = closeSettings;
  // ⌘O on an answer card (spec 391, R-29; review of PR 398): the section opens afresh at its
  // target even when the address already names it, as after the user went to another thread.
  w.openAt = (target: string) => {
    location.hash = target;
    hash = location.hash;
    generation++;
  };

  // The user asked for Home (the sidebar, ⌘1, the menu, a Dock click). On its own page already, it does
  // not open, so the look is said here, or the mark on Hyper would stay (spec 391, R-13).
  function homeAsked() {
    if (route.id === 'home' && !sheet.open) tell.blockViewed('today-again');
  }
  w.homeAsked = homeAsked;

  function onkeydown(e: KeyboardEvent) {
    // The sheet keeps the keyboard while it is open, as its frame once did.
    if (!e.metaKey || e.altKey || e.ctrlKey || sheet.open) return;
    // ⌘, opens Settings at the section closest to where you are (docs/UX.md).
    if (e.key === ',') {
      e.preventDefault();
      openSettings(route.id === 'history' ? 'privacy' : 'general');
      return;
    }
    const n = Number(e.key);
    const target = sections[n - 1];
    if (n >= 1 && n <= 9 && target) {
      e.preventDefault();
      if (target.id === 'home') homeAsked();
      location.hash = target.id;
    }
  }

  // ---- Events from the app (R-16, R-22) ----
  on('home://attention', (on) => (attention = on));
  // Only the section it names redraws: a command ending refreshes Commands, not the page you
  // are reading (#284).
  // Commands reloads its own rows in place, keeping its filter, search and open sheet; Calendar
  // likewise keeps the day shown (spec 232, R-19), and Meetings what is open or being edited.
  on('home://refresh', (target) => {
    if (target === route.id && target !== 'commands' && target !== 'calendar' && target !== 'meetings' && target !== 'knowledge') redrawn = ++generation;
  });
  // Spec 1293, R-22: while a meeting is recorded nothing plays here. With Meetings off it is not
  // listed, and nothing is asked.
  let asked = 0;
  async function readRecorded() {
    if (!sections.some((s) => s.id === 'meetings')) return;
    const mine = ++asked;
    try {
      const list = await commands.meetingsList();
      if (mine === asked) hold(list.some((m) => m.state === 'recording'));
    } catch {
      // It stays as it was; the next change asks again.
    }
  }
  on('home://refresh', (target) => {
    if (target === 'meetings') void readRecorded();
    if (target === 'knowledge') countFacts();
  });
  // A retry's progress on its row, wherever the row is (R-16).
  on('home://retry', ({ id, state, message }) => {
    const row = stateOf(id);
    if (state === 'working') {
      row.working = true;
      return;
    }
    row.working = false;
    if (state === 'done') {
      row.trace = undefined;
      say(id, 'Retried · new text copied');
    } else if (state === 'failed') {
      say(id, message ?? 'Failed', true);
    }
  });

  // Issue 516: the hints name the dictation key, which Settings may change; read it again when
  // Settings closes.
  let settingsWasOpen = false;
  $effect(() => {
    const open = sheet.open;
    if (settingsWasOpen && !open) commands.homeInfo().then((i) => (info.dictation_key = i.dictation_key));
    settingsWasOpen = open;
  });

  /** Never holds the page. */
  function countFacts() {
    commands.knowledgeWaiting().then((n) => (facts = n)).catch(() => {});
  }

  onMount(async () => {
    [info, sections] = await Promise.all([commands.homeInfo(), commands.homeSections()]);
    void readRecorded();
    attention = await commands.homeAttention();
    ready = true;
    countFacts();
    const pending = await commands.settingsPending();
    if (pending) openSettings(pending);
  });
</script>

<svelte:window {onkeydown} onhashchange={() => { hash = location.hash; redrawn = -1; }} />

<div id="titlebar" data-tauri-drag-region></div>
<Sidebar {sections} current={route.id} attention={attention || facts > 0} {homeAsked} dictationKey={info.dictation_key} />
<main id="main" bind:this={scroller}>
  {#if info?.unknown_settings}
    <!-- #327: settings a newer HyperMe (or a typo far from any real name) wrote; kept, ignored. -->
    <p class="config-note" id="config-note" role="status">
      config.toml has {info.unknown_settings === 1 ? 'a setting' : `${info.unknown_settings} settings`} this version doesn't know.
      {info.unknown_settings === 1 ? 'It is' : 'They are'} kept in the file and ignored.
      <button class="link" onclick={() => openSettings('setup')}>Show</button>
    </p>
  {/if}
  {#if ready && scroller}
    {#key `${route.id}/${route.block}/${generation}`}
      {#if route.id === 'history'}
        <History {info} {scroller} at={blockId(route.block)} />
      {:else if route.id === 'commands'}
        <!-- #231: its own chunk, fetched the first time Commands opens. -->
        {#await import('./Commands.svelte') then { default: Commands }}
          <Commands {info} />
        {/await}
      {:else if route.id === 'chat'}
        <!-- Spec 271: its own chunk, fetched the first time Chat opens, like Insights. -->
        {#await import('./Chat.svelte') then { default: Chat }}
          <Chat thread={blockId(route.block)} dictationKey={info.dictation_key} />
        {/await}
      {:else if route.id === 'insights'}
        <!-- Spec 235: its own chunk, fetched the first time Insights opens (R-18). -->
        {#await import('./Insights.svelte') then { default: Insights }}
          <Insights />
        {/await}
      {:else if route.id === 'calendar'}
        <!-- Spec 232: its own chunk, fetched the first time Calendar opens. -->
        {#await import('./Calendar.svelte') then { default: Calendar }}
          <Calendar />
        {/await}
      {:else if route.id === 'meetings'}
        <!-- Spec 1293: its own chunk; listed only where the Mac can have meetings (home.rs `sections`). -->
        {#await import('./Meetings.svelte') then { default: Meetings }}
          <Meetings id={route.block} />
        {/await}
      {:else if route.id === 'knowledge'}
        <!-- Spec 12: its own chunk, fetched the first time Knowledge opens. -->
        {#await import('./Knowledge.svelte') then { default: Knowledge }}
          <Knowledge changed={countFacts} />
        {/await}
      {:else if route.id === 'dictionary'}
        <!-- Spec 93, D4: the Dictionary page lives only here, as in Wispr Flow (V0.1 redesign). -->
        <section id="page-dictionary" aria-label="Dictionary">
          <header>
            <div>
              <h1>Dictionary</h1>
              <p class="lead">Words HyperMe should always get right. Turn on "Correct a misspelling" to fix a word that keeps coming out wrong.</p>
            </div>
          </header>
          <p class="dict-error" id="dict-error" role="alert">{dictError}</p>
          <Dictionary say={(m) => (dictError = m)} />
        </section>
      {:else}
        <TodayPage {facts} block={route.block} redrawn={generation === redrawn} />
      {/if}
    {/key}
  {/if}
</main>
<Sheet bind:open={() => sheet.open, (open) => !open && closeSettings()} label="Settings">
  <!-- Its own chunk, fetched the first time Settings opens (R-10). -->
  {#await import('../settings/Settings.svelte') then { default: Settings }}
    <Settings />
  {/await}
</Sheet>

<style>
  .dict-error { color: var(--color-red); margin: var(--space-2) 0 0; }
  .config-note { margin: 0 0 var(--space-3); color: var(--color-label-secondary); font-size: var(--text-subheadline); }
  .config-note .link { border: 0; background: none; padding: 0; font: inherit; color: var(--color-accent-text); cursor: pointer; }
  .dict-error:empty { display: none; }
</style>
