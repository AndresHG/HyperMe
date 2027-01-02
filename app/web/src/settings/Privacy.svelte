<script lang="ts">
  // Privacy: where audio and text go (specs/96, R-29: every provider set, fallbacks included, and
  // what each one receives), what stays on this Mac, and the connected accounts' rules.
  import { commands, type Destination, type SamplesView } from '../lib/ipc';
  import { Button } from '../lib/ui';
  import Setting from './Setting.svelte';
  import { useSettings } from './state.svelte';

  let { on }: { on: boolean } = $props();
  const s = useSettings();
  const config = $derived(s.view?.config);
  const privacy = $derived(s.connectors?.privacy);
  const retention = $derived(config?.retention_days ?? null);

  // Voice edits send the selected text to the cleanup provider (spec 151, AC-16); words said over
  // a selection that no command knows are taken as one.
  const SENT = $derived({
    cleanup: 'The transcript, the app name, your dictionary and, when Hyper takes your words as an edit, the selected text',
    // What a command sends to the Commands model: the selected text only when its words seem to
    // refer to it, or by the card's key (#1567).
    commands:
      'Your command, the date, time and time zone, the app name, your dictionary, the names of your connected accounts, and the text you have selected if your words seem to refer to it or you choose “Include the selected text”,',
  });
  // The one speech provider that also takes the dictionary's words (#1043; `set_terms`).
  const sent = (d: Destination) =>
    d.role !== 'speech' ? `${SENT[d.role]} go` : d.name === 'AssemblyAI' ? 'Your audio and words from your dictionary go' : 'Your audio goes';
  const what = (d: Destination) => (d.on_this_mac ? 'Stays on this Mac' : `${sent(d)} to ${d.name}`);
  // Spec 922, R-18: who gets what Hyper reads, while anything can reach it: a chat it started goes
  // on when new requests do not (`why_not`).
  const agent = $derived(config?.work_it_out && s.view?.commands?.agent.model ? s.view?.commands?.agent : null);
  const when = (d: Destination) =>
    d.fallback_for ? `Only if ${d.fallback_for} fails` : d.role === 'speech' ? 'Dictation speech' : d.role === 'commands' ? 'Voice commands' : 'Dictation cleanup';

  // Spec 267, R-12: corrected dictations kept as ground truth, outside the history's retention.
  let samples = $state<SamplesView | null>(null);
  let confirmDelete = $state(false);
  const loadSamples = () => commands.samplesView().then((v) => (samples = v)).catch(() => (samples = null));
  $effect(() => {
    if (on) loadSamples();
  });
  const size = (bytes: number) => (bytes < 1_000_000 ? `${Math.ceil(bytes / 1000)} KB` : `${(bytes / 1_000_000).toFixed(1)} MB`);
  async function deleteSamples() {
    confirmDelete = false;
    await commands.samplesDeleteAll().catch(() => {});
    await loadSamples();
  }

  function keep(e: Event & { currentTarget: HTMLSelectElement }) {
    const v = e.currentTarget.value;
    s.save('history', 'retention_days', v === 'unlimited' ? 'unlimited' : Number(v));
  }

  // Chat's own retention and Clear chats (spec 271, R-19, R-19a).
  const chatDays = $derived(config?.chats_retention_days ?? null);
  let confirmClearChats = $state(false);
  function keepChats(e: Event & { currentTarget: HTMLSelectElement }) {
    const v = e.currentTarget.value;
    s.save('history', 'chats_retention_days', v === 'unlimited' ? 'unlimited' : Number(v));
  }
  async function clearChats() {
    confirmClearChats = false;
    await commands.chatClear().catch(() => {});
  }
</script>

<section id="privacy" class:on>
  <h1>Privacy</h1>
  <p class="lead">
    Audio and text go only to the providers listed here, under your keys. Connected accounts follow the rules at the bottom of this page. There is no
    telemetry. A dictation's audio stays on this Mac so a dropped connection never loses it.
  </p>
  <div data-words="providers speech cleanup fallback where audio text goes privacy meetings notes deep tasks claude code">
    {#each s.view?.destinations ?? [] as d (d.role + d.name + d.fallback_for)}
      <div class="row">
        <div class="what">{d.name}{d.fallback_for ? ' (fallback)' : ''}<small>{when(d)} · {d.model}</small></div>
        <span class="faint">{what(d)}</span>
      </div>
    {/each}
    {#if agent}
      <div class="row">
        <div class="what">{agent.provider_name}<small>Let Hyper work things out · {agent.model}</small></div>
        <span class="faint">{agent.on_this_mac
          ? 'Stays on this Mac, but for a mail it writes a reply to. Only the search words and days go to Google. A to-do it prepares is added to your list, an event to your Google Calendar and a reply to your Gmail drafts, only if you confirm it. To write a reply, the last messages of that thread and your messages in the chat go to the model that writes your emails'
          : `The mails Hyper opens go to ${agent.provider_name} with their text: who wrote them and to whom, their dates and subjects, the other messages of the thread and the names of attachments, not the attachments. A very long thread is cut. Of the mails it only finds, the sender, date, subject and first lines go. So do your words, the date and time zone, the titles and times of the events it finds, with the names of the people invited but not their email addresses, and the titles, state and dates of your open to-dos, those from meetings, GitHub, Linear and mail included. A meeting's notes and text do not go. The search words and days go to Google. A to-do it prepares is added to your list, an event to your Google Calendar and a reply to your Gmail drafts, only if you confirm it. To write a reply, the last messages of that thread and your messages in the chat go to the model that writes your emails`}</span>
      </div>
    {/if}
    <!-- By the rule a new meeting follows (#1578; spec 1293, R-27). With the notes off, Make notes still
         sends the text, so the line stays and says to whom. -->
    {#if s.meetings && !s.meetings.too_old}
      <div class="row" id="privacy-meetings">
        <div class="what">{s.meetings.notes_go_to || 'Meeting notes'}{#if s.meetings.notes_go_to}<small>Meeting notes</small>{/if}</div>
        <span class="faint">{s.meetings.who_reads} If a service writes a meeting's notes, it gets the meeting's text, never its sound.</span>
      </div>
    {/if}
    <!-- Only while the switch is on (specs/507-check-it, R-11). -->
    {#if s.deep?.on}
      <div class="row" id="privacy-deep-tasks">
        <div class="what">Claude Code<small>Deep tasks</small></div>
        <span class="faint"
          >Up to the last three messages of the email thread, your name, your words, and what a deep task reads, go to your Claude Code and through it to
          Anthropic, under your own account. Its web searches, the addresses it opens and what it asks your tool servers can leave this Mac too.</span
        >
      </div>
    {/if}
  </div>
  <div class="row" data-words="history dictation audio keep">
    <div class="what">
      Dictation history<small
        >Keeps each dictation's audio and text on this Mac. Your commands are kept on this Mac too, with what HyperMe understood, such as a ticket's text,
        for the time set in “Keep for”. If you turn this off, the ones already kept stay for up to 30 days.</small
      >
    </div>
    <Setting section="history" key="enabled" field="history" />
  </div>
  <div class="row" data-words="history retention days unlimited">
    <div class="what">Keep for<small>Older dictations are deleted.</small></div>
    <select value={retention === null ? 'unlimited' : String(retention)} onchange={keep}>
      <option value="30">30 days</option>
      <option value="unlimited">Unlimited</option>
      {#if retention !== null && retention !== 30}<option value={String(retention)}>{retention} days</option>{/if}
    </select>
  </div>
  <div class="row" data-words="history size limit">
    <div class="what">Size limit (MB)<small>The oldest dictations go first.</small></div>
    <Setting section="history" key="size_limit_mb" field="size_limit_mb" type="number" min={10} />
  </div>
  <div class="row" data-words="chats keep questions answers">
    <div class="what">Keep chats<small>Keeps your questions to Hyper and their answers in Chat.</small></div>
    <Setting section="history" key="keep_chats" field="keep_chats" />
  </div>
  <div class="row" data-words="chats retention days unlimited">
    <div class="what">Keep chats for<small>Older chats are deleted. Chats count toward the size limit.</small></div>
    <select value={chatDays === null ? 'unlimited' : String(chatDays)} onchange={keepChats}>
      <option value="30">30 days</option>
      <option value="unlimited">Unlimited</option>
      {#if chatDays !== null && chatDays !== 30}<option value={String(chatDays)}>{chatDays} days</option>{/if}
    </select>
  </div>
  <div class="row" data-words="chats clear delete">
    <div class="what">Clear chats<small>Deletes every chat and its audio. Clearing history leaves chats.</small></div>
    <span class="actions">
      {#if confirmClearChats}
        <Button size="small" onclick={clearChats}>Clear all chats</Button>
        <Button size="small" variant="borderless" onclick={() => (confirmClearChats = false)}>Keep</Button>
      {:else}
        <Button size="small" onclick={() => (confirmClearChats = true)}>Clear chats</Button>
      {/if}
    </span>
  </div>
  <div class="row" data-words="ground truth golden samples corrected benchmark keep audio">
    <div class="what">
      Ground truth<small
        >Dictations you corrected in History, kept with their audio for benchmarks until you delete them.{#if samples?.count}
          {samples.count} {samples.count === 1 ? 'dictation' : 'dictations'}, {size(samples.bytes)}.{/if}</small
      >
    </div>
    <span class="actions">
      <Button size="small" onclick={() => commands.samplesReveal()}>Show in Finder</Button>
      {#if confirmDelete}
        <Button size="small" onclick={deleteSamples}>Delete {samples?.count ?? 0}</Button>
        <Button size="small" variant="borderless" onclick={() => (confirmDelete = false)}>Keep</Button>
      {:else}
        <Button size="small" disabled={!samples?.count} onclick={() => (confirmDelete = true)}>Delete all</Button>
      {/if}
    </span>
  </div>
  <div class="row" data-words="timing traces stages measure keep">
    <div class="what">Keep timing traces<small>Stage timings of each dictation for 30 days, even with history off. Numbers only, never text.</small></div>
    <Setting section="history" key="keep_traces" field="keep_traces" />
  </div>
  <div class="row" data-words="usage stats insights keep counts">
    <div class="what">Keep usage stats<small>Daily counts for Insights, even with history off. Numbers and app names only, never text.</small></div>
    <Setting section="history" key="keep_usage" field="keep_usage" />
  </div>
  <div class="row" data-words="timing log measure">
    <div class="what">Timing log<small>One line of stage timings per dictation, numbers only.</small></div>
    <Setting section="timing" key="log" field="timing_log" />
  </div>
  <!-- Where else a command goes: the classifier is the cleanup model, and a failed Commands model
       hands over to the cleanup fallback or cleanup (spec 27, R-21; spec 1037, R-5; #1567). -->
  <div class="row" data-words="voice commands cleanup fallback provider">
    <div class="what">
      Your cleanup provider and commands<small
        >The words of a command or a question may also go to your cleanup provider, to tell what you are asking for. If the Voice commands provider
        fails or has no key, everything meant for it may go to your cleanup fallback or, if you have none, to your cleanup provider.</small
      >
    </div>
  </div>
  <!-- What a question sends (spec 271, R-14 and R-15). The command router may read it first, and Chat
       and Email have a provider each in config.toml, which Settings does not show (#1567, #1571). -->
  <div class="row" data-words="chat question answers provider">
    <div class="what">
      Questions to Hyper<small
        >HyperMe may first send a question to the Voice commands provider, as it does a command, to tell what you are asking for.</small
      ><small
        >To answer it, HyperMe sends your question, the earlier messages of that chat, the date, time and time zone, and your dictionary to the
        provider config.toml sets for Chat under [models]: Groq, unless you changed it.</small
      ><small
        >In a chat about your day or week, it also sends the titles and times of your meetings and to-dos, the names of the people invited to those meetings, never their email addresses, and which
        to-dos are done or dropped.</small
      ><small
        >A chat about a mail goes to the provider set there for Email instead: also Groq, unless you changed it.</small
      >
    </div>
  </div>
  <!-- Spec 12, R-115: the switch is in Knowledge, with the provider's name. -->
  <div class="row" data-words="knowledge learning chat questions provider">
    <div class="what">
      Learning from Chat<small
        >Off unless you turn it on in Knowledge. When it is on and a chat names somebody or something Hyper knows, all your questions in it go to the
        provider you chose there, private matters too, with what Hyper knows about them and about you, except what is marked private.</small
      >
    </div>
  </div>
  <!-- What a search sends before any Enter (spec 27, R-27 to R-33; the clashes of
       spec 232; spec 381, R-21; #1567). -->
  <div class="row" data-words="searches connected accounts tickets mail">
    <div class="what">
      Searches in your accounts<small
        >When a ticket's card opens, HyperMe searches that GitHub or Linear account for similar issues with the ticket's title, before you press
        Enter.</small
      ><small
        >When an event's card opens, HyperMe may ask your Google Calendar for that day's events, to find clashes.</small
      ><small
        >If you ask for a mail summary and no mail on this Mac matches, HyperMe searches your Gmail with your words.</small
      >
    </div>
  </div>
  {#if privacy}
    <!-- Spec 381, R-34: what a draft, a summary or a follow-up sends. -->
    <div class="row" data-words="mail draft summary answers provider">
      <div class="what">Mail drafts and summaries<small>{privacy.mail_requests}</small></div>
    </div>
  {/if}
  <div class:hidden={!privacy?.accounts.length} data-words="connected accounts google calendar mail privacy">
    <p class="lead" style="margin:var(--space-4) 0 var(--space-1)">Connected accounts</p>
    <div>
      {#each privacy?.accounts ?? [] as a (a.title)}
        <div class="row" data-words="connected account {a.title}">
          <div class="what">
            {a.title}<small>{a.reads.join(' · ')}</small><small>{a.approvals || ''}</small>{#each a.notes as n (n)}<small>{n}</small>{/each}
          </div>
        </div>
      {/each}
    </div>
    <p class="lead" style="margin:var(--space-2) 0 0">{privacy?.where_it_goes ?? ''}</p>
    <p class="lead" style="margin:var(--space-1) 0 0">{privacy?.kept ?? ''}</p>
  </div>
</section>

<style>
  .actions { display: flex; gap: var(--space-2); flex: none; }
</style>
