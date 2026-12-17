<script lang="ts">
  // One task in Today: the round check, the title (double-click or Enter renames), its source
  // tag, its marks, and its tools on hover. Shared by Home's Today and the quick sheet's Today tab
  // (spec 391, R-44, D-7); the sheet marks the row its arrow keys have reached as `selected`, and
  // offers only Done (`actions`): Drop has no undo there, and Rename would take the keyboard (R-24).
  //
  // #1029: a mail task reads "Sender · Subject", both cut to fit, the sender's share capped (so it
  // is shorter in the narrow sheet); the tag says where the task came from. Reply and Draft come
  // before the hover tools, one "⋯" menu whose room is always kept, so nothing moves on hover and
  // no two buttons overlap; on a narrow row that answers mail, the tag and buttons go under the
  // text. No Rename button (owner, 6 December 2026): double-click renames, and Enter on the
  // focused title.
  import { tick } from 'svelte';
  import type { LineRow, TaskAction } from '../ipc';
  import Menu from '../ui/Menu.svelte';

  type Row = Omit<LineRow, 'reply' | 'source' | 'sender'> & Partial<Pick<LineRow, 'reply' | 'source' | 'sender'>>;

  let {
    line,
    act,
    selected = false,
    actions = ['done', 'tomorrow', 'rename', 'drop'],
    reply = null,
    draft = null,
  }: {
    /** Calendar's task rows carry no `reply`, `source` or `sender`; only Today's lines do. */
    line: Row;
    act: (action: TaskAction, value?: string) => void;
    selected?: boolean;
    /** What the row offers besides its check; Home offers them all. */
    actions?: TaskAction[];
    /** Spec 381 R-9: Reply on a Reply task opens its thread in Gmail. Rust marks the line
     *  (`line.reply`); Home's Today passes this. */
    reply?: (() => void) | null;
    /** Spec 381 R-9, R-11: Draft on a Reply task writes a reply for its thread; nothing is saved
     *  before ↵ on the pill's card. Shown with Reply. */
    draft?: (() => void) | null;
  } = $props();

  const can = (action: TaskAction) => actions.includes(action);
  const TOOLS: { id: TaskAction; label: string }[] = [
    { id: 'tomorrow', label: 'Tomorrow' },
    { id: 'drop', label: 'Drop' },
  ];
  const tools = $derived(TOOLS.filter((t) => can(t.id)));
  /** Reply or Draft shows on this row. */
  const answers = $derived(!!line.reply && !!(reply || draft));
  // The tag's colour, for the sources it knows; any other reads neutral, with its word (AC-5).
  const TINTS = ['you', 'mail', 'github', 'linear', 'calendar'];

  let renaming = $state(false);
  let name = $state('');
  let input = $state<HTMLInputElement>();
  let done = false;
  let menu = $state(false);
  let at = $state({ x: 0, y: 0 });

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

  function openMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    at = { x: r.right - 200, y: r.bottom + 4 };
    menu = true;
  }

  const tone = (mark: string) => (mark === 'new' ? 'new' : mark === 'overdue' || mark.startsWith('due') ? 'warn' : '');
</script>

<div class="box">
  <div class="task" class:sel={selected} class:open={menu} class:answers={answers} class:flow={tools.length > 0} data-piece="task-row" data-source={line.source?.key}>
    <button class="check" aria-label="Done: {line.title}" onclick={() => act('done')}></button>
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
      <span class="text" class:mail={!!line.sender}>
        {#if line.sender}<span class="sender">{line.sender}</span><span class="dot" aria-hidden="true">·</span>{/if}
        {#if can('rename')}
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
    <span class="meta">
      {#each line.marks as mark, i (i)}<span class="tag {tone(mark)}">{mark}</span>{/each}
      {#if line.source}<span class="source {TINTS.includes(line.source.key) ? line.source.key : 'other'}" title="From {line.source.label}">{line.source.label}</span>{/if}
      {#if line.reply && reply}<button class="reply" onclick={reply}>Reply</button>{/if}
      {#if line.reply && draft}<button class="reply" onclick={draft}>Draft</button>{/if}
      {#if tools.length}
        <span class="tools">
          <button class="overflow" aria-label="More actions: {line.title}" aria-haspopup="menu" onclick={openMenu}>⋯</button>
        </span>
      {/if}
    </span>
  </div>
</div>
{#if tools.length}
  <Menu bind:open={menu} x={at.x} y={at.y} label="Actions: {line.title}" items={tools.map((t) => ({ id: t.id, label: t.label }))} onpick={(id) => act(id as TaskAction)} />
{/if}

<style>
  /* The check button's size, named so the text's room beside it can be worked out. */
  .task { display: flex; align-items: center; gap: var(--space-3); --check-size: 18px; padding: var(--space-2); border-radius: var(--radius-control); min-height: calc(var(--control-height) + 2 * var(--space-2)); }
  .task:hover { background: var(--color-hover); }
  .task.sel { background: var(--color-accent-soft); }
  .check { width: var(--check-size); height: var(--check-size); padding: 0; border-radius: var(--radius-capsule); border: 1.5px solid var(--color-label-secondary); background: transparent; flex: none; }
  .check:hover { border-color: var(--color-accent); background: var(--color-accent-selected); }
  .text { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: var(--space-1); }
  /* The sender first, its share capped so the subject always shows (AC-2). */
  .sender { flex: 0 1 auto; max-width: 35%; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: var(--weight-medium); }
  .dot { flex: none; color: var(--color-label-tertiary); }
  .title { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sender + .dot + .title { color: var(--color-label-secondary); }
  /* The source tag: small, soft, always a word (AC-5). */
  .source { flex: none; font-size: var(--text-caption); font-weight: var(--weight-medium); line-height: var(--control-height-mini); padding: 0 var(--space-1); border-radius: var(--radius-small); background: var(--color-fill); color: var(--color-label-secondary); white-space: nowrap; }
  .source.you, .source.other { color: var(--color-label); }
  .source.you { background: transparent; box-shadow: inset 0 0 0 1px var(--color-separator); }
  .source.mail { background: var(--color-blue-soft); color: var(--color-blue-text); }
  .source.github { background: var(--color-fill); color: var(--color-label); }
  .source.linear { background: var(--color-accent-soft); color: var(--color-accent-text); }
  .source.calendar { background: var(--color-green-soft); color: var(--color-green-text); }
  .meta { flex: none; display: flex; align-items: center; gap: var(--space-2); }
  .reply { flex: none; font-size: var(--text-callout); height: var(--control-height); padding: 0 var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .reply:hover { border-color: var(--color-accent); }
  /* The tools' room is kept while hidden, so Reply and Draft never move (AC-6). */
  .tools { flex: none; display: flex; visibility: hidden; }
  .task:hover .tools, .task:focus-within .tools, .task.open .tools { visibility: visible; }
  /* ⋯ is a quiet icon button: no border, so it costs little room while hidden. */
  .tools button { font-size: var(--text-callout); height: var(--control-height-small); padding: 0 var(--space-1); border-radius: var(--radius-control); border: none; background: transparent; color: var(--color-label-secondary); }
  .tools button:hover { background: var(--color-hover); color: var(--color-label); }
  /* A row with hover tools gives its title the room first (#1029 AC-2, AC-7): the text asks for
     its whole length, beside the check, and when it and the tags do not fit on one line the tags,
     Reply, Draft and ⋯ go to a second line, at the right. A title then takes up to two lines
     before it is cut; "Sender · Subject" keeps one line, cut only at the column's edge. */
  .task.flow { flex-wrap: wrap; row-gap: var(--space-1); }
  .task.flow .text { flex: 1 1 auto; max-width: calc(100% - var(--check-size) - var(--space-3)); }
  .task.flow .title { flex: 0 1 auto; }
  .task.flow .text > .title:first-child { white-space: normal; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }
  .task.flow .meta { margin-left: auto; }
  .task.flow .text.mail { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
  .task.flow .text.mail > * { display: inline; white-space: normal; max-width: none; }
  .task.flow .text.mail .dot { margin: 0 var(--space-1); }
  input { font: inherit; padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-accent); background: var(--color-content-bg); color: inherit; flex: 1; outline: none; }
</style>
