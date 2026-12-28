<script lang="ts">
  // Settings, Deep tasks, on the app's own data (specs/507-check-it): each change is asked of the app,
  // and what shows is read again after it. A check begins and ends with an event, so nothing polls.
  import { onMount } from 'svelte';
  import { sheet } from '../../home/settings.svelte';
  import { commands, on as listen } from '../../lib/ipc';
  import { useSettings } from '../state.svelte';
  import DeepTasks from './DeepTasks.svelte';

  let { on }: { on: boolean } = $props();
  const s = useSettings();
  let busy = $state('');
  let error = $state('');

  // Claude Code may have been installed or updated since (R-4, R-13).
  $effect(() => {
    void sheet.visit;
    if (on) s.refreshDeep();
  });

  onMount(() => {
    const stop = listen('deep-tasks-changed', () => {
      busy = '';
      s.refreshDeep();
    });
    return () => void stop.then((off) => off());
  });

  /** Asks for a change and shows what is saved then; why not, when it was refused. */
  async function ask(change: () => Promise<unknown>): Promise<string> {
    let why = '';
    try {
      await change();
    } catch (e) {
      why = String(e);
    }
    await s.refreshDeep();
    return why;
  }

  async function add() {
    error = await ask(async () => {
      const folder = await commands.deepTasksPickFolder();
      if (folder !== null) await commands.deepTasksAddFolder(folder);
    });
  }

  async function turn(value: boolean) {
    s.error = await ask(() => commands.deepTasksTurn(value));
  }
</script>

{#if s.deep}
  <DeepTasks
    view={s.deep}
    {on}
    {busy}
    {error}
    check={async () => (busy = await ask(() => commands.deepTasksCheck()))}
    cancel={() => ask(() => commands.deepTasksCancel())}
    {add}
    remove={async (name) => (error = await ask(() => commands.deepTasksRemoveFolder(name)))}
    {turn}
  />
{/if}
