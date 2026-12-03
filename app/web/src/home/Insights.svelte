<script lang="ts">
  // Home → Insights (specs/235-insights, R-7 to R-16): usage stats counted on this Mac. Every
  // number comes from one command, `insights` (R-15); the grid and bars are plain elements drawn
  // from the tokens, no charting library (R-13). Behind the 0.2 preview switch: the section is
  // listed only with it on.
  import { onDestroy, onMount } from 'svelte';
  import { commands, on, type InsightsView } from '../lib/ipc';
  import { Button, Card } from '../lib/ui';
  import { duration, LOCALE } from '../lib/format';

  let view = $state<InsightsView | null>(null);
  let page = $state(0);
  let failed = $state('');
  let confirmReset = $state(false);
  // The cell the detail line describes: hovered, or chosen with the arrow keys.
  let chosen = $state(-1);
  let hovered = $state(-1);

  const n = (v: number) => v.toLocaleString(LOCALE);

  // Today's local date, `YYYY-MM-DD`: days after it are hidden in the grid. Read again on each
  // load, so the grid is right after midnight.
  function localToday(): string {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  }
  let today = $state(localToday());

  // Each load is numbered; an answer that arrives after a newer load started, or for a page no
  // longer shown, is dropped (a quick ‹ then a refresh must not bring the old page back).
  let latest = 0;
  async function load() {
    const mine = ++latest;
    const asked = page;
    try {
      const answer = await commands.insights(asked);
      if (mine !== latest || asked !== page) return;
      view = answer;
      today = localToday();
      failed = '';
    } catch (e) {
      if (mine === latest) failed = String(e);
    }
  }

  // R-16: refresh on the history's push event, at most once a second.
  let last = 0;
  let pending: ReturnType<typeof setTimeout> | undefined;
  function refresh() {
    if (pending) return;
    const wait = Math.max(0, 1000 - (Date.now() - last));
    pending = setTimeout(() => {
      pending = undefined;
      last = Date.now();
      load();
    }, wait);
  }
  const stop = on('home://changed', refresh);
  onMount(() => {
    last = Date.now();
    load();
  });
  onDestroy(() => {
    clearTimeout(pending);
    stop.then((off) => off());
  });

  function go(to: number) {
    page = to;
    chosen = -1;
    load();
  }

  async function reset() {
    confirmReset = false;
    await commands.insightsReset().catch((e) => (failed = String(e)));
    page = 0;
    await load();
  }

  // ---- The grid (R-8): 26 columns of weeks, Monday at the top, five shades of words ----
  const dateFormat = new Intl.DateTimeFormat(LOCALE, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' });
  const monthFormat = new Intl.DateTimeFormat(LOCALE, { month: 'short', timeZone: 'UTC' });
  const asDate = (day: string) => new Date(day + 'T00:00:00Z');
  /** Wispr Flow's bands of daily words: 0, 1 to 249, 250 to 499, 500 to 749, 750 and more. */
  const level = (words: number) => (words === 0 ? 0 : Math.min(4, Math.floor(words / 250) + 1));

  type Cell = InsightsView['grid'][number];
  function label(c: Cell): string {
    const parts = [dateFormat.format(asDate(c.day)), `${n(c.words)} ${c.words === 1 ? 'word' : 'words'}`];
    if (c.commands) parts.push(`${n(c.commands)} ${c.commands === 1 ? 'command' : 'commands'}`);
    if (c.top_app) parts.push(`most in ${c.top_app}`);
    return parts.join(', ');
  }
  const detail = $derived.by(() => {
    const at = hovered >= 0 ? hovered : chosen;
    const cell = view && at >= 0 ? view.grid[at] : null;
    return cell ? label(cell) : 'Hover over a day, or use the arrow keys, to see it.';
  });
  // A month's name over the first week that starts in it.
  const months = $derived.by(() => {
    if (!view) return [];
    const out: { week: number; name: string }[] = [];
    for (let w = 0; w < view.grid.length / 7; w++) {
      const monday = view.grid[w * 7];
      if (!monday) break;
      const d = asDate(monday.day);
      if (w === 0 || d.getUTCDate() <= 7) out.push({ week: w, name: monthFormat.format(d) });
    }
    // A name too close to the one before would overlap it.
    return out.filter((m, i) => i === 0 || m.week - (out[i - 1]?.week ?? 0) >= 3);
  });

  function keys(e: KeyboardEvent) {
    if (!view) return;
    const last = view.grid.length - 1;
    const moves: Record<string, number> = { ArrowUp: -1, ArrowDown: 1, ArrowLeft: -7, ArrowRight: 7 };
    const move = moves[e.key];
    if (move === undefined) return;
    e.preventDefault();
    const from = chosen >= 0 ? chosen : last;
    chosen = Math.max(0, Math.min(last, from + move));
  }

  // ---- Commands (R-8): the six outcomes of spec 27, R-28, with the Commands page's words ----
  const outcomeClass: Record<string, string> = {
    Done: 'done', Confirmed: 'confirmed', Dropped: 'dropped', Undone: 'undone', Failed: 'failed', 'Took too long': 'late',
  };
  const commandsWeek = $derived(view ? view.outcomes.reduce((s, o) => s + o.week, 0) : 0);
  const commandsAll = $derived(view ? view.outcomes.reduce((s, o) => s + o.all, 0) : 0);
  const topMax = $derived(view?.top_apps[0]?.words ?? 0);
</script>

<section id="insights" aria-labelledby="insights-title">
  <header>
    <div>
      <h1 id="insights-title">Insights</h1>
      <p class="lead">How you use HyperMe.</p>
    </div>
  </header>
  {#if failed}<p class="failed" role="alert">{failed}</p>{/if}
  {#if view}
    <div class="tiles">
      <Card id="tile-words"><div class="tile">
        <h2>Words</h2>
        {#if view.words_all}
          <b>{n(view.words_week)}</b><small>this week · {n(view.words_all)} all time</small>
        {:else}<small class="empty">Your first dictation shows here</small>{/if}
      </div></Card>
      <Card id="tile-saved"><div class="tile">
        <h2>Time saved</h2>
        {#if view.words_all}
          <b>{duration(view.seconds_saved_week)}</b><small>this week · {duration(view.seconds_saved_all)} all time</small>
        {:else}<small class="empty">Shows after your first dictation</small>{/if}
      </div></Card>
      <Card id="tile-speed"><div class="tile">
        <h2>Speaking speed</h2>
        {#if view.speaking_speed !== null && view.speaking_speed !== undefined}
          <b>{n(view.speaking_speed)} wpm</b><small>last 30 days</small>
        {:else}<small class="empty">Shows after 200 words</small>{/if}
      </div></Card>
      <Card id="tile-streak"><div class="tile">
        <h2>Streak</h2>
        {#if view.streak_longest}
          <b>{view.streak_current} {view.streak_current === 1 ? 'day' : 'days'}</b><small>longest {view.streak_longest}</small>
        {:else}<small class="empty">Dictate today to start one</small>{/if}
      </div></Card>
    </div>
    <p class="note">Counted on this Mac. Nothing is sent.</p>

    <div class="block" id="activity">
      <div class="block-head">
        <h2>Activity</h2>
        <span class="pages">
          <Button size="small" variant="borderless" aria-label="26 weeks earlier" disabled={!view.earlier} onclick={() => go(page + 1)}>‹</Button>
          <span>26 weeks</span>
          <Button size="small" variant="borderless" aria-label="26 weeks later" disabled={page === 0} onclick={() => go(page - 1)}>›</Button>
        </span>
      </div>
      <Card><div class="body activity">
        <div class="months" aria-hidden="true">
          {#each months as m (m.week)}<span style:grid-column="{m.week + 1} / span {Math.min(3, 26 - m.week)}">{m.name}</span>{/each}
        </div>
        <div class="grid-row">
          <div class="weekdays" aria-hidden="true"><span>Mon</span><span></span><span>Wed</span><span></span><span>Fri</span><span></span><span></span></div>
          <!-- One tab stop for 182 days: the arrow keys move between the labelled cells and the
               line below reads the chosen one out. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
          <div class="grid" role="group" aria-label="Words per day, 26 weeks" tabindex="0" onkeydown={keys} onblur={() => (chosen = -1)}>
            {#each view.grid as cell, i (cell.day)}
              <span
                class="cell l{level(cell.words)}"
                class:chosen={i === chosen}
                class:future={cell.day > today}
                role="img"
                aria-label={label(cell)}
                onmouseenter={() => (hovered = i)}
                onmouseleave={() => (hovered = -1)}
              ></span>
            {/each}
          </div>
        </div>
        <p class="detail" aria-live="polite">{detail}</p>
      </div></Card>
    </div>

    <div class="pair">
      <div class="block" id="commands-block">
        <h2>Commands and questions</h2>
        <Card><div class="body">
          {#if commandsAll}
            <a class="figure" href="#commands" id="open-commands"><b>{n(commandsWeek)}</b><small>commands this week · {n(commandsAll)} all time</small></a>
            <div class="bar" role="img" aria-label={view.outcomes.map((o) => `${o.label}: ${n(o.all)}`).join(', ')}>
              {#each view.outcomes.filter((o) => o.all > 0) as o (o.label)}
                <span class="seg {outcomeClass[o.label]}" style:flex-grow={o.all} title="{o.label}: {n(o.all)}"></span>
              {/each}
            </div>
            <ul class="legend">
              {#each view.outcomes as o (o.label)}
                <li><i class="seg {outcomeClass[o.label]}"></i>{o.label} {n(o.all)}</li>
              {/each}
            </ul>
          {:else}<p class="empty">Your first command shows here</p>{/if}
          {#if view.questions_all}
            <a class="line" href="#chat" id="open-chat">{n(view.questions_week)} {view.questions_week === 1 ? 'question' : 'questions'} asked this week · {n(view.questions_all)} all time</a>
          {:else}<p class="empty">Your first question shows here</p>{/if}
        </div></Card>
      </div>
      <div class="block" id="tasks-block">
        <h2>Tasks and fixes</h2>
        <Card><div class="body">
          {#if view.tasks_all}
            <p class="figure"><b>{n(view.tasks_week)}</b><small>tasks done this week · {n(view.tasks_all)} all time</small></p>
          {:else}<p class="empty">Your first done task shows here</p>{/if}
          {#if view.replacements_week || view.cleanup_words_week}
            <p class="figure"><b>{n(view.replacements_week)}</b><small>dictionary fixes · {n(view.cleanup_words_week)} words tidied by cleanup, this week</small></p>
          {:else}<p class="empty">Fixes this week show here</p>{/if}
        </div></Card>
      </div>
    </div>

    <div class="block" id="apps-block">
      <div class="block-head"><h2>Top apps</h2><small>last 30 days</small></div>
      <Card><div class="body">
        {#if view.top_apps.length}
          <ul class="apps">
            {#each view.top_apps as a (a.app)}
              <li>
                <span class="app">{a.app}</span>
                <span class="track" role="img" aria-label="{a.app}: {n(a.words)} words"><span class="fill" style:width="{(a.words / topMax) * 100}%"></span></span>
                <span class="count">{n(a.words)}</span>
              </li>
            {/each}
          </ul>
        {:else}<p class="empty">The apps you dictate into show here</p>{/if}
      </div></Card>
    </div>

    <div class="reset">
      {#if confirmReset}
        <span>Delete every count on this page? History and chats stay.</span>
        <Button size="small" onclick={reset}>Reset stats</Button>
        <Button size="small" variant="borderless" onclick={() => (confirmReset = false)}>Keep</Button>
      {:else}
        <Button size="small" id="reset-stats" onclick={() => (confirmReset = true)}>Reset stats</Button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .failed { color: var(--color-red-text); }
  .tiles { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--space-3); }
  .tile { padding: var(--space-3) var(--space-4); display: flex; flex-direction: column; gap: var(--space-1); min-height: 76px; }
  .tiles b { font: var(--weight-bold) var(--text-title1) var(--font-system); }
  small { font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .empty { color: var(--color-label-secondary); font-size: var(--text-callout); margin: 0; }
  .note { margin: var(--space-2) 0 var(--space-5); font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .block { margin-bottom: var(--space-5); }
  .block-head { display: flex; align-items: baseline; justify-content: space-between; gap: var(--space-3); }
  .pages { display: inline-flex; align-items: center; gap: var(--space-1); font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .body { padding: var(--space-3) var(--space-4); display: flex; flex-direction: column; gap: var(--space-3); }

  .months, .grid { display: grid; grid-template-columns: repeat(26, var(--cell)); gap: var(--gap); }
  .activity { --cell: var(--space-4); --gap: var(--space-1); }
  .months { margin-left: var(--space-8); font-size: var(--text-caption); color: var(--color-label-secondary); }
  .months span { white-space: nowrap; }
  .grid-row { display: flex; gap: var(--space-2); }
  .weekdays { display: grid; grid-template-rows: repeat(7, var(--cell)); gap: var(--gap); width: var(--space-6); font-size: var(--text-caption); color: var(--color-label-secondary); }
  .weekdays span { line-height: var(--cell); }
  .grid { grid-template-rows: repeat(7, var(--cell)); grid-auto-flow: column; border-radius: var(--radius-small); }
  .cell { width: var(--cell); height: var(--cell); border-radius: var(--radius-small); background: var(--color-accent); }
  .cell.l0 { background: var(--color-fill); }
  .cell.l1 { opacity: .3; }
  .cell.l2 { opacity: .5; }
  .cell.l3 { opacity: .75; }
  .cell.future { visibility: hidden; }
  .cell.chosen, .cell:hover { outline: calc(2 * var(--border-width)) solid var(--color-label); outline-offset: var(--border-width); }
  .detail { margin: 0; font-size: var(--text-callout); color: var(--color-label-secondary); }

  .pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--space-3); }
  .figure { display: flex; flex-direction: column; gap: var(--space-1); margin: 0; color: inherit; text-decoration: none; }
  .figure b { font: var(--weight-bold) var(--text-title2) var(--font-system); }
  a.figure, a.line { cursor: default; border-radius: var(--radius-control); }
  a.figure:hover b, a.line:hover { color: var(--color-accent-text); }
  .line { font-size: var(--text-callout); color: var(--color-label); text-decoration: none; }
  .bar { display: flex; height: 8px; border-radius: var(--radius-capsule); overflow: hidden; gap: var(--border-width); }
  .seg { flex: 0 1 0; min-width: 4px; }
  .seg.done { background: var(--color-green); }
  .seg.confirmed { background: var(--color-accent); }
  .seg.dropped { background: var(--color-label-tertiary); }
  .seg.undone { background: var(--color-orange); }
  .seg.failed { background: var(--color-red); }
  .seg.late { background: var(--color-yellow); }
  .legend { display: flex; flex-wrap: wrap; gap: var(--space-1) var(--space-3); margin: 0; padding: 0; list-style: none; font-size: var(--text-subheadline); color: var(--color-label-secondary); }
  .legend li { display: inline-flex; align-items: center; gap: var(--space-1); }
  .legend i { width: 8px; height: 8px; border-radius: var(--radius-capsule); flex: none; }

  .apps { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--space-2); }
  .apps li { display: grid; grid-template-columns: 120px minmax(0, 1fr) 64px; align-items: center; gap: var(--space-3); font-size: var(--text-callout); }
  .app { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track { height: 8px; border-radius: var(--radius-capsule); background: var(--color-fill); overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: var(--radius-capsule); background: var(--color-accent); }
  .count { text-align: right; color: var(--color-label-secondary); font-variant-numeric: tabular-nums; }
  .reset { display: flex; align-items: center; justify-content: flex-end; gap: var(--space-2); font-size: var(--text-callout); color: var(--color-label-secondary); margin-bottom: var(--space-6); }
</style>
