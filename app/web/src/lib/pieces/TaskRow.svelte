<script lang="ts">
  // One task in Today: the round check, the title (double-click or Enter renames), its source
  // tag, its marks, and its tools on hover. Shared by Home's Today and the quick sheet's Today tab
  // (spec 391, R-44, D-7); the sheet marks the row its arrow keys have reached as `selected`, and
  // offers only Done (`actions`): Drop has no undo there, and Rename would take the keyboard (R-24).
  //
  // #1029: a mail task reads "Sender · Subject", both cut to fit, the sender's share capped (so it
  // is shorter in the narrow sheet); the tag says where the task came from. Reply and Draft come
  // before the hover tools, whose room is always kept, so nothing moves on hover; on a narrow row
  // the tools fold into a "⋯" menu, so no two buttons overlap. No Rename button (owner, 6 December
  // 2026): double-click renames, and Enter on the focused title.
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
  <div class="task" class:sel={selected} class:open={menu} data-piece="task-row" data-source={line.source?.key}>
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
      <span class="text">
        {#if line.sender}<span class="sender">{line.sender}</span><span class="dot" aria-hidden="true">·</span>{/if}
        {#if can('rename')}
          <span
            class="title"
            role="button"
            tabindex="0"
            title="Double-click to rename"
            aria-label="{line.title}: press Enter to rename"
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
    {#if line.source}<span class="source {TINTS.includes(line.source.key) ? line.source.key : 'other'}" title="From {line.source.label}">{line.source.label}</span>{/if}
    {#each line.marks as mark, i (i)}<span class="tag {tone(mark)}">{mark}</span>{/each}
    {#if line.reply && reply}<button class="reply" onclick={reply}>Reply</button>{/if}
    {#if line.reply && draft}<button class="reply" onclick={draft}>Draft</button>{/if}
    {#if tools.length}
      <span class="tools">
        <span class="inline">
          {#each tools as tool (tool.id)}<button onclick={() => act(tool.id)}>{tool.label}</button>{/each}
        </span>
        <button class="overflow" aria-label="More actions: {line.title}" aria-haspopup="menu" onclick={openMenu}>⋯</button>
      </span>
    {/if}
  </div>
</div>
{#if tools.length}
  <Menu bind:open={menu} x={at.x} y={at.y} label="Actions: {line.title}" items={tools.map((t) => ({ id: t.id, label: t.label }))} onpick={(id) => act(id as TaskAction)} />
{/if}

<style>
  /* The row's own width decides inline tools or the "⋯" menu, in Home and in the sheet alike. */
  .box { container-type: inline-size; }
  .task { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); border-radius: var(--radius-control); min-height: 38px; }
  .task:hover { background: var(--color-hover); }
  .task.sel { background: var(--color-accent-soft); }
  .check { width: 18px; height: 18px; padding: 0; border-radius: var(--radius-capsule); border: 1.5px solid var(--color-label-secondary); background: transparent; flex: none; }
  .check:hover { border-color: var(--color-accent); background: var(--color-accent-selected); }
  .text { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: var(--space-1); }
  /* The sender first, its share capped so the subject always shows (AC-2). */
  .sender { flex: 0 1 auto; max-width: 35%; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: var(--weight-medium); }
  .dot { flex: none; color: var(--color-label-tertiary); }
  .title { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sender + .dot + .title { color: var(--color-label-secondary); }
  /* The source tag: small, soft, always a word (AC-5). */
  .source { flex: none; font-size: var(--text-caption); font-weight: var(--weight-medium); line-height: 16px; padding: 0 var(--space-1); border-radius: var(--radius-small); background: var(--color-fill); color: var(--color-label-secondary); white-space: nowrap; }
  .source.you { background: transparent; box-shadow: inset 0 0 0 1px var(--color-separator); }
  .source.mail { background: var(--color-blue-soft); color: var(--color-blue-text); }
  .source.github { background: var(--color-fill); color: var(--color-label); }
  .source.linear { background: var(--color-accent-soft); color: var(--color-accent-text); }
  .source.calendar { background: var(--color-green-soft); color: var(--color-green-text); }
  .reply { flex: none; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .reply:hover { border-color: var(--color-accent); }
  /* The tools' room is kept while hidden, so Reply and Draft never move (AC-6). */
  .tools { flex: none; display: flex; visibility: hidden; }
  .task:hover .tools, .task:focus-within .tools, .task.open .tools { visibility: visible; }
  .inline { display: flex; gap: var(--space-1); }
  .tools button { font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .tools button:hover { border-color: var(--color-accent); }
  .overflow { display: none; }
  /* A narrow row folds its tools into the menu, so no two buttons overlap (AC-7). */
  @container (max-width: 520px) {
    .inline { display: none; }
    .overflow { display: block; }
  }
  input { font: inherit; padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-accent); background: var(--color-content-bg); color: inherit; flex: 1; outline: none; }
</style>
