# Chat page layout: where the history goes (5 December 2026)

**Asked by:** the owner, 5 December 2026: the Chat page in Home gives the conversation too little
room, and the list of chats sits as a second menu beside Home's own sidebar ("menu after menu").
**Status:** decided by this session while the owner slept; built in the pull request that adds this
note, waiting for the owner's verification. Spec change:
[specs/271-chat/spec.md](../../specs/271-chat/spec.md), "Layout amendment" (L-1 to L-6).
Preview: [docs/ux/chat-page-redesign.html](../ux/chat-page-redesign.html).

## What is wrong today

At Home's test size (900 by 600 points) the sidebar takes 208, the page padding 64, the list of
chats 240 and its gap 16: about 370 points are left for the conversation, under 50 characters a
line. Home's sidebar and the chat list are two full-height lists side by side, so the page reads as
"menu after menu". The follow-up field is a small two-line box with Delete beside it.

## How others do it

| App | Where the history is | What we take | Checked |
| --- | --- | --- | --- |
| ChatGPT (Mac) | The app's **only** sidebar holds the chats; it can be hidden, and search finds old chats. In July 2026 an update hid the history behind a menu and users complained until a visible history came back | History must be one click away and visible, never hidden in a menu nobody finds | Partly: community reports and 9to5Mac, July 2026 ([1], [2]); the current app not opened |
| Claude (desktop) | The app's **only** sidebar, a flat "Recents" list; users ask to hide it or clear it | Recents near the place you start a new chat; a long list is clutter | Partly: bug and feature reports ([3], [4]); the app not opened for this note |
| Raycast AI Chat | Its own window with a history sidebar, search over chat content, pinned chats, ⌘1 to ⌘9 for the first chats | Search over content, keyboard switching | Yes: Raycast manual and changelog 1.69 ([5], [6]) |
| Apple Messages | List and conversation side by side; the list **is** the app's sidebar | The list is the one sidebar, never a second one | Unverified (from general knowledge) |
| Slack | Channels and DMs in the workspace sidebar; threads open in a panel on the right | A secondary list goes to the side away from the main sidebar, or on demand | Unverified |
| Linear | One sidebar; lists in the main area, details in a side panel; ⌘K switches anything | A switcher on demand beats a permanent second column | Unverified |
| Arc | One sidebar for tabs; everything else in command bar popovers | Same | Unverified |
| Wispr Flow | No chat page; its Home is a single sidebar and one content column | Home's shape: one sidebar, one column | Unverified (no chat to compare) |

Readable width: body text reads best at 50 to 75 characters a line; Baymard suggests about 70ch,
and chat designs land between about 560 and 820 points, centred ([7], [8]). At 13-point SF Pro,
720 points is about 100 characters at most and usually fewer, since answers are short.

**The common rule:** strong apps keep **one** sidebar. Where the chat list is the app (ChatGPT,
Claude, Messages), the chat list **is** the sidebar. Where the app has its own navigation
(Slack, Linear, Arc), a second list opens on demand (a panel, a popover or a switcher) and never
stacks beside the first. HyperMe is the second kind: Home's sidebar is its navigation, and Chat is
one of seven sections.

## Decision

**A "Chats" pop-up beside New question, the conversation in one centred column, the field pinned
under it.**

1. No list column. The header keeps the page title, with a **⋯** menu holding **Delete chat…**
   (when a chat is open), **Chats ⌄** and **New question** (⌘N) on the right.
2. **Chats** opens a popover under the button: a search field (focused), then the chats newest
   first by day, question and time on each row. ↑ ↓ move, ↵ opens, Esc closes and gives focus
   back to the button; Tab out of it or a click outside closes it.
3. The open chat takes the whole content area in one column, centred, at most 720 points wide,
   newest turn in view; a turn keeps the look it shares with the quick sheet (spec 391, D-7). At 900 points the column is about 630 points wide (was 370).
4. **New question** with nothing asked yet shows "Ask Hyper a question", the field, and the five
   most recent chats as rows, with **All chats…** opening the list. So history stays visible
   where a new chat starts (what ChatGPT's July 2026 mistake taught).
5. The field is a rounded composer pinned at the bottom of the column, one line that grows to six,
   with a send button and the hint "↵ to send · ⇧↵ for a new line · hold fn to dictate".
6. Behaviour is unchanged: threads, follow-ups, the 20-turn limit, Copy, Regenerate, Switch model,
   Delete, search, Keep chats, and ⌘O from the answer card to `#chat/<id>`.

## Rejected

- **A collapsible history panel** (a second column with a toggle, as ChatGPT and Claude hide
  their sidebar). Open, it is the same "menu after menu" the owner disliked; closed, the history is
  hidden behind an icon. It also needs a remembered open or closed state for little gain, since
  Chat threads are short and few (20 turns at most, spec 271 R-11).
- **Chats nested under the Chat entry of Home's sidebar** (as ChatGPT lists chats under its
  navigation). It mixes navigation with content, makes the shared sidebar grow and scroll with every
  question, and changes a shell every other section shares (spec 98, R-5). It would also touch
  `Sidebar.svelte`, which other threads are editing.

## Sources

1. OpenAI community, "macOS app does not show chat history or Projects", July 2026:
   <https://community.openai.com/t/macos-app-does-not-show-chat-history-or-projects-while-web-version-works-normally/1386686>
2. 9to5Mac, "OpenAI fixes chat access in the ChatGPT app for Mac", 17 July 2026:
   <https://9to5mac.com/2026/07/17/openai-fixes-chat-access-in-the-chatgpt-app-for-mac/>
3. Claude Code issue 47522 (desktop sidebar, Recents): <https://github.com/anthropics/claude-code/issues/47522>
4. Claude desktop changelog: <https://claude.com/docs/cowork/claude-desktop-changelog>
5. Raycast manual, AI Chat: <https://manual.raycast.com/ai/ai-chat.md>
6. Raycast changelog 1.69.0, "New AI Chat": <https://www.raycast.com/changelog/macos-v1/1-69-0.md>
7. Baymard Institute, line length and readability: <https://baymard.com/blog/line-length-readability>
8. UXPin, "Chat UI design" (2026): <https://www.uxpin.com/studio/blog/chat-user-interface-design/>
