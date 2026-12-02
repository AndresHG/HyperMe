# The bubble's sheet and the Home window: one interface or two?

**Date:** 2 December 2026. **For:** the owner's question on spec
[391](../../specs/391-dot-quick-sheet/spec.md) (approved the same day), asked through the 0.2
coordinator: should the sheet that opens from the bubble be its own sheet with its own tabs, or
the HyperMe app itself, tied to the bubble? What is the standard in the industry?
**Status:** decided by the owner, 2 December 2026: shape C, "Small panel, app's pieces
(Recommended)" (relayed by the 0.2 coordinator). Spec 391 records it as D-7 and R-44.

Product claims below were checked against the sources linked, fetched on 2 December 2026. Where a
source did not say, the claim is marked unverified.

## The shapes

- **A. Two interfaces.** The bubble opens a compact sheet with its own tabs (Today, Waiting, Chat,
  Dictations) and its own layout; the Home window is the full app. This is spec 391 as approved.
- **B. One interface, shown two ways.** The bubble opens the Home window itself, with the same
  pages and sidebar, attached to the bubble and resizable; or the Home window can be detached and
  used as an ordinary window.
- **C. Two surfaces, one set of building blocks.** The sheet and Home are separate surfaces, as in
  A, but the sheet is assembled from Home's own pieces: the same task rows, the same chat thread,
  the same history rows, the same data. Each tab is a compact view of a Home page, and **Open in
  HyperMe** opens that page at the same place. When the sheet is resized large, its pieces lay out
  as they do in Home.

## What others do

| Product | Quick surface | Main window | How they relate | Source |
| --- | --- | --- | --- | --- |
| Wispr Flow | The Flow bar: a small status bubble, dockable to the bottom, left or right edge; right-click menu | The Hub: history, stats, settings | Separate, purpose-built; the bar shows status only. It lost its Polish, Fetch Links and Scratchpad bubbles in July 2026 | [move and dock](https://docs.wisprflow.ai/articles/1790396454-move-and-dock-the-flow-bar-on-desktop), [the app](https://docs.wisprflow.ai/articles/5096240724-navigating-the-wispr-flow-app-desktop-ios-and-android), [bubble changes](https://docs.wisprflow.ai/articles/1613138227-changes-to-flow-bar-bubbles-polish-fetch-links-and-scratchpad) |
| Superwhisper | A recording window with a main and a mini view | Settings, history, meetings | Separate; "Expand Window" and "Open History" from the mini view | [recording window](https://superwhisper.com/docs/get-started/interface-rec-window), [history](https://superwhisper.com/docs/get-started/interface-history) |
| Raycast | Quick AI inside the launcher: a full conversation, recent chats | The AI Chat window, with longer context and tools | Separate; ⌘J "Continue in AI Chat" moves the conversation with its history | [Quick AI](https://manual.raycast.com/ai/quick-ai), [AI Chat](https://manual.raycast.com/ai/ai-chat.md) |
| ChatGPT for Mac (the Classic app) | Companion window on ⌥Space, floating above other windows | The chat app | The same conversation interface, smaller; a conversation can be popped out from the main window into it. The reverse direction is unverified, and so is the new app of July 2026 | [release notes](https://help.openai.com/en/articles/9703738-chatgpt-macos-app-release-notes) |
| Claude for Mac | Quick entry (double-tap ⌥): a text box, the five latest chats, screenshot and dictation | The chat app | Separate, compact. Continuing in the main window is not documented (unverified) | [quick entry](https://support.claude.com/en/articles/12626668-use-quick-entry-with-claude-desktop-on-mac) |
| Perplexity for Mac | A floating task bar (both ⌘ keys) | The app | Separate; its help says to open the main app "when you need the full task, file, or history view" | [help](https://www.perplexity.ai/help-center/en/articles/19800006-work-with-browsers-and-apps) |
| Notion Calendar | Menu-bar item: upcoming events, a countdown, Join | The calendar app | Separate glance surface | [settings](https://www.notion.com/help/notion-calendar-settings) |
| Linear | No global quick create of its own; a Raycast extension adds one | The app | n/a | [Raycast integration](https://linear.app/integrations/raycast) |
| Arc | Little Arc: one tab, no sidebar | The browser | The same engine, cut down; "Open in Space" (⌘O) moves the page into the main window | [summary of Arc's help](https://allthings.how/whats-little-arc-in-the-arc-browser-and-how-to-configure-it/) (Arc's own page refused automated reading) |
| Fantastical | Mini window from the menu bar: upcoming list, quick add, the day to quarter views; can be detached to stay | The full window, adding a year view and a sidebar | The same app in a smaller layout; it began as menu-bar only and added the full window in 2015 | [views](https://flexibits.com/fantastical/help/calendar-views), [Six Colors](https://sixcolors.com/post/2015/03/fantastical-2-goes-beyond-the-menu-bar/) |
| Siri on Mac | Type to Siri | None | The quick surface is the whole product | [Apple](https://support.apple.com/guide/mac-help/mchl0f933212/mac) |
| Microsoft Copilot on Windows | Quick view (Alt+Space): a compact, movable, resizable chat | The app | The same web interface in a smaller window; an icon switches to the full window | [Windows Insider blog](https://blogs.windows.com/windows-insider/2024/12/10/update-for-copilot-for-windows-begins-rolling-out-to-windows-insiders/), [Windows Central](https://www.windowscentral.com/software-apps/windows-11/surprise-microsofts-new-native-copilot-app-for-windows-11-is-still-just-a-website) |
| Things, Todoist | Quick Entry and Quick Add: capture only | The task app | Separate; the item lands in the main lists | [Things](https://culturedcode.com/things/help/things-sandboxing-helper-things3), [Todoist](https://www.todoist.com/help/todoist/troubleshooting/troubleshoot-quick-add-issues-with-the-todoist-desktop-apps-KRZBCdvWO) |
| Spotify | Miniplayer: always on top, shrinks to a bar | The player | Separate, reduced layout | [9to5Mac](https://9to5mac.com/2024/03/22/spotify-mac-windows-adds-a-miniplayer/) |
| The owner's reference app (described in spec 391, not named) | A draggable bubble that opens a large tabbed panel with a message box on every tab and a pop-out button | A full window | Separate panel with its own tabs, and a pop-out | The owner's picture, 2 December 2026 |

Apple's guidelines point the same way: a popover holds "a small amount of information" or a few
related tasks, stays small, may be detached into a panel, and a change between a condensed and an
expanded view of the same information should animate as a resize rather than look like a new
popover ([popovers](https://developer.apple.com/design/human-interface-guidelines/popovers));
panels avoid typing-heavy controls
([panels](https://developer.apple.com/design/human-interface-guidelines/panels)).

## The pattern

- **Two surfaces is the norm.** Almost every product keeps a quick surface that does one job (ask
  or capture, show status, glance and act) and a main window for history, browsing and settings.
- **The quick surface shows a short slice**, not the whole app: five recent chats (Claude), recent
  chats you step through (Raycast), upcoming events (Notion Calendar). History and settings stay
  in the main window.
- **Moving across is one explicit step that keeps your place**: Raycast's ⌘J carries the
  conversation, Arc's ⌘O carries the page, Copilot has an icon, the reference app has a pop-out.
- **The same interface, only smaller, appears where the product is mostly one view**, usually a
  chat (ChatGPT's companion window, Copilot's quick view), or a calendar (Fantastical, which keeps
  fewer views in the small layout).
- **One surface only** where the quick surface is the whole product (Siri).

HyperMe is not one view: Home has the Home page, Chat, Insights, History, Dictionary, Commands and
Settings. By the pattern above, that puts it with the products that keep two surfaces.

## What each shape costs HyperMe

| | A. Two interfaces | B. Home attached to the bubble | C. Two surfaces, shared pieces |
| --- | --- | --- | --- |
| Code written twice | Rows, chat thread and history rows exist in Home and again in the sheet | None | None: the sheet uses Home's pieces |
| Slice 2 (content) | A sheet model of its own | Not needed; Home's own data | Smaller: the sheet asks for the same data Home already loads, with a limit |
| Slice 3 (the sheet on screen) | As specified | Replaced by showing Home in the bubble's panel, and a narrow layout for Home's sidebar and pages | As specified, plus moving Home's rows and thread into shared pieces first |
| Slice 3b (resize) | As specified | As specified, applied to Home | As specified |
| Memory while idle | No change | No change if Home is created on open; much more if it is kept ready to open fast | No change |
| Memory while open | Up to 20 MB more (spec 391 R-34) | About 42 MB: Home's own page, measured at 42 MB on the Home page ([results](../results/2026-11-26-home-window-memory.md)) | Up to 20 MB more, in the bubble's existing page |
| Opening time | Under 100 ms: the bubble's page is already running | Home's page is created on each open, so first paint is slower; not measured | Under 100 ms, as A |
| Never taking focus | Only the ask box takes the keyboard | Hard: Home's pages are built for typing (search, the dictionary, chat, settings fields), and Home is an ordinary window that brings the app to the front | As A |
| Linux and Windows | Both surfaces are web pages and carry over | Carries over | Carries over |
| Risk | The two drift apart and look like two products | A window-sized app over the work for every glance; the "quick" part is lost | Shared pieces must look right at both sizes |

## Recommendation

**C: keep two surfaces, but build the sheet from Home's own pieces.** It follows what nearly every
product in the table does and what the owner's reference does: a quick sheet for the moment and a
full window for lasting work, with one step between them that keeps your place. It answers the
worry behind the question: there is one look and one set of rows, threads and lists, so the sheet
never feels like a different app and nothing is written twice. B would put a whole window over the
work for every glance, cost about twice the memory, open slower, and make "never take focus" hard
to keep.

What changes in spec 391 if the owner says C: slice 2 shrinks to the data Home already loads, and
slice 3 starts by moving Home's task rows, chat thread and history rows into shared pieces. The
tabs, sizes, focus rules and resizing stay as approved.

## Question for the owner

When you click the bubble, which do you want?

- **C (recommended):** a small panel made of pieces of the HyperMe app (today, what waits, your
  last chat, recent dictations), looking exactly like the app, with one click to open the full app
  at the same place.
- **B:** the full HyperMe app itself, with its sidebar and every page, attached to the bubble.
- **A:** a small panel with its own design, separate from the app (as approved today).
