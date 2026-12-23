<script lang="ts">
  // Advanced: deadlines, thresholds and endpoints, shown with "Show advanced" in General.
  import { commands } from '../lib/ipc';
  import Setting from './Setting.svelte';
  import StateMark from './StateMark.svelte';
  import { mark, testing, useSettings, type Mark } from './state.svelte';

  let { on }: { on: boolean } = $props();
  const s = useSettings();

  // Spec 1037, R-10, R-10a, R-14, R-16: the Commands model. "Automatic" first, then every model
  // that calls tools of each provider with a key, each with the level it is picked at.
  const c = $derived(s.view?.commands ?? null);
  const groups = $derived.by(() => {
    const options = c?.options ?? [];
    const providers = options.map((o) => o.provider).filter((p, i, all) => all.indexOf(p) === i);
    return providers.map((p) => {
      const own = options.filter((o) => o.provider === p);
      return { id: p, name: own[0]?.provider_name ?? p, options: own };
    });
  });
  const value = (provider: string, model: string) => provider + '\t' + model;
  const picked = $derived(c && !c.automatic ? value(c.provider, c.model) : '');
  // A pick the menu does not offer (its provider lost its key, or a model typed by hand) is
  // still shown, so the menu never reads blank (review of PR 1105).
  const unlisted = $derived(picked !== '' && !c?.options.some((o) => value(o.provider, o.model) === picked));
  let testMark = $state<Mark | null>(null);

  async function pick(v: string) {
    testMark = null;
    const [provider, model] = v.split('\t');
    const level = c?.options.find((o) => o.provider === provider && o.model === model)?.level ?? null;
    try {
      await commands.commandsModelSet(v ? (provider ?? null) : null, model ?? '', level);
      s.error = '';
    } catch (e) {
      s.fail(e);
    }
    await s.refresh();
  }

  // Test tests the model shown: the one Automatic chose, or the one picked (R-16).
  async function test() {
    if (!c) return;
    testMark = testing;
    try {
      const ms = await commands.keyTest('commands', c.provider, c.model);
      testMark = mark(true, `Works · answered in ${ms} ms`, '');
    } catch (e) {
      testMark = mark(false, '', String(e));
    }
  }
</script>

<section id="advanced" class:on>
  <h1>Advanced</h1>
  <p class="lead">For tuning. Everything is also in the config file.</p>
  {#if c}
    <div class="row" id="commands-model" data-words="voice commands model automatic tools hyper">
      <div class="what">
        Voice commands model
        <small id="commands-model-line">{c.automatic ? c.line : `${c.provider_name} ${c.model}`}</small>
        <StateMark small mark={testMark} id="commands-model-state" />
      </div>
      <div class="controls">
        <select aria-label="Voice commands model" value={picked} onchange={(e) => pick(e.currentTarget.value)}>
          <option value="">Automatic</option>
          {#if c && unlisted}<option value={picked}>{c.provider_name} {c.model} (not in the list)</option>{/if}
          {#each groups as g (g.id)}
            <optgroup label={g.name}>
              {#each g.options as o (o.model)}
                <option value={value(o.provider, o.model)}>{o.model} · {o.level ?? 'default'}</option>
              {/each}
            </optgroup>
          {/each}
        </select>
        {#if !c.automatic && c.levels.length > 0}
          <!-- R-10a: the level control only for a pick; Automatic runs at the measured level. -->
          <select aria-label="Voice commands reasoning" value={c.reasoning ?? ''} onchange={(e) => s.save('commands', 'reasoning_effort', e.currentTarget.value).then(() => s.refresh())}>
            <option value="">Provider default</option>
            {#each c.levels as l (l)}<option value={l}>{l}</option>{/each}
          </select>
        {/if}
        <button onclick={test}>Test</button>
      </div>
    </div>
  {/if}
  <div class="row" data-words="cleanup deadline raw">
    <div class="what">Cleanup deadline (ms)<small>After it, the raw transcript is pasted. Long dictations get up to 1750 ms more.</small></div>
    <Setting section="cleanup" key="deadline_ms" field="deadline_ms" type="number" min={100} max={10000} />
  </div>
  <div class="row" data-words="minimum hold tap">
    <div class="what">Minimum hold (ms)</div>
    <Setting section="dictation" key="min_hold_ms" field="min_hold_ms" type="number" min={50} max={2000} />
  </div>
  <div class="row" data-words="maximum length">
    <div class="what">Maximum length (s)</div>
    <Setting section="dictation" key="max_length_s" field="max_length_s" type="number" min={5} max={600} />
  </div>
  <div class="row" data-words="short dictation words">
    <div class="what">Short dictation (words)<small>Fewer words skip cleanup.</small></div>
    <Setting section="dictation" key="short_dictation_words" field="short_dictation_words" type="number" min={0} max={50} />
  </div>
  <div class="row" data-words="speech endpoint url region">
    <div class="what">Speech endpoint<small>Overrides the provider's own address, such as another region.</small></div>
    <Setting section="speech" key="endpoint" field="speech_endpoint" type="text" />
  </div>
  <div class="row" data-words="cleanup endpoint url proxy">
    <div class="what">Cleanup endpoint<small>Overrides the provider's own address. A new host is better added as a custom endpoint in Providers.</small></div>
    <Setting section="cleanup" key="endpoint" field="cleanup_endpoint" type="text" />
  </div>
  <div class="row" data-words="config file toml">
    <div class="what">Config file<small>{s.view?.config_path ?? ''}</small></div>
    <button onclick={() => commands.settingsOpen('config')}>Open config file</button>
  </div>
</section>

<style>
  .controls { display: flex; gap: var(--space-2); align-items: center; flex: none; }
</style>
