<script lang="ts">
  // One task in Today: the round check, the title (double-click renames), its tools on hover,
  // and its marks. Shared by Home's Today and the quick sheet's Today tab (spec 391, R-44, D-7);
  // the sheet marks the row its arrow keys have reached as `selected`, and offers only Done
  // (`actions`): Drop has no undo there, and Rename would take the keyboard (R-24).
  import { tick } from 'svelte';
  import type { LineRow, TaskAction } from '../ipc';

  let {
    line,
    act,
    selected = false,
    actions = ['done', 'tomorrow', 'rename', 'drop'],
    reply = null,
    draft = null,
  }: {
    /** Calendar's task rows have no `reply`; only Today's lines carry it. */
    line: Omit<LineRow, 'reply'> & { reply?: boolean };
    act: (action: TaskAction, value?: string) => void;
    selected?: boolean;
    /** What the row offers besides its check; Home offers them all. */
    actions?: TaskAction[];
    /** Spec 381 R-9: Reply on a Reply task opens its thread in Gmail. Rust marks the line
     *  (`line.reply`) only with the 0.3 preview on; Home's Today passes this. */
    reply?: (() => void) | null;
    /** Spec 381 R-9, R-11: Draft on a Reply task writes a reply for its thread; nothing is saved
     *  before ↵ on the pill's card. Shown with Reply. */
    draft?: (() => void) | null;
  } = $props();

  const can = (action: TaskAction) => actions.includes(action);

  let renaming = $state(false);
  let name = $state('');
  let input = $state<HTMLInputElement>();
  let done = false;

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

  const tone = (mark: string) => (mark === 'new' ? 'new' : mark === 'overdue' || mark.startsWith('due') ? 'warn' : '');
</script>

<div class="task" class:sel={selected} data-piece="task-row">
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
    <!-- The Rename button does the same from the keyboard. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <span class="title" title={can('rename') ? 'Double-click to rename' : undefined} ondblclick={rename}>{line.title}</span>
  {/if}
  {#if can('tomorrow') || can('rename') || can('drop')}
    <span class="acts">
      {#if can('tomorrow')}<button onclick={() => act('tomorrow')}>Tomorrow</button>{/if}
      {#if can('rename')}<button onclick={rename}>Rename</button>{/if}
      {#if can('drop')}<button onclick={() => act('drop')}>Drop</button>{/if}
    </span>
  {/if}
  {#each line.marks as mark, i (i)}<span class="tag {tone(mark)}">{mark}</span>{/each}
  {#if line.reply && reply}<button class="reply" onclick={reply}>Reply</button>{/if}
  {#if line.reply && draft}<button class="reply" onclick={draft}>Draft</button>{/if}
</div>

<style>
  .task { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2); border-radius: var(--radius-control); min-height: 38px; }
  .task:hover { background: var(--color-hover); }
  .task.sel { background: var(--color-accent-soft); }
  .check { width: 18px; height: 18px; padding: 0; border-radius: var(--radius-capsule); border: 1.5px solid var(--color-label-secondary); background: transparent; flex: none; }
  .check:hover { border-color: var(--color-accent); background: var(--color-accent-selected); }
  .title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .acts { display: none; gap: var(--space-1); }
  .task:hover .acts, .task:focus-within .acts { display: flex; }
  .acts button { font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .acts button:hover { border-color: var(--color-accent); }
  .reply { flex: none; font-size: var(--text-callout); padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-separator); background: var(--color-content-bg); }
  .reply:hover { border-color: var(--color-accent); }
  input { font: inherit; padding: var(--space-1) var(--space-2); border-radius: var(--radius-control); border: 1px solid var(--color-accent); background: var(--color-content-bg); color: inherit; flex: 1; outline: none; }
</style>
