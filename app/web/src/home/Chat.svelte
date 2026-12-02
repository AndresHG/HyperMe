<script lang="ts">
  // Chat (spec 271, R-8 to R-13, R-18, R-20; docs/ux/chat.svg): spoken and typed questions as
  // short threads. The list on the left, newest first by day, with search; the open thread on
  // the right, its answers as plain text with links (never HTML), and a field for a follow-up,
  // which also takes a dictation (hold fn while it has focus: the words go in the field).
  import { onMount } from 'svelte';
  import { commands, on, type ChatInfo, type ChatThread, type ChatTurn } from '../lib/ipc';
  import { Button, Menu, type MenuItem } from '../lib/ui';
  import { dayLabel, timeFormat } from './format';
  import Icon from './Icon.svelte';
  import { openSettings } from './settings.svelte';

  // The thread to open first (spec 391, R-29): an answer card's own, else the newest.
  let { thread = null }: { thread?: number | null } = $props();
  const MAX_TURNS = 20;
  let info = $state<ChatInfo | null>(null);
  let threads = $state<ChatThread[]>([]);
  let query = $state('');
  let open = $state<number | null>(null);
  let turns = $state<ChatTurn[]>([]);
  let draft = $state('');
  // The answer streaming from this page, and the thread it belongs to (null until a new
  // question's thread is known): shown only in that thread (review of PR 348).
  let asking = $state<{ thread: number | null; question: string; text: string } | null>(null);
  let announce = $state('');
  let loads = 0;
  let error = $state('');
  let confirmDelete = $state(false);
  let models = $state<MenuItem[]>([]);
  let menuOpen = $state(false);
  let menuAt = $state({ x: 0, y: 0 });
  let field = $state<HTMLTextAreaElement>();

  const days = $derived.by(() => {
    const groups: { label: string; items: ChatThread[] }[] = [];
    for (const t of threads) {
      const label = dayLabel(t.updated_ms);
      if (groups.at(-1)?.label !== label) groups.push({ label, items: [] });
      groups.at(-1)!.items.push(t);
    }
    return groups;
  });
  const full = $derived(turns.length >= MAX_TURNS);

  async function load() {
    // A slower earlier search never overwrites a newer one.
    const mine = ++loads;
    try {
      const found = query.trim() ? await commands.chatSearch(query, null, 200) : await commands.chatThreads(null, 200);
      if (mine === loads) threads = found;
      error = '';
    } catch (e) {
      if (mine === loads) error = String(e);
    }
  }

  async function show(id: number | null) {
    // Letting go of a thread: with Keep chats off it goes (R-20).
    if (open !== null && open !== id) await commands.chatClose(open).catch(() => {});
    open = id;
    confirmDelete = false;
    turns = id === null ? [] : await commands.chatTurns(id).catch(() => []);
    field?.focus();
  }

  async function send() {
    const question = draft.trim();
    if (!question || asking || full) return;
    draft = '';
    const from = open;
    asking = { thread: from, question, text: '' };
    announce = '';
    try {
      const id = await commands.chatAsk(from, question);
      announce = 'Answer ready';
      await load();
      // Back to the thread only if the user is still there.
      if (open === from) await show(id);
    } catch (e) {
      error = String(e);
      draft = question;
    } finally {
      asking = null;
    }
  }

  async function regenerate(model: string | null) {
    if (open === null || asking) return;
    const last = turns.at(-1);
    const from = open;
    asking = { thread: from, question: last?.question ?? '', text: '' };
    announce = '';
    try {
      const id = await commands.chatRegenerate(from, model);
      announce = 'Answer ready';
      await load();
      if (open === from) await show(id);
    } catch (e) {
      error = String(e);
      await show(open);
    } finally {
      asking = null;
    }
  }

  async function switchModel(e: MouseEvent) {
    if (!info) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menuAt = { x: rect.left, y: rect.bottom + 4 };
    const menu = await commands.modelsList(info.provider).catch(() => null);
    models = (menu?.models ?? []).map((m) => ({ id: m, label: m === info?.model ? `${m} (default)` : m }));
    menuOpen = models.length > 0;
  }

  async function remove() {
    if (open === null) return;
    await commands.chatCancel().catch(() => {});
    await commands.chatDelete(open).catch((e) => (error = String(e)));
    open = null;
    confirmDelete = false;
    await load();
    await show(threads[0]?.id ?? null);
  }

  /** Plain text with its links: never HTML (R-18). */
  function pieces(text: string): { text: string; href?: string }[] {
    const out: { text: string; href?: string }[] = [];
    let at = 0;
    for (const m of text.matchAll(/https?:\/\/[^\s<>"')\]]+/g)) {
      if (m.index > at) out.push({ text: text.slice(at, m.index) });
      out.push({ text: m[0], href: m[0] });
      at = m.index + m[0].length;
    }
    if (at < text.length) out.push({ text: text.slice(at) });
    return out;
  }

  function fieldKeys(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    }
  }

  function pageKeys(e: KeyboardEvent) {
    if (e.metaKey && e.key.toLowerCase() === 'n') {
      e.preventDefault();
      show(null);
    }
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function searched() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(load, 120);
  }

  onMount(() => {
    commands.chatInfo().then((i) => (info = i)).catch(() => {});
    // An answer card's thread (spec 391, R-29); one no longer listed (deleted, or past the
    // newest 200) opens the newest, as before.
    load().then(() => show(threads.some((t) => t.id === thread) ? thread : (threads[0]?.id ?? null)));
    // An answer opened here from its card while it streamed has finished: read it again.
    const offDone = on('home://refresh', (target) => {
      if (open !== null && target === `chat/${open}` && !asking) {
        load();
        commands.chatTurns(open).then((t) => (turns = t)).catch(() => {});
      }
    });
    const off = on('chat://progress', ([thread, text]) => {
      if (!asking) return;
      if (asking.thread === null) asking = { ...asking, thread };
      else if (asking.thread !== thread) return;
      asking = { ...asking, text };
    });
    return () => {
      off.then((u) => u());
      offDone.then((u) => u());
      clearTimeout(searchTimer);
      // Leaving the page stops its answer and lets go of its thread (review of PR 348).
      if (asking) commands.chatCancel().catch(() => {});
      if (open !== null) commands.chatClose(open).catch(() => {});
    };
  });
</script>

<svelte:window onkeydown={pageKeys} />

<section id="chat" aria-labelledby="chat-title">
  <header>
    <div>
      <h1 id="chat-title">Chat</h1>
      <p class="lead">Your questions to Hyper and their answers.</p>
    </div>
    <label class="search" id="chat-search">
      <Icon name="search" size={14} stroke={1.5} />
      <input bind:value={query} oninput={searched} type="search" placeholder="Search chats" aria-label="Search chats" autocomplete="off" />
    </label>
    <Button onclick={() => show(null)}>New question</Button>
  </header>
  {#if info && !info.keep_chats}
    <p class="note" id="chat-not-kept" role="status">
      Chats are not kept. <button class="link" onclick={() => openSettings('privacy')}>Change in Privacy</button>
    </p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="panes">
    <nav class="threads" aria-label="Chats">
      {#each days as day (day.label)}
        <h2>{day.label}</h2>
        {#each day.items as t (t.id)}
          <button class="thread" class:on={t.id === open} onclick={() => show(t.id)}>
            <span class="q">{t.question}</span>
            <span class="time">{timeFormat.format(t.updated_ms)}</span>
          </button>
        {/each}
      {:else}
        <p class="empty">{query.trim() ? 'No chat holds those words.' : 'Ask Hyper a question, or type one here.'}</p>
      {/each}
    </nav>
    <div class="thread-view">
      <div class="turns">
        {#each turns as t, i (t.id)}
          <div class="turn">
            <p class="question">{t.question}</p>
            {#if t.state === 'failed'}
              <p class="answer failed">{t.message ?? 'The answer failed'}</p>
            {:else}
              <p class="answer">{#each pieces(t.answer ?? '') as p, k (k)}{#if p.href}<a href={p.href} onclick={(e) => { e.preventDefault(); commands.chatOpenLink(p.href ?? '').catch((why) => (error = String(why))); }}>{p.text}</a>{:else}{p.text}{/if}{/each}</p>
            {/if}
            <div class="actions">
              {#if t.answer}<Button size="small" variant="borderless" onclick={() => navigator.clipboard.writeText(t.answer ?? '')}>Copy</Button>{/if}
              {#if i === turns.length - 1}
                <Button size="small" variant="borderless" onclick={() => regenerate(null)}>Regenerate</Button>
                <Button size="small" variant="borderless" onclick={switchModel}>Switch model…</Button>
              {/if}
            </div>
          </div>
        {/each}
        {#if asking && (asking.thread === open || (asking.thread === null && open === null))}
          <div class="turn pending" aria-busy={!asking.text || undefined}>
            <p class="question">{asking.question}</p>
            <p class="answer" class:thinking={!asking.text}>{asking.text || 'Thinking…'}</p>
          </div>
        {/if}
      </div>
      <p class="sr" aria-live="polite">{announce}</p>
      <div class="ask">
        {#if full}
          <p class="note">Start a new question to keep going</p>
        {:else}
          <textarea
            bind:this={field}
            bind:value={draft}
            onkeydown={fieldKeys}
            rows="2"
            placeholder={open === null ? 'Ask a question' : 'Ask a follow-up'}
            aria-label={open === null ? 'Ask a question' : 'Ask a follow-up'}
          ></textarea>
        {/if}
        {#if open !== null}
          <span class="delete">
            {#if confirmDelete}
              <Button size="small" onclick={remove}>Delete chat</Button>
              <Button size="small" variant="borderless" onclick={() => (confirmDelete = false)}>Keep</Button>
            {:else}
              <Button size="small" variant="borderless" onclick={() => (confirmDelete = true)}>Delete…</Button>
            {/if}
          </span>
        {/if}
      </div>
    </div>
  </div>
  <Menu items={models} bind:open={menuOpen} x={menuAt.x} y={menuAt.y} label="Switch model" onpick={(id) => regenerate(id)} />
</section>

<style>
  #chat { display: flex; flex-direction: column; height: 100%; }
  header { display: flex; align-items: flex-start; gap: var(--space-3); margin-bottom: var(--space-4); }
  header > div { flex: 1; }
  .search { display: flex; align-items: center; gap: var(--space-2); width: 220px; flex: none; padding: var(--space-2) var(--space-3); border: 1px solid var(--color-separator); border-radius: var(--radius-control); background: var(--color-content-bg); color: var(--color-label-secondary); }
  .search:focus-within { border-color: var(--color-accent); box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-accent) 22%, transparent); }
  .search input { border: 0; outline: none; background: transparent; color: var(--color-label); font: inherit; flex: 1; min-width: 0; }
  .note { color: var(--color-label-secondary); margin: 0 0 var(--space-3); }
  .link { border: 0; background: none; color: var(--color-accent-text); font: inherit; padding: 0; cursor: pointer; }
  .panes { display: flex; gap: var(--space-4); flex: 1; min-height: 0; }
  .threads { width: 240px; flex: none; overflow-y: auto; }
  h2 { font-size: var(--text-subheadline); color: var(--color-label-secondary); margin: var(--space-3) 0 var(--space-1); font-weight: 600; }
  .thread { display: flex; gap: var(--space-2); width: 100%; text-align: left; border: 0; background: none; padding: var(--space-2); border-radius: var(--radius-control); color: var(--color-label); font: inherit; cursor: default; }
  .thread:hover { background: var(--color-fill); }
  .thread.on { background: var(--color-accent-selected); }
  .thread .q { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .thread .time { color: var(--color-label-tertiary); font-size: var(--text-subheadline); }
  .thread-view { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .turns { flex: 1; overflow-y: auto; }
  .turn { padding: var(--space-3) 0; border-bottom: 1px solid var(--color-separator); }
  .question { font-weight: 600; margin: 0 0 var(--space-1); }
  .answer { margin: 0; white-space: pre-line; overflow-wrap: anywhere; line-height: 1.45; }
  .answer.failed, .answer.thinking { color: var(--color-label-secondary); }
  .actions { display: flex; gap: var(--space-1); margin-top: var(--space-1); }
  .ask { display: flex; align-items: flex-end; gap: var(--space-2); padding-top: var(--space-3); }
  textarea { flex: 1; resize: none; font: inherit; padding: var(--space-2) var(--space-3); border: 1px solid var(--color-separator); border-radius: var(--radius-control); background: var(--color-content-bg); color: var(--color-label); }
  textarea:focus { outline: none; border-color: var(--color-accent); }
  .delete { display: flex; gap: var(--space-1); flex: none; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); margin: 0; }
</style>
