// A stand-in for Tauri's API in a plain browser, for the screenshot checks: commands answer from
// these fixtures (synthetic data only, never a real dictation), events never fire. A command
// missing here answers null.
(() => {
  const now = Date.UTC(2026, 10, 27, 9, 30);
  // The actions as home.rs `actions` lists them for a dictation with text, audio and a dictionary.
  const actions = [
    { id: 'details', label: 'Details', key: 'Space' },
    { id: 'copy', label: 'Copy', key: '⌘C' },
    { id: 'paste', label: 'Paste again', key: '↵' },
    { id: 'correct', label: 'Correct for ground truth', key: '⌘E' },
    { id: 'fix', label: 'Fix a word', key: '⌘F' },
    { id: 'undo-edit', label: 'Undo AI edit', key: '' },
    { id: 'retry', label: 'Retry transcript', key: '⌘R' },
    { id: 'save-audio', label: 'Save audio…', key: '⌘S' },
    { id: 'delete', label: 'Delete', key: '⌘⌫' },
  ];
  const item = (id, minutes, text, app) => ({ id, started_ms: now - minutes * 60000, app, language: 'en', text, state: 'done', message: null, has_audio: true, sample: false, audio_ms: 12000, heard: text.toLowerCase().replace(/[.,]/g, '') + ' um', actions });
  const long = 'Send the weekly update to the team before lunch. Mention that the release moved to Thursday, that the design review is done, and ask who can take the support rotation next week.';
  // Spec 267: the first Correct asks to keep samples; once agreed, it saves.
  let agreed = false;
  // The quick sheet's Today: Home's Today block cut to the next event (sheet.rs `limit_today`).
  const sheetToday = () => {
    const page = structuredClone(fixtures.home_today);
    page.meetings = page.meetings.filter((m) => !m.past).slice(0, 1);
    page.waiting = [];
    return page;
  };
  const sheetWaiting = [
    { from: 'connector', summary: 'Allow HyperMe to create a draft?', review: { kind: 'account', account: 'google:personal' } },
    { from: 'stale_task', summary: 'Renew the passport', review: { kind: 'today', task: 9 } },
  ];
  const fixtures = {
    home_info: { history: true, dictionary: true, unknown_settings: 0, dictation_key: 'Fn' },
    home_sections: [
      { id: 'home', title: 'Home', page: 'home.html', shortcut: '⌘1' },
      { id: 'history', title: 'History', page: 'home.html', shortcut: '⌘2' },
      { id: 'dictionary', title: 'Dictionary', page: 'home-dictionary.html', shortcut: '⌘3' },
    ],
    home_blocks: [],
    meetings_waiting: [],
    // Spec 12: a fresh install, with nothing learned and learning from Chat off.
    knowledge_waiting: 0,
    knowledge_settings: { folder: 'HyperMe, in your home folder', made: false, synced: null, models: [], model: null, month_usd: null, spent_usd: 0, chat: 'no_model', stopped: null },
    // Spec 235: Insights, with 26 weeks of synthetic days ending Sunday 29 November 2026. Each
    // earlier page repeats the pattern; the third has nothing before it.
    insights: ({ page }) => {
      const grid = [];
      const end = Date.UTC(2026, 10, 29) - page * 182 * 86400000;
      for (let i = 181; i >= 0; i--) {
        const d = new Date(end - i * 86400000);
        const k = (i * 37 + 11) % 23;
        const future = page === 0 && i < 2;
        const words = future || k < 6 ? 0 : k * 41;
        grid.push({ day: d.toISOString().slice(0, 10), words, commands: words ? k % 4 : 0, top_app: words ? ['Slack', 'Mail', 'Notes'][k % 3] : null });
      }
      return {
        words_week: 4812, words_all: 61240, seconds_saved_week: 5640, seconds_saved_all: 68400,
        speaking_speed: 148, streak_current: 12, streak_longest: 31, grid, earlier: page < 2,
        outcomes: [
          { label: 'Done', week: 22, all: 131 }, { label: 'Confirmed', week: 8, all: 44 },
          { label: 'Dropped', week: 3, all: 17 }, { label: 'Undone', week: 2, all: 9 },
          { label: 'Failed', week: 1, all: 8 }, { label: 'Took too long', week: 1, all: 3 },
        ],
        questions_week: 19, questions_all: 96, tasks_week: 23, tasks_all: 140,
        replacements_week: 86, cleanup_words_week: 410,
        top_apps: [
          { app: 'Slack', words: 9120 }, { app: 'Claude', words: 6480 }, { app: 'Mail', words: 4210 },
          { app: 'Notes', words: 1830 }, { app: 'Linear', words: 960 },
        ],
      };
    },
    insights_reset: null,
    // Spec 232: the Calendar section's range, with invented events only. Today is Friday
    // 27 November 2026; the cache holds 23 November to 6 December, so a day outside it is
    // fetched (`fetch`), and stays loading until then. One day (Day view) shows the same five
    // events on every day; a week (Week view, slice A3) varies them by weekday, from two
    // accounts, so each block carries its account word (R-6).
    calendar_range: ({ from, to, fetch }) => {
      const at = (day) => new Date(`${day}T12:00:00`);
      const next = (day) => { const d = at(day); d.setDate(d.getDate() + 1); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };
      const list = [];
      for (let day = from; day < to && list.length < 7; day = next(day)) list.push(day);
      const outside = list.some((day) => day < '2026-11-23' || day > '2026-12-06');
      const week = list.length > 1;
      const showEvents = !outside || fetch;
      const block = (event, start, end, column = 0, columns = 1, past = false) => ({ event, task: null, start, end, column, columns, past });
      const chip = (id, title, start) => ({ event: null, task: { id, title, marks: [], stale: false, rolled: 0 }, start, end: start + 30, column: 0, columns: 1, past: false });
      const task = (id, title) => ({ id, title, marks: [], stale: false, rolled: 0 });
      const days = list.map((day) => {
        const d = at(day);
        const weekday = d.toLocaleDateString('en-GB', { weekday: 'long' });
        const today = day === '2026-11-27';
        // The accounts in the order Settings has them: work, then personal; Day's fixture has one.
        const ev = (key, title, time, extra = {}) => ({ key, title, account: null, colour: week && key.startsWith('google:personal') ? 1 : 0, time, when: `${weekday.slice(0, 3)} ${d.getDate()} ${d.toLocaleDateString('en-GB', { month: 'short' })}, ${time}`, join: false, google: false, link_text: null, ...extra });
        if (!week) {
          return {
            day, weekday, date: String(d.getDate()), today,
            all_day: showEvents ? [ev('google:personal/off', 'Offsite planning', 'All day', { google: true })] : [],
            tasks: [task(11, 'Book the dentist'), task(12, 'Renew the parking permit')],
            timed: [
              ...(showEvents ? [
                block(ev('google:personal/a', 'Stand-up', '08:30–08:45'), 510, 525, 0, 1, today),
                block(ev('google:personal/b', 'Team call', '11:00–12:00', { join: true }), 660, 720, 0, 2),
                block(ev('google:personal/c', 'Design review', '11:30–12:30', { link_text: 'zoommtg://example/123' }), 690, 750, 1, 2),
                block(ev('google:personal/d', 'Lunch with Sam', '13:30–14:30'), 810, 870),
                block(ev('google:personal/e', 'Dentist', '17:00–17:45', { google: true }), 1020, 1065),
              ] : []),
              chip(13, 'Send the weekly update', 960),
            ],
            now: today ? 570 : null,
          };
        }
        const n = d.getDay();
        const work = (id, title, time, extra) => ev(`google:work/${day}-${id}`, title, time, { account: 'work', ...extra });
        const home = (id, title, time, extra) => ev(`google:personal/${day}-${id}`, title, time, { account: 'personal', ...extra });
        const weekend = n === 0 || n === 6;
        // As Google's events come: an event over several days keeps one key in each of them
        // (the trip, Wednesday to Friday; the deploy, Thursday 23:00 to Friday 01:00).
        const trip = ev('google:personal/trip', 'Trip to Lisbon', 'All day', { account: 'personal' });
        const deploy = (time) => ev('google:work/deploy', 'Night deploy', time, { account: 'work' });
        const all_day = !showEvents ? [] : [...(n >= 3 && n <= 5 ? [trip] : []), ...(n === 5 ? [work('off', 'Offsite planning', 'All day', { google: true })] : [])];
        const tasks = n === 1 ? [task(21, 'Pay the electricity bill')] : n === 5 ? [task(11, 'Book the dentist'), task(12, 'Renew the parking permit')] : n === 2 ? [task(22, 'Call the plumber'), task(23, 'Order printer paper'), task(24, 'Water the plants'), task(25, 'Return the library books'), task(26, 'Reply to the school')] : [];
        const timed = !showEvents ? [] : weekend ? (n === 6 ? [block(home('run', 'Long run', '09:00–10:30'), 540, 630)] : []) : [
          block(work('standup', 'Stand-up', '08:30–08:45'), 510, 525, 0, 1, today),
          ...(n === 5 ? [
            block(work('call', 'Team call', '11:00–12:00', { join: true }), 660, 720, 0, 2),
            block(work('review', 'Design review', '11:30–12:30'), 690, 750, 1, 2),
            block(home('lunch', 'Lunch with Sam', '13:30–14:30'), 810, 870),
          ] : []),
          ...(n === 2 ? [block(work('plan', 'Sprint planning', '10:00–11:30'), 600, 690)] : []),
          ...(n === 4 ? [block(home('gym', 'Gym', '18:00–19:00'), 1080, 1140), block(work('one', 'One to one', '15:00–15:30', { join: true }), 900, 930)] : []),
        ];
        if (showEvents && n === 4) timed.push(block(deploy('23:00–01:00'), 1380, 1440));
        if (showEvents && n === 5) timed.push(block(deploy('23:00–01:00'), 0, 60));
        if (n === 5) timed.push(chip(13, 'Send the weekly update', 960));
        if (n === 1) timed.push(chip(27, 'Submit the expense report', 720));
        timed.sort((a, b) => a.start - b.start);
        return { day, weekday, date: String(d.getDate()), today, all_day, tasks, timed, now: today ? 570 : null };
      });
      const first = at(list[0]);
      const last = at(list[list.length - 1]);
      const title = week
        ? `${first.getDate()}${first.getMonth() === last.getMonth() ? '' : ` ${first.toLocaleDateString('en-GB', { month: 'long' })}`} – ${last.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' })}`
        : first.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).replace(',', '');
      return {
        from, to, title,
        days, outside, fetched: !outside || fetch, stale: false, no_account: false,
        sign_in: [], failed: [], scope_missing: [], offline: false, withheld: [], freshness: 'Updated 09:12',
      };
    },
    calendar_view_get: 'day',
    calendar_view_set: null,
    calendar_refresh: true,
    calendar_open: null,
    calendar_leave: null,
    tasks_act: null,
    home_attention: false,
    home_stats: { words_this_week: 1840, seconds_saved: 2460 },
    home_page: [item(4, 5, long, 'Mail'), item(3, 12, 'Send the weekly update to the team before lunch.', 'Mail'), item(2, 95, 'Remind me to review the design tokens pull request.', 'Slack'), item(1, 1500, 'The quick brown fox jumps over the lazy dog.', 'Notes')],
    home_search: [],
    chat_clear: null,
    answer_copy: null,
    chat_info: { keep_chats: true, provider: 'groq', model: 'openai/gpt-oss-20b' },
    chat_threads: [],
    chat_search: [],
    chat_turns: [],
    chat_thread: null,
    chat_ask: 1,
    chat_regenerate: 1,
    chat_delete: null,
    chat_open_link: null,
    chat_open_used: null,
    commands_page: [],
    command_undo: 'undone',
    command_delete: null,
    command_retry: null,
    command_trace: null,
    chat_cancel: null,
    chat_close: null,
    answer_paste: null,
    answer_paste_words: null,
    answer_open: null,
    answer_retry: null,
    home_correct: ({ text, agreed: yes }) => {
      if (!agreed && !yes) return { outcome: 'needs_agreement' };
      agreed = true;
      return { outcome: 'saved', text: text.trim(), changed: true };
    },
    home_item: ({ id }) => ({ ...item(id, 12, 'Send the weekly update to the whole team before lunch.', 'Mail'), sample: true }),
    home_failed: [],
    history_trace: {
      bars: [
        { stage: 'speech', start_ms: 10, duration_ms: 352 },
        { stage: 'dictionary', start_ms: 362, duration_ms: 4 },
        { stage: 'cleanup', start_ms: 366, duration_ms: 211 },
        { stage: 'insert', start_ms: 577, duration_ms: 48 },
      ],
      speech: ['Speechmatics'], cleanup: ['Groq', 'Llama 3.3'], outcome: 'pasted',
    },
    // Specs/1291-alerts, R-20: "Remind me later" at the checks' fixed time, Friday 9:30.
    tasks_remind_choices: [
      { key: 1, label: 'In 30 minutes', at: '10:00' },
      { key: 2, label: 'In 1 hour', at: '10:30' },
      { key: 3, label: 'In 3 hours', at: '12:30' },
      { key: 4, label: 'Tomorrow', at: 'Sat 28, 09:00' },
      { key: 5, label: 'Monday', at: 'Mon 30, 09:00' },
    ],
    home_today: {
      lines: [
        // #1029: a mail task (sender, then subject, Reply and Draft), a GitHub and a Linear
        // mirror, and one added by hand, each with its source tag.
        // #1167: the two mirrors carry their issue's page, so they offer Open.
        { id: 1, title: 'Review the design tokens pull request', marks: ['new'], rolled: 0, source: { key: 'github', label: 'GitHub' }, link: 'https://github.com/example/app/issues/12' },
        { id: 2, title: 'Send the weekly update', marks: ['due today'], rolled: 0, source: { key: 'linear', label: 'Linear' }, link: 'https://linear.app/example/issue/OPS-7/send-the-weekly-update' },
        { id: 3, title: 'Book the team offsite room', marks: [], rolled: 0, source: { key: 'you', label: 'You' } },
        { id: 4, title: 'Slides for the quarterly planning review', sender: 'Alexandra Moreno-Villanueva', marks: [], rolled: 0, reply: true, source: { key: 'mail', label: 'Mail' } },
      ],
      done_today: 2, waiting: [], tomorrow: '2026-11-28', later: [],
      meetings: [
        { title: 'Stand-up', start: '09:30', end: '09:45', past: true, now: false, starts_in_min: null, link: null },
        { title: 'Design review', start: '11:00', end: '12:00', past: false, now: false, starts_in_min: 90, link: 'https://example.com' },
      ],
    },
    // Spec 391, slice 3: the quick sheet's reads (sheet.rs), cut from the same fixtures as Home.
    sheet_open: () => ({
      tab: 'today',
      today: { page: sheetToday(), count: 4 },
      waiting: sheetWaiting,
      empty: ['Nothing for today yet. Ask "Hyper, add a task …"', 'Nothing waiting', 'No chats yet', 'No dictations yet'],
    }),
    sheet_today: () => ({ page: sheetToday(), count: 4 }),
    home_waiting: () => sheetWaiting,
    sheet_closed: null,
    sheet_pop_out: null,
    sheet_review: null,
    sheet_close: null,
    sheet_touched: null,
    tasks_act: null,
    tasks_close_at_source: 'Closed in GitHub',
    home_copy: null,
    home_paste: { pasted: true, notice: null },
    home_retry: null,
    dictionary_suggested: 2,
    // Invented words only (#369): one word with more misspellings than fit on a line, one with a
    // learned misspelling, one with none.
    dictionary_view: {
      entries: [
        { written: 'Zentrix', heard: ['zen trix', 'sun trix', 'sentrix', 'zentrics', 'send tricks', 'xen trix', 'zen tricks', 'sen trix', 'zentrix group', 'centrix'] },
        { written: 'Quorbit', heard: ['corbit'] },
        { written: 'Ruiz', heard: [] },
      ],
      suggestions: [], learned: [{ written: 'Quorbit', heard: 'corbit' }], learning: true,
      path: '~/Library/Application Support/HyperMe/dictionary.toml',
    },
    settings_pending: null,
    microphones_list: { ordered: false, microphones: [
      { name: 'MacBook Pro Microphone', connected: true, default: true },
      { name: 'Studio USB Microphone', connected: true, default: false },
    ], last_used: 'MacBook Pro Microphone' },
    onboarding_checks: { accessibility: true, input_monitoring: false, host_app: null, bundled: true, speech_provider: 'groq', cleanup_provider: 'groq' },
    onboarding_can_continue: true,
    // The installed app (#849); a check of the dev app overrides it.
    this_copy: { name: 'HyperMe', listens_to_keys: true, writing: { name: 'Accessibility', steps: null } },
    onboarding_keys_screen: { speech: 'Groq', cleanup: 'Groq', free_credit: 'Groq has a free tier.', other_keys: [], choices: [
      { label: 'Light', minutes_per_day: 10, detail: '10 minutes a day, about', shown_as: 'About $0.40 a month', speech_usd: 0.3, cleanup_usd: 0.1 },
      { label: 'Daily', minutes_per_day: 30, detail: '30 minutes a day, about', shown_as: 'About $1.20 a month', speech_usd: 0.9, cleanup_usd: 0.3 },
      { label: 'Heavy', minutes_per_day: 90, detail: '90 minutes a day, about', shown_as: 'About $3.60 a month', speech_usd: 2.7, cleanup_usd: 0.9 } ] },
    settings_view: {
      config: { hotkey: 'fn', min_hold_ms: 150, max_length_s: 300, short_dictation_words: 4, sounds: true, show_while_idle: true, built_in_mic_with_bluetooth: true, speech_provider: 'groq', english_and_spanish_only: true, work_it_out: false, speech_model: 'whisper-large-v3-turbo', speech_endpoint: '', cleanup_provider: 'groq', cleanup_model: 'llama-3.3-70b-versatile', cleanup_endpoint: '', reasoning_effort: 'none', deadline_ms: 800, history: true, retention_days: 30, size_limit_mb: 500, keep_traces: true, keep_chats: true, chats_retention_days: 30, keep_usage: true, timing_log: false, sheet_hotkey: null, sheet_hotkey_clash: null, alert_todos: '10', alert_meetings: 'calendar', alert_no_hour: '09:00' },
      config_error: null, config_warnings: [], config_path: '~/Library/Application Support/HyperMe/config.toml',
      keys: { speech: true, cleanup: true }, destinations: [],
      roles: [
        { role: 'speech', label: 'Speech', provider: 'groq', model: 'whisper-large-v3-turbo', reasoning_effort: null, fallback: null, language_hints: false, providers: [
          { id: 'groq', name: 'Groq', recommended: true, key_required: true, has_key: true, has_key_page: true, key_note: null, models: [{ id: 'whisper-large-v3-turbo', reasoning_effort: ['off'] }] },
          { id: 'speechmatics', name: 'Speechmatics', recommended: false, key_required: true, has_key: false, has_key_page: true, key_note: null, models: [{ id: 'melia-1', reasoning_effort: ['off'] }] } ] },
        { role: 'cleanup', label: 'Cleanup', provider: 'groq', model: 'llama-3.3-70b-versatile', reasoning_effort: 'off',
          fallback: { provider: 'openai', name: 'OpenAI', model: 'gpt-5-mini', ready: true }, language_hints: false, providers: [
          { id: 'groq', name: 'Groq', recommended: true, key_required: true, has_key: true, has_key_page: true, key_note: null, models: [{ id: 'llama-3.3-70b-versatile', reasoning_effort: ['off'] }, { id: 'openai/gpt-oss-120b', reasoning_effort: ['off', 'low', 'medium', 'high'] }] },
          { id: 'openai', name: 'OpenAI', recommended: false, key_required: true, has_key: true, has_key_page: true, key_note: null, models: [{ id: 'gpt-5-mini', reasoning_effort: ['off', 'low'] }] },
          { id: 'local', name: 'Local server', recommended: false, key_required: false, has_key: false, has_key_page: false, key_note: null, models: [] } ] },
      ],
      setup: { accessibility: true, input_monitoring: true, microphone_blocked: false, host_app: null }, version: '0.1.0', bubble: false,
      // Spec 1037, R-10, R-14: Advanced's "Voice commands model" row, under Automatic.
      commands: { automatic: true, line: "Automatic: Anthropic claude-haiku-5-5, the most accurate of your providers on HyperMe's command test (December 2026)",
        provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-haiku-5-5', reasoning: 'low', levels: ['off', 'low', 'medium', 'high'], options: [
          { provider: 'groq', provider_name: 'Groq', model: 'openai/gpt-oss-120b', level: null },
          { provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-haiku-5-5', level: 'low' },
          { provider: 'anthropic', provider_name: 'Anthropic', model: 'claude-sonnet-5-5', level: null } ],
        // Spec 922, R-7: the catalogue has no model that passed yet.
        agent: { provider_name: '', model: '', on_this_mac: false, why_not: "It does nothing yet: no model that passed HyperMe's test is set for it." } },
    },
    connectors_view: { rows: [], setup: [], choices: [{ id: 'google', name: 'Google', note: 'Mail and calendar', ready: true }], privacy: null, pages: [], sheets: {} },
    diagnostics_view: { stages: [], warnings: '' },
    models_list: { models: [], notice: null },
    provider_hint: { cost: 'About $0.40 a month for 30 minutes a day', speed: '310 ms median', source: null, mine: null },
  };
  // Insights' fixture, for a check that wraps it (a slow answer, review of PR 340).
  window.__fixtureInsights = fixtures.insights;
  // Calendar's day, for checks that change a field of it (spec 232).
  window.__fixtureCalendar = fixtures.calendar_range;
  // Week's bars (#1378), as Rust makes them from the days' own lists (`calendar::bars`). `cut` says
  // which events go on outside the range: { key: { before: true, after: true } }.
  window.__fixtureBars = (days, cut = {}) => {
    const bars = [];
    days.forEach((day, i) =>
      day.all_day.forEach((e) => {
        const seen = bars.find((b) => b.key === e.key);
        if (seen) seen.days = i - seen.first + 1;
        else bars.push({ key: e.key, title: e.title, first: i, days: 1, before: false, after: false, ...cut[e.key] });
      }),
    );
    const text = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
    bars.sort((a, b) => a.first - b.first || b.days - a.days || text(a.title, b.title) || text(a.key, b.key));
    const free = [];
    return bars.map(({ title, ...bar }) => {
      let row = free.findIndex((day) => day <= bar.first);
      if (row < 0) row = free.length;
      free[row] = bar.first + bar.days;
      return { ...bar, row };
    });
  };
  // History's first page, for a check that changes it (#370).
  window.__fixtureHomePage = fixtures.home_page;
  // Home's Today, for a check that adds Later's days (#531).
  window.__fixtureHomeToday = fixtures.home_today;
  // Settings, for a check that puts Speechmatics in the speech role (issue 1025).
  window.__fixtureSettings = fixtures.settings_view;
  window.__mockCalls = [];
  // Every command with its arguments, for checks that look at what a page saved.
  window.__mockInvokes = [];
  // Every event the page sent, for checks that look at what it told the app.
  window.__mockEmitted = [];
  window.__TAURI__ = {
    core: {
      invoke: async (cmd, args) => {
        window.__mockCalls.push(cmd);
        window.__mockInvokes.push({ cmd, args });
        const overrides = window.__mockOverrides || {};
        const f = cmd in overrides ? overrides[cmd] : fixtures[cmd];
        let answer = typeof f === 'function' ? f(args) : structuredClone(f === undefined ? null : f);
        // From the lists as a check left them, so changing an event changes its bar.
        if (cmd === 'calendar_range') {
          answer = await answer;
          if (answer?.days && !answer.bars) answer.bars = window.__fixtureBars(answer.days);
        }
        // A check that needs a few fields of the Settings view changed sets
        // `window.__mockSettingsPatch` (Privacy's provider rows, spec 151 AC-16; the config's
        // unknown keys, #327); every other page keeps the fixture.
        if (cmd === 'settings_view' && window.__mockSettingsPatch) Object.assign(answer, window.__mockSettingsPatch);
        return answer;
      },
    },
    event: { listen: async () => () => {}, emit: async () => {} },
  };
  // The same stand-in for pages built with @tauri-apps/api (app/web, spec 257), which call
  // Tauri's internals. Events fire only when a check sends one with `window.__mockEmit`.
  const callbacks = new Map();
  const listeners = new Map();
  let next = 1;
  window.__TAURI_INTERNALS__ = {
    // The window the page runs in, for @tauri-apps/api/window (Home's close question, #370).
    metadata: { currentWindow: { label: 'home' }, currentWebview: { windowLabel: 'home', label: 'home' } },
    transformCallback: (callback) => { const id = next++; callbacks.set(id, callback); return id; },
    unregisterCallback: (id) => callbacks.delete(id),
    invoke: async (cmd, args) => {
      if (cmd === 'plugin:event|listen') {
        listeners.set(args.event, [...(listeners.get(args.event) || []), args.handler]);
        return args.handler;
      }
      if (cmd === 'plugin:event|emit') window.__mockEmitted.push({ event: args.event, payload: args.payload });
      if (cmd.startsWith('plugin:event|')) return null;
      return window.__TAURI__.core.invoke(cmd, args);
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (event, id) => listeners.set(event, (listeners.get(event) || []).filter((h) => h !== id)),
  };
  window.__mockEmit = (event, payload) => {
    for (const id of listeners.get(event) || []) callbacks.get(id)?.({ event, id, payload });
  };
})();
