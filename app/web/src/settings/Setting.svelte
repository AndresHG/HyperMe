<script lang="ts">
  // One config value as a switch, a number or a text field, saved when it changes (R-24).
  import type { ConfigView } from '../lib/ipc';
  import { useSettings } from './state.svelte';

  let {
    section,
    key,
    field,
    type = 'checkbox',
    min,
    max,
    disabled = false,
    label,
    describedby,
  }: {
    section: string;
    key: string;
    field: keyof ConfigView;
    type?: 'checkbox' | 'number' | 'text';
    min?: number;
    max?: number;
    // Greyed out, and a switch shows off, while another setting it needs is off.
    disabled?: boolean;
    // Its name for a screen reader, and the id of the text that explains it.
    label?: string;
    describedby?: string;
  } = $props();
  const s = useSettings();
  const value = $derived(s.view?.config?.[field]);

  function onchange(e: Event & { currentTarget: HTMLInputElement }) {
    const input = e.currentTarget;
    s.save(section, key, type === 'checkbox' ? input.checked : type === 'number' ? Number(input.value) : input.value);
  }
</script>

{#if type === 'checkbox'}
  <input type="checkbox" aria-label={label} aria-describedby={describedby} checked={!!value && !disabled} {disabled} {onchange} />
{:else}
  <input {type} aria-label={label} aria-describedby={describedby} {min} {max} value={value ?? ''} {disabled} {onchange} />
{/if}
