<script lang="ts">
  // Shortcuts: the dictation key, Fn, Right Option or a chord.
  import { useSettings } from './state.svelte';

  let { on }: { on: boolean } = $props();
  const s = useSettings();
  const PRESETS = ['fn', 'right_option'];
  const hotkey = $derived(s.view?.config?.hotkey ?? 'fn');
  // A chord picked but not typed yet shows its field before it is saved.
  let picked = $state<string | null>(null);
  const choice = $derived(picked ?? (PRESETS.includes(hotkey) ? hotkey : 'chord'));

  function choose(e: Event & { currentTarget: HTMLSelectElement }) {
    picked = e.currentTarget.value;
    if (picked !== 'chord') s.save('dictation', 'hotkey', picked);
  }

  // Spec 27, R-26: the optional command key, a 0.2 surface. Held, what you say is a command
  // without saying "Hyper". Unset by default; it starts listening after a restart.
  const preview = $derived(s.view?.config?.preview_v0_2 ?? false);
  const commandKey = $derived(s.view?.config?.command_hotkey ?? '');
  let commandPicked = $state<string | null>(null);
  const commandChoice = $derived(commandPicked ?? (commandKey === '' ? 'none' : PRESETS.includes(commandKey) ? commandKey : 'chord'));

  // Spec 391, R-6 (QS-4, owner, 4 December 2026): the quick-sheet shortcut, a 0.2 surface.
  // Pressed, it opens the sheet with the cursor in its ask box, or closes it. ⌥Space unless
  // another chord is set, or None; a chord that shares a key with the dictation or command key,
  // or a macOS shortcut, is refused by the config check, which says why (AC-17).
  const sheetKey = $derived(s.view?.config?.sheet_hotkey ?? null);
  const sheetClash = $derived(s.view?.config?.sheet_hotkey_clash ?? null);
  let sheetPicked = $state<string | null>(null);
  const sheetChoice = $derived(sheetPicked ?? (sheetKey === null ? 'default' : sheetKey === 'off' ? 'off' : 'chord'));

  function chooseSheet(e: Event & { currentTarget: HTMLSelectElement }) {
    sheetPicked = e.currentTarget.value;
    if (sheetPicked === 'default') s.save('dictation', 'sheet_hotkey', '');
    else if (sheetPicked === 'off') s.save('dictation', 'sheet_hotkey', 'off');
  }

  function chooseCommand(e: Event & { currentTarget: HTMLSelectElement }) {
    commandPicked = e.currentTarget.value;
    if (commandPicked === 'none') s.save('dictation', 'command_hotkey', '');
    else if (commandPicked !== 'chord') s.save('dictation', 'command_hotkey', commandPicked);
  }
</script>

<section id="shortcuts" class:on>
  <h1>Shortcuts</h1>
  <p class="lead">Hold the dictation key while you speak. Esc cancels.</p>
  <div class="row" data-words="hotkey dictation fn globe option chord shortcut">
    <div class="what">Dictation (hold)<small>Fn is the Globe key. A chord looks like <code>ctrl+option+space</code>.</small></div>
    <span
      ><select value={choice} onchange={choose}>
        <option value="fn">Fn (Globe)</option>
        <option value="right_option">Right Option</option>
        <option value="chord">Chord…</option>
      </select>
      <input
        type="text"
        class:hidden={choice !== 'chord'}
        placeholder="ctrl+option+space"
        value={PRESETS.includes(hotkey) ? '' : hotkey}
        onchange={(e) => s.save('dictation', 'hotkey', e.currentTarget.value)}
      /></span
    >
  </div>
  {#if preview}
    <div class="row" data-words="command key hyper shortcut voice commands hold">
      <div class="what">Command (hold)<small>Hold it to give Hyper a command without saying “Hyper”. Takes effect after a restart.</small></div>
      <span
        ><select value={commandChoice} onchange={chooseCommand} aria-label="Command key">
          <option value="none">None</option>
          <option value="fn" disabled={hotkey === 'fn'}>Fn (Globe)</option>
          <option value="right_option" disabled={hotkey === 'right_option'}>Right Option</option>
          <option value="chord">Chord…</option>
        </select>
        <input
          type="text"
          class:hidden={commandChoice !== 'chord'}
          placeholder="ctrl+option+h"
          aria-label="Command key chord"
          value={commandKey !== '' && !PRESETS.includes(commandKey) ? commandKey : ''}
          onchange={(e) => s.save('dictation', 'command_hotkey', e.currentTarget.value)}
        /></span
      >
    </div>
    <div class="row" data-words="quick sheet shortcut ask box hyper press option space">
      <div class="what">
        Quick sheet (press)<small>Opens the quick sheet with the cursor in its ask box, or closes it. Takes effect after a restart.</small>
        {#if sheetClash}<small class="bad">Shares a key with your {sheetClash}, so it is off: choose another chord.</small>{/if}
      </div>
      <span
        ><select value={sheetChoice} onchange={chooseSheet} aria-label="Quick sheet shortcut">
          <option value="default">⌥Space</option>
          <option value="off">None</option>
          <option value="chord">Chord…</option>
        </select>
        <input
          type="text"
          class:hidden={sheetChoice !== 'chord'}
          placeholder="cmd+shift+space"
          aria-label="Quick sheet chord"
          value={sheetKey === null || sheetKey === 'off' ? '' : sheetKey}
          onchange={(e) => s.save('dictation', 'sheet_hotkey', e.currentTarget.value)}
        /></span
      >
    </div>
  {/if}
</section>
