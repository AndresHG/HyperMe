<script lang="ts">
  // One task in Today: the round check, its source icon, the title (double-click or Enter
  // renames), its marks, and its actions on hover or focus. Shared by Home's Today and the quick sheet's Today tab
  // (spec 391, R-44, D-7); the sheet marks the row its arrow keys have reached as `selected`, and
  // offers only Done (`actions`): Drop has no undo there, and Rename would take the keyboard (R-24).
  //
  // #1029, as the owner picked on #1048 (frames3, 17 December 2026): a coloured icon after the
  // check says where the task came from, its word kept for VoiceOver; in Home, Mail, Linear and
  // Calendar rows also carry a short tint behind the check (`compact` rows, the quick panel's, do
  // not). A mail task reads "Sender · Subject", cut to fit on one line, the sender's share capped
  // (lower in the compact panel). At rest a row is one line with no buttons; on hover or keyboard
  // focus it grows and shows its actions on a line under the text (Reply, Draft, ⋯), so no button
  // ever covers or moves the text. No Rename button (owner, 6 December 2026): double-click
  // renames, and Enter on the focused title.
  //
  // "Remind me later" (specs/1291-alerts, R-20, R-21, R-26, R-31) is in ⋯: its choices open where ⋯
  // was, and "Pick a day and time" a field under the text. A row below the thin line (`line.back`)
  // is quieter, says at its end when it returns, and a click on it opens those choices.
  import { tick } from 'svelte';
  import { commands, type LineRow, type RemindChoice, type TaskAction } from '../ipc';
  import Menu, { type MenuItem } from '../ui/Menu.svelte';
  // Home's icon set; the source icons live there with the rest, drawn once.
  import Icon from '../../home/Icon.svelte';

  type Extra = 'reply' | 'source' | 'sender' | 'link' | 'returned' | 'back';
  type Row = Omit<LineRow, Extra> & Partial<Pick<LineRow, Extra>>;

  let {
    line,
    act,
    selected = false,
    actions = ['done', 'remind', 'rename', 'drop'],
    reply = null,
    draft = null,
    open = null,
    compact = false,
  }: {
    /** Calendar's task rows carry no `reply`, `source` or `sender`; only Today's lines do. */
    line: Row;
    /** Runs an action; resolves to why it was refused, or nothing. */
    act: (action: TaskAction, value?: string) => Promise<string | void> | void;
    selected?: boolean;
    /** What the row offers besides its check; Home offers them all. */
    actions?: TaskAction[];
    /** Spec 381 R-9: Reply on a Reply task opens its thread in Gmail. Rust marks the line
     *  (`line.reply`); Home's Today passes this. */
    reply?: (() => void) | null;
    /** Spec 381 R-9, R-11: Draft on a Reply task writes a reply for its thread; nothing is saved
     *  before ↵ on the pill's card. Shown with Reply. */
    draft?: (() => void) | null;
    /** #1167: Open on a task mirrored from an issue opens its page at the source (GitHub,
     *  Linear). Rust gives the line its `link`; Home's Today and Later pass this. */
    open?: (() => void) | null;
    /** The quick panel's rows: no tint, and a shorter sender (#1029 AC-2). */
    compact?: boolean;
  } = $props();

  const can = (action: TaskAction) => actions.includes(action);
  const TOOLS: { id: TaskAction; label: string }[] = [
    { id: 'remind', label: 'Remind me later' },
    { id: 'drop', label: 'Drop' },
  ];
  const tools = $derived(TOOLS.filter((t) => can(t.id)));
  /** Reply or Draft shows on this row. */
  const answers = $derived(!!line.reply && !!(reply || draft));
  /** Open shows on this row (#1167). */
  const opens = $derived(!!line.link && !!open);
  // Each source's icon; any other source draws a neutral dot, with its word (AC-5).
  const ICONS: Record<string, string> = { you: 'person', mail: 'mail', github: 'github', linear: 'linear', calendar: 'calendar' };

  let renaming = $state(false);
  let name = $state('');
  let input = $state<HTMLInputElement>();
  let done = false;
  let menu = $state(false);
  let at = $state({ x: 0, y: 0, above: 0 });
  /** The choices the menu shows, each with its time; none while it shows the row's tools. */
  let choices = $state<RemindChoice[] | null>(null);
  /** The field of "Pick a day and time" shows, and what it says of the last try. */
  let picking = $state(false);
  let words = $state('');
  let refused = $state('');
  let field = $state<HTMLInputElement>();

  const items = $derived<MenuItem[]>(
    choices
      ? [
          ...(line.back ? [{ id: 'bring_back', label: 'Bring back now' }] : []),
          ...choices.map((c) => ({ id: `${c.key}`, digit: `${c.key}`, label: c.label, key: c.at })),
          { id: 'pick', digit: '6', label: 'Pick a day and time' },
          ...(line.back ? [{ id: 'rename', label: 'Rename' }, { id: 'drop', label: 'Drop' }] : []),
        ]
      : tools.map((t) => ({ id: t.id, label: t.label })),
  );

  async function rename() {
    if (!can('rename')) return;
    name = line.title;
    done = false;
    renaming = true;
    await tick();
    input?.focus();
    input?.select();
  }

  function finish(save: boolean) {
    if (done) return;
    done = true;
    renaming = false;
    if (save && name.trim() && name.trim() !== line.title) act('rename', name);
  }

  function openMenu(e: Event) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    // Under its button, from its left edge, as Chat's and the Dictionary's menus open; Menu keeps
    // it inside the window. 200 px left of the button fell over the sidebar (#1099).
    at = { x: r.left, y: r.bottom + 4, above: r.top };
    if (line.back) {
      openChoices();
      return;
    }
    choices = null;
    menu = true;
  }

  /** Opens "Remind me later" where the menu was, with the times as they are now. Without them the
   *  field still takes any time. */
  async function openChoices() {
    choices = await commands.tasksRemindChoices().catch(() => []);
    menu = true;
  }

  async function onpick(id: string) {
    if (id === 'remind') {
      openChoices();
    } else if (id === 'pick') {
      words = refused = '';
      picking = true;
      await tick();
      field?.focus();
    } else if (id === 'rename') {
      rename();
    } else if (choices?.some((c) => `${c.key}` === id)) {
      act('remind', id);
    } else {
      act(id as TaskAction);
    }
  }

  async function remindOn(action: 'remind_words' | 'remind_day', value: string) {
    if (!value) return;
    refused = (await act(action, value)) || '';
    if (!refused) picking = false;
  }

  /** Esc closes the field, and no page's key hears it. */
  function pickKeys(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    picking = false;
  }

  const tone = (mark: string) => (mark === 'new' ? 'new' : mark === 'overdue' || mark.startsWith('due') ? 'warn' : '');
</script>

<div class="task" class:sel={selected} class:open={menu || picking} class:quiet={!!line.back} class:compact class:plain={!line.source} data-piece="task-row" data-source={line.source?.key}>
  <!-- A row below the line opens its choices on a click anywhere but its check (R-31); from the
       keyboard its title does. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="line" onclick={(e) => line.back && !(e.target as HTMLElement).closest('button, input') && openMenu(e)}>
    <button class="check" aria-label="Done: {line.title}" onclick={() => act('done')}></button>
    {#if line.source}
      <span class="source {line.source.key in ICONS ? line.source.key : 'other'}" title="From {line.source.label}"
        ><Icon name={ICONS[line.source.key] ?? 'source'} /><span class="word">{line.source.label}</span></span
      >
    {/if}
    {#if renaming}
      <input
        class="name"
        bind:this={input}
        bind:value={name}
        aria-label="Rename {line.title}"
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            finish(true);
          } else if (e.key === 'Escape') {
            e.preventDefault();
            finish(false);
          }
        }}
        onblur={() => finish(true)}
      />
    {:else}
      <span class="text">
        {#if line.sender}<span class="sender">{line.sender}</span><span class="dot" aria-hidden="true">·</span>{/if}
        {#if line.back}
          <span
            class="title"
            role="button"
            tabindex="0"
            aria-haspopup="menu"
            aria-label="{line.sender ? `${line.sender}: ` : ''}{line.title}: comes back {line.back}. Press Enter for the choices"
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                openMenu(e);
              } else if (e.key === 'F2') {
                e.preventDefault();
                rename();
              }
            }}>{line.title}</span
          >
        {:else if can('rename')}
          <span
            class="title"
            role="button"
            tabindex="0"
            title="Double-click to rename"
            aria-label="{line.sender ? `${line.sender}: ` : ''}{line.title}: press Enter to rename"
            ondblclick={rename}
            onkeydown={(e) => {
              if (e.key === 'Enter' || e.key === 'F2') {
                e.preventDefault();
                rename();
              }
            }}>{line.title}</span
          >
        {:else}
          <span class="title">{line.title}</span>
        {/if}
      </span>
    {/if}
    {#each line.marks as mark, i (i)}<span class="tag {tone(mark)}">{mark}</span>{/each}
    {#if line.back}<span class="back">{line.back}</span>{/if}
  </div>
  {#if picking}
    <form
      class="when"
      onsubmit={(e) => {
        e.preventDefault();
        remindOn('remind_words', words.trim());
      }}
    >
      <input
        class="words"
        bind:this={field}
        bind:value={words}
        placeholder="Thursday at 5, in 2 days"
        aria-label="When to remind you of {line.title}"
        aria-invalid={!!refused}
        onkeydown={pickKeys}
      />
      <input
        type="date"
        aria-label="Day to remind you of {line.title}"
        onkeydown={pickKeys}
        onchange={(e) => remindOn('remind_day', e.currentTarget.value)}
      />
      <button class="act" type="submit">Remind me</button>
      <button class="act overflow" type="button" onclick={() => (picking = false)}>Cancel</button>
      {#if refused}<span class="refused" role="alert">{refused}</span>{/if}
    </form>
  {:else if opens || answers || tools.length}
    <span class="actions">
      {#if opens}<button class="act" title="Open in {line.source?.label}" aria-label="Open in {line.source?.label}: {line.title}" onclick={open}>Open</button>{/if}
      {#if line.reply && reply}<button class="act" onclick={reply}>Reply</button>{/if}
      {#if line.reply && draft}<button class="act" onclick={draft}>Draft</button>{/if}
      {#if tools.length}
        <button class="act overflow" aria-label="More actions: {line.title}" aria-haspopup="menu" onclick={openMenu}>⋯</button>
      {/if}
    </span>
  {/if}
</div>

{#if tools.length}
  <Menu bind:open={menu} x={at.x} y={at.y} above={at.above} label={choices ? `Remind me later: ${line.title}` : `Actions: ${line.title}`} {items} {onpick} />
{/if}

<style>
  /* One line at rest: a control-high text line in an 8-point frame, so every row is the same
     height (owner, #1048). The check's size and the icon's are named so the actions' line can
     start under the text. */
  .task {
    --check-size: 18px;
    --icon-size: var(--control-height-mini);
    --text-start: calc(var(--check-size) + var(--space-3) + var(--icon-size) + var(--space-3));
    display: flex; flex-direction: column; justify-content: center;
    padding: var(--space-2); border-radius: var(--radius-control);
    min-height: calc(var(--control-height) + 2 * var(--space-2));
    /* The row is a container, so a narrow one (below) can drop its icon; the tint is a layer under
       the content, above the hover and selected fills. */
    container-type: inline-size; position: relative; isolation: isolate;
  }
  /* The first line never wraps: the text gives way first, then the marks, cut with "…". */
  .line { display: flex; align-items: center; gap: var(--space-3); min-width: 0; }
  /* A row with no source (Calendar's) has no icon, so its actions line starts after the check. */
  .task.plain { --text-start: calc(var(--check-size) + var(--space-3)); }
  .task:hover { background-color: var(--color-hover); }
  .task.sel { background-color: var(--color-accent-soft); }
  .check { width: var(--check-size); height: var(--check-size); padding: 0; border-radius: var(--radius-capsule); border: 1.5px solid var(--color-label-secondary); background: transparent; flex: none; }
  .check:hover { border-color: var(--color-accent); background: var(--color-accent-selected); }

  /* The source: a coloured icon, never colour alone (the shape says it, and the word is kept for
     VoiceOver and the tests, with no room on screen). */
  .source { position: relative; flex: none; display: grid; place-items: center; width: var(--icon-size); height: var(--icon-size); color: var(--color-label-secondary); }
  .source.you { color: var(--color-label-secondary); }
  .source.mail { color: var(--color-blue-text); }
  .source.github { color: var(--color-label); }
  /* GitHub's and Linear's marks in one colour, as their owners ask (#1167); Linear's row keeps
     its teal tint behind. */
  .source.linear { color: var(--color-label); }
  .source.calendar { color: var(--color-green-text); }
  .word { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  /* In Home a short tint behind the check and the icon, gone by the text, for Mail, Linear and
     Calendar; never for the user's own tasks or GitHub, whose grey would read as hover. */
  .task:not(.compact)::before { content: ''; position: absolute; inset: 0; z-index: -1; border-radius: inherit; background-image: linear-gradient(to right, var(--tint) 0, var(--tint) var(--space-2), transparent var(--text-start)); }
  .task { --tint: transparent; }
  .task[data-source='mail'] { --tint: var(--color-blue-soft); }
  .task[data-source='linear'] { --tint: var(--color-teal-soft); }
  .task[data-source='calendar'] { --tint: var(--color-green-soft); }

  .text { flex: 1 1 0; min-width: 0; height: var(--control-height); display: flex; align-items: center; gap: var(--space-1); }
  /* The sender first, its share capped so the subject always shows; lower in the quick panel,
     so the sender there is shorter than in Home (AC-2). */
  .sender { flex: 0 1 auto; max-width: 45%; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: var(--weight-medium); }
  .compact .sender { max-width: 30%; }
  .dot { flex: none; color: var(--color-label-tertiary); }
  .title { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sender + .dot + .title { color: var(--color-label-secondary); }

  /* Status marks: a soft capsule on the title's line, apart from the source. */
  .tag { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; font-size: var(--text-subheadline); line-height: var(--control-height-small); padding: 0 var(--space-2); border-radius: var(--radius-capsule); background: var(--color-fill); color: var(--color-label-secondary); white-space: nowrap; }
  .tag.new { background: var(--color-accent-selected); color: var(--color-accent-text); }
  .tag.warn { background: var(--color-orange-soft); color: var(--color-orange-text); }

  /* Below the thin line: the text in the second label colour, and when it returns at the end. */
  .quiet .title { color: var(--color-label-secondary); }
  .back { flex: none; font-size: var(--text-callout); color: var(--color-label-secondary); font-variant-numeric: tabular-nums; }

  /* "Pick a day and time": the field, a day and the two buttons where the actions are. */
  .when { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1); padding-left: calc(var(--text-start) - var(--space-1)); }
  .when input { flex: none; font-size: var(--text-callout); border-color: var(--color-separator); }
  .when input:focus { border-color: var(--color-accent); }
  .when .words { flex: 1 1 160px; min-width: 0; }
  .refused { flex-basis: 100%; padding: 0 var(--space-1); font-size: var(--text-callout); color: var(--color-red-text); }

  /* The actions: folded to no height at rest, yet still in the tab order and VoiceOver's tree, so
     focusing one opens the row; on hover, keyboard focus inside the row (`:focus-visible`, so a
     click that focuses the title does not hold the row open and move what lies below), or an
     open ⋯ menu, a
     line under the text, its first word lined up with the text's (#1029 AC-6, AC-7). The row
     grows; nothing on it moves or is covered (DESIGN.md, Behaviour, amended for task rows). */
  .actions { display: flex; flex-wrap: wrap; height: 0; overflow: hidden; align-items: center; gap: 0 var(--space-1); padding-left: calc(var(--text-start) - var(--space-1)); }
  .task:is(:hover, .open, :has(:focus-visible)) .actions { height: auto; overflow: visible; }
  .act { height: var(--control-height-small); padding: 0 var(--space-1); font: inherit; font-size: var(--text-callout); border: none; border-radius: var(--radius-small); background: transparent; color: var(--color-accent-text); }
  .act:hover { background: var(--color-hover); }
  .overflow { color: var(--color-label-secondary); }
  /* A narrow row (Home's smallest window, Calendar's week cells) has no room for the icon: it goes,
     its word stays for VoiceOver, the actions line starts under the text and may wrap, and the
     title keeps a few letters while the marks give way (design pass on #1033). */
  @container (max-width: 200px) {
    .source { position: absolute; }
    .source > :global(svg) { display: none; }
    .line, .actions, .when, .task::before { --text-start: calc(var(--check-size) + var(--space-3)); }
    .text { min-width: calc(var(--space-8) + var(--space-3)); }
    .title { min-width: var(--space-8); }
  }
  input { font: inherit; padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-accent); background: var(--color-content-bg); color: inherit; flex: 1; outline: none; }
</style>
