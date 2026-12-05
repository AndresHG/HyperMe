# AC-20 live check: an event said aloud, on the owner's account

Slice B4 of [spec.md](spec.md). Done once, by hand, by the owner, after B4 is reviewed. It proves
AC-20: signing in again asks Google for the write scope with the read scopes, and an event said
aloud appears in Google Calendar only after ↵ on the card, at the time shown; Esc leaves nothing.

Record **steps and timings only** in `docs/results/2026-12-xx-calendar-event-live.md`: no event
title, no address, no account name, no event id, no time zone name.

## Rules

- One test event, then deleted by hand in Google Calendar. HyperMe has no delete.
- **Never Disconnect the Google account in Settings → Connectors:** Disconnect revokes the token at
  Google, and a revoke ends the whole grant of the owner's OAuth client, including his installed
  HyperMe. Clean-up deletes only the local test entry (step 9).
- Run a **test copy** built from this branch (data in `~/Library/Application Support/HyperMe Dev`),
  not the installed `~/Applications/HyperMe.app`, which stays as it is. Quit the test copy by its
  pid, never by name.
- Only on a build that has the test copy's own Keychain service (`ai.hyperme.connector.dev`, the
  separate PR from the security review of PR 517). Every connector entry of a service lives in
  one shared item that each change rewrites whole, so a test copy on the installed app's service
  (`ai.hyperme.connector`) could lose a token the installed app just refreshed. With that PR, the
  test copy never touches the installed app's item.
- Do not change the speech or cleanup keys in the test copy: those are shared with the installed
  app.

## Steps

1. Build and start the test copy from the worktree, with Settings open:

   ```bash
   CARGO_INCREMENTAL=0 cargo build -p hyperme-app --features custom-protocol
   ```

   ```bash
   HYPERME_OPEN_SETTINGS=1 target/debug/hyperme-app & echo "pid $!"
   ```

2. Settings → Advanced: turn the 0.3 preview on, quit the test copy (`kill <pid>`) and start it
   again (step 1, second command).
3. Settings → Connectors → Google. The test copy has its own Keychain service, so it does not
   see the installed app's OAuth client: enter the OAuth client once here (the same client ID and
   secret as in the installed app, from where you keep them). Then add an account labelled
   `livecheck` with the calendar on.
   **Check:** Google's consent page asks to read the calendar and to "view and edit events" on it
   (`calendar.events`), together, and never "see, edit, share and permanently delete all the
   calendars" (the full scope). After consent, the account row shows **Default for events** (or
   is the only account) and no "Sign in again to let Hyper add events" line. Write down: scopes
   asked (names only), yes or no.
4. **Esc leaves nothing.** Hold the key and say "Hyper, put live check test on my calendar
   tomorrow at ten". **Check:** the card shows What, When ("… 10:00–10:30"), Calendar
   (`livecheck`), and either no clash line or the overlaps; ↵ is "Add to calendar". Time from key
   release to the card. Press Esc. **Check:** Google Calendar tomorrow has no such event; the
   Commands page row says Dropped.
5. **↵ adds exactly one.** Say the same words again; on the card press ↵. **Check:** "Adding…",
   then "Added to your calendar" with **Open** and the undo line. Time from ↵ to the done card.
6. Press ↵ (Open). **Check:** Google Calendar opens on the event, tomorrow 10:00 to 10:30 in the
   Mac's time zone, the same time the card showed, with no guests and nobody notified. Only one
   copy of it.
7. **The cache.** Home → Calendar, tomorrow: **Check:** the event is there at once, before the
   next sync; after **Refresh** (or the next sync) still one copy.
8. Delete the test event by hand in Google Calendar. **Check:** it is gone.
9. **Clean-up, local only.** Quit the test copy (`kill <pid>`). Delete the test copy's own
   Keychain item, which holds only what step 3 entered (the OAuth client and the `livecheck`
   token), and nothing of the installed app:

   ```bash
   security delete-generic-password -s ai.hyperme.connector.dev -a "HyperMe keys"
   ```

   Then remove the `livecheck` account block from
   `~/Library/Application Support/HyperMe Dev/config.toml`. Never call Google's revoke endpoint,
   and never touch the `ai.hyperme.connector` item.

## Optional, if time allows

- **Time zone** (the write sends the Mac's zone as `timeZone`). Only if it is easy for you: in
  System Settings → General → Date & Time, turn off "Set time zone automatically" and pick a zone
  a few hours from your Google account's zone. Restart the test copy, then repeat steps 5, 6 and 8.
  **Check:** Google Calendar shows the event at the time the card showed, read in the Mac's zone
  (Google Calendar shows it in the account's zone, so the clock time differs by the gap between
  the two zones). Put the Mac's zone back afterwards. If this step is skipped, write in the
  results that `timeZone` with the Mac's zone different from the account's is **unverified**.

- Retry (R-30): with the network off, say an event command: the card says "No connection: the
  event was not added" with Copy. Back online, Retry that row on the Commands page: the preview
  shows again, first saying "This event may already be on your calendar", and nothing is added
  without ↵ (press Esc).
