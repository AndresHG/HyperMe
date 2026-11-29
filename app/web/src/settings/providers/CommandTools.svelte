<script lang="ts">
  // Settings → AI models → Voice commands: the tools commands can use, each with what it does,
  // its class and a switch (spec 27, R-27). A tool turned off is never offered to the model.
  // `just_dictation` is always on: every command stays one step from plain text.
  import { commands, type CommandToolView } from '../../lib/ipc';
  import { useSettings } from '../state.svelte';

  let { on }: { on: boolean } = $props();
  const s = useSettings();
  let tools = $state<CommandToolView[]>([]);
  const load = () =>
    commands
      .commandsTools()
      .then((t) => (tools = t))
      .catch((e) => s.fail(e));
  $effect(() => {
    if (on) load();
  });

  const CLASS: Record<string, string> = {
    local: 'Runs at once, ⌘Z undoes it',
    outside: 'Shows a preview first',
    read: 'Only reads',
  };

  async function set(tool: CommandToolView, value: boolean) {
    try {
      await commands.commandsToolSet(tool.name, value);
    } catch (e) {
      s.fail(e);
    }
    await load();
  }
</script>

{#if tools.length}
  <h2 class="tools-title">Tools</h2>
  {#each tools as tool (tool.name)}
    <div class="row" data-words="tools commands {tool.name} {tool.description}">
      <div class="what">{tool.description}<small>{tool.connector ? `${tool.connector} connector · ` : ''}{CLASS[tool.class] ?? tool.class}</small></div>
      <input type="checkbox" aria-label="Use {tool.description}" checked={tool.on} onchange={(e) => set(tool, e.currentTarget.checked)} />
    </div>
  {/each}
{/if}

<style>
  .tools-title { margin: var(--space-6) 0 var(--space-2); font: 600 var(--text-headline) var(--font-system); }
</style>
