<script lang="ts">
  // General's Alerts group: when Hyper speaks up on its own (specs/1291-alerts, R-62). Each row
  // reaches the next alerts at once.
  import { useSettings } from './state.svelte';

  const s = useSettings();
  const config = $derived(s.view?.config);
  const pad = (n: number) => String(n).padStart(2, '0');
  const HOURS = [6, 7, 8, 9, 10, 11, 12].map((hour) => `${pad(hour)}:00`);
  // An hour written in the file stays, and is offered in its place.
  const hours = $derived(config && !HOURS.includes(config.alert_no_hour) ? [...HOURS, config.alert_no_hour].sort() : HOURS);

  // A choice that was not saved never stays shown: the select goes back to the one in use.
  async function keep(e: Event & { currentTarget: HTMLSelectElement }, key: string, inUse: () => string | undefined) {
    const select = e.currentTarget;
    const minutes = Number(select.value);
    await s.save('alerts', key, Number.isNaN(minutes) ? select.value : minutes);
    if (s.error) select.value = inUse() ?? '';
  }
</script>

<div class="rows-group" id="alerts">
  <h2>Alerts</h2>
  <div class="rows-card">
    <div class="row" data-words="alerts to-dos tasks due time before reminder notifications">
      <div class="what">To-dos with a time<small>A reminder you asked for comes even when this is off.</small></div>
      <select aria-label="To-dos with a time" value={config?.alert_todos} onchange={(e) => keep(e, 'todos', () => config?.alert_todos)}>
        <option value="0">At the time</option>
        {#each ['5', '10', '15', '30'] as minutes (minutes)}<option value={minutes}>{minutes} minutes before</option>{/each}
        <option value="off">Off</option>
      </select>
    </div>
    <div class="row" data-words="alerts meetings calendar google events before join notifications">
      <div class="what">Meeting alerts<small>Google Calendar shows its own alerts too. If you see two, turn one off.</small></div>
      <select aria-label="Meeting alerts" value={config?.alert_meetings} onchange={(e) => keep(e, 'meetings', () => config?.alert_meetings)}>
        <option value="calendar">As in Google Calendar, and 2 minutes before</option>
        <option value="join">Only 2 minutes before</option>
        <option value="off">Off</option>
      </select>
    </div>
    <div class="row" data-words="alerts day no hour means tomorrow monday remind later morning">
      <div class="what">A day with no hour means<small>When a to-do comes back on a day you pick, type or say without an hour.</small></div>
      <select aria-label="A day with no hour means" value={config?.alert_no_hour} onchange={(e) => keep(e, 'no_hour', () => config?.alert_no_hour)}>
        {#each hours as hour (hour)}<option value={hour}>{hour}</option>{/each}
      </select>
    </div>
  </div>
</div>
