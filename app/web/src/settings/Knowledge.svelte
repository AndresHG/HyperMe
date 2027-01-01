<script lang="ts">
  // Settings, Knowledge (specs/12-knowledge-base/learned.md, R-115 to R-117; docs/ux/learned-page.html):
  // the folder, the model and the limit of learning by itself, and the one place that says where Hyper
  // learns from. Only Chat has a switch; the other rows are words, with nothing behind them.
  import { tick } from 'svelte';
  import { commands, type KnowledgeSettings, type LearningChange } from '../lib/ipc';
  import { Button } from '../lib/ui';
  import { useSettings } from './state.svelte';

  let { on }: { on: boolean } = $props();
  const s = useSettings();

  let view = $state<KnowledgeSettings | null>(null);
  // The last look failed: then the page does not say that learning is off.
  let unread = $state(false);
  let model = $state<HTMLSelectElement>();
  let month_usd = $state<HTMLInputElement>();
  let chat = $state<HTMLInputElement>();
  let typing = false;

  // The controls show what is saved, after a change that was refused too. What he is typing stays.
  async function restore() {
    await tick();
    if (model) model.value = id(view?.model);
    if (chat) chat.checked = view?.chat === 'on';
    if (month_usd && !typing) month_usd.value = view?.month_usd != null ? money(view.month_usd) : '';
  }
  // Only the newest look counts.
  let looks = 0;
  async function look() {
    const mine = ++looks;
    try {
      const now = await commands.knowledgeSettings();
      if (mine !== looks) return;
      // Its error is over; another's stays.
      if (unread) s.error = '';
      [view, unread] = [now, false];
    } catch (e) {
      if (mine !== looks) return;
      unread = true;
      s.fail(e);
    }
    await restore();
  }
  // Read on each visit: Keep chats is on another page, and learning may have stopped by itself.
  $effect(() => {
    void on;
    void look();
  });
  // Changes are written in the order he made them, and then the page is read again, refused or not.
  let waiting = 0;
  let writes = Promise.resolve();
  function set(change: LearningChange) {
    waiting++;
    looks++;
    writes = writes.then(async () => {
      try {
        await commands.knowledgeSettingsSet(change);
        s.error = '';
      } catch (e) {
        s.fail(e);
        // Before the look, which may wait for a slow folder.
        if (waiting === 1) void restore();
      }
      if (--waiting === 0) void look();
    });
  }

  const id = (m: { provider: string; model: string } | null | undefined) => (m ? JSON.stringify([m.provider, m.model]) : '');
  const listed = $derived(view?.models.some((m) => id(m) === id(view!.model)));
  function choose(value: string) {
    const [provider, model] = JSON.parse(value);
    set({ set: 'model', provider, model });
  }

  const money = (usd: number) => `$${usd.toFixed(2)}`;
  function limit(e: Event & { currentTarget: HTMLInputElement }) {
    typing = false;
    const text = e.currentTarget.value.replace('$', '').replace(',', '.').trim();
    const usd = text === '' ? null : Number(text);
    if (usd === null || usd > 0) return set({ set: 'month', usd });
    void restore();
    s.error = 'Write the limit in dollars, such as 3.';
  }

  // Months are counted in UTC, as what was spent is.
  const month = (more: number) => {
    const now = new Date();
    return new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() + more, 1)).toLocaleDateString('en-GB', { month: 'long', timeZone: 'UTC' });
  };
  const spent = $derived.by(() => {
    if (view && view.spent_usd === null) return 'What was spent could not be read. ';
    const cost = view?.spent_usd ?? 0;
    return view?.month_usd != null || cost > 0 ? `${money(cost)} spent in ${month(0)}. ` : 'In dollars. ';
  });
  const ready = $derived(view?.chat === 'on' || view?.chat === 'off');
  const name = $derived(view?.model?.provider_name ?? '');
  const NONE = 'None of your providers can do it yet. Add a key in Language model first.';
  const none = $derived(view?.models.length === 0);
  const FIRST = $derived<Record<string, string>>({
    no_model: none ? NONE : 'Choose a model and a limit first.',
    no_limit: 'Choose a model and a limit first.',
    model_gone: none ? NONE : 'The model above cannot be used any more. Choose another first.',
    no_chats: 'Your chats are not kept, so there is nothing to learn from. Turn on Keep chats in Privacy first.',
  });
  const STOPPED = $derived<Record<string, string>>({
    month: `Too little is left of this month’s limit for another read. Learning starts again on 1 ${month(1)}, or with a higher limit.`,
    too_low: 'The limit is less than one read may cost, so Hyper learns nothing. Choose a higher one.',
    day: 'Today’s reads are used up. Learning starts again tomorrow.',
    refused: `${name} refused the key last time, or its own limit was reached. Hyper tries again after your next question.`,
    no_key: `${name} has no key, so Hyper learns nothing. Add it in Language model.`,
  });

  function turn(e: Event & { currentTarget: HTMLInputElement }) {
    const m = view?.model;
    if (!e.currentTarget.checked) set({ set: 'chat_off' });
    else if (m) set({ set: 'chat_on', provider: m.provider, model: m.model });
  }
</script>

<section id="knowledge" class:on>
  <h1>Knowledge</h1>
  <p class="lead">Pages in a folder on this Mac, that you can open and edit.</p>
  <div class="rows-card">
    <div class="row" data-words="knowledge folder finder pages files">
      <div class="what">Folder<small>{view?.folder ?? ''}{view && !view.made ? '. It is made with the first thing Hyper keeps.' : ''}</small
        >{#if view?.synced}<small class="warn"
            >This folder is in {view.synced}, so your facts may be copied there, private ones and HyperMe's log included. Anyone or any app with access to that account can read them.</small
          >{/if}</div>
      <Button size="small" disabled={!view?.made} onclick={() => commands.knowledgeReveal().catch(s.fail)}>Show in Finder</Button>
    </div>
  </div>
  <div class="rows-group">
    <h2>Learning by itself</h2>
    <div class="rows-card">
      <div class="row" data-words="knowledge learning model provider">
        <div class="what">
          Model<small
            >Reads what is turned on below, and writes down the facts.</small
          >
        </div>
        <select class="ui-field" aria-label="Learning model" bind:this={model} onchange={(e) => choose(e.currentTarget.value)}>
          {#if !view?.model}<option value="" disabled>Choose one</option>{/if}
          {#if view?.model && !listed}<option value={id(view.model)} disabled>{view.model.provider_name} {view.model.model} (cannot be used)</option>{/if}
          {#each view?.models ?? [] as m (id(m))}<option value={id(m)}>{m.provider_name} {m.model}</option>{/each}
        </select>
      </div>
      <div class="row" data-words="knowledge learning monthly limit dollars cost spent">
        <div class="what">Monthly limit<small>{spent}Learning stops when {spent.startsWith('In') ? 'it' : 'the limit'} is reached, until the next month.</small></div>
        <input
          type="text" class="ui-field limit" inputmode="decimal" placeholder="$" aria-label="Monthly limit in dollars" autocomplete="off"
          bind:this={month_usd} oninput={() => (typing = true)} onchange={limit}
        />
      </div>
    </div>
  </div>
  <div class="rows-group">
    <h2>Learns from</h2>
    <div class="rows-card">
      <div class="row" data-words="knowledge learns from chat questions">
        <div class="what">
          Chat<small
            >{#if unread}Hyper could not read whether this is on.{:else if ready}When a chat names somebody or something Hyper knows, all your questions in it go to {name}, private matters too, with what
              Hyper knows about them and about you, except what is marked private. Only chats that begin from now on. What comes of it waits for your
              yes.{:else}{FIRST[view?.chat ?? ''] ?? ''}{/if}</small
          >{#if view?.stopped && !unread}<small class="warn">{STOPPED[view.stopped]}</small>{/if}
        </div>
        {#if !unread}<input type="checkbox" aria-label="Learn from Chat" bind:this={chat} disabled={!ready} onchange={turn} />{/if}
      </div>
      {#each [['Meetings', 'Hyper does not read your meetings to learn.'], ['Mail', 'Hyper does not read your mail to learn.'], ['To-dos', 'Hyper does not read your to-dos to learn.']] as [source, says] (source)}
        <div class="row not-yet" data-words="knowledge learns from">
          <div class="what"><span class="faint">{source}</span><small>{says}</small></div>
          <span class="tag">Not yet</span>
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  h2 {
    margin: var(--space-5) 0 var(--space-2); font: 600 var(--text-subheadline) var(--font-system); letter-spacing: 0.06em;
    text-transform: uppercase; color: var(--color-label-secondary);
  }
  .limit { width: 72px; min-width: 0; }
  .what .warn { color: var(--color-orange-text); }
  .tag, select, input { flex: none; }
</style>
