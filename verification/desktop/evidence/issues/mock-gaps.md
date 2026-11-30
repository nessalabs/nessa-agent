# Issues UI vs the agreed mock: every gap

Mock: /mnt/project-files/issues-view/index.html (artifact Nm42SApdvTudbzcmQsBWTD, v1–v18).
Shipped: nessa-agent#1548 at 3c900f1f.
Each row is fixed on the follow-up pull request to #1548 (see the thread) unless it is marked **later**, with the reason. Side-by-side shots (before | mock | after) are in `side-by-side/`.

## Styles (every screen)

| # | Mock | Shipped | Fix |
|---|---|---|---|
| S1 | Body text 13px, rows 13px, meta 12.5px, page title 24px/600 with -0.015em tracking, description 14px at 1.65 line height | Window defaults, so the title is 18px and the description has no reading size | Use the mock's type scale through the app's text tokens |
| S2 | Numbers, counts and kbd hints in mono at 11px, faint | Sans, the same size as the text | Use mono for counts and hints |
| S3 | Quiet raised surfaces (raised 55% over the background) with a 1px line and 12px radius, and hairlines between rows inset 14px | Flat rows with full-width borders, and a 2.5% fill on group headers | Use the mock's group surfaces |
| S4 | Status rings colored: todo slate, working indigo, review magenta, done green | Present | Keep |
| S5 | Priority icons colored: urgent red, high orange, medium blue, low slate | The priority is shown as a lowercase word | Add a bar icon plus a label, colored by token |
| S6 | Accent (ocean, light edge) only for "waiting on you" and Decide | Bold ink | Use the accent ink for needs-you only |
| S7 | Primary button is a light fill with dark ink (inverse); secondary is ghost with a line | Default shadcn button | Use Button `inverse` and `plain` variants |
| S8 | Motion: rows 80ms background only; modal fades 150ms; press scale 0.97 | Mixed | Match, under 300 ms, nothing on keyboard moves |

## Header and list

| # | Mock | Shipped | Fix |
|---|---|---|---|
| L1 | Top bar: "Issues" (the project name here) at 15px/600 and **+ New issue** on the right, with a hairline under the bar | Large page header, and a Board/List toggle beside an unstyled New issue | Rebuild the bar |
| L2 | Second row: **Active · Backlog · Done · All** underline tabs with mono counts, and a **Search** field with a `/` key on the right | None: every issue in one view, and no search | Add the tabs (Active = working + review + todo) and the search (title, #number, label) |
| L3 | Groups: **Waiting on you** first (ring-! in accent), then Working, In review, Todo (Backlog and Done under their tabs) | Working, Review, Todo, Backlog, Done; no "Waiting on you" | Add Waiting on you, from the lead thread's needs-you state |
| L4 | Each group is a plain heading with a count, then its own rounded quiet surface | Full-width gray header bars | Use the mock's group surfaces |
| L5 | Row: ring · number (muted) · title · labels (faint plain text) · Decide (accent, waiting rows) · lead avatar + thread name · age (2h, 22m) | Ring · number · title · labels · thread name, with no avatar or age | Match the mock's row columns |
| L6 | 40px rows; selection fill only; no hover fill | 44px rows | 40px |
| L7 | Bottom-right key hints: J K move · ↵ open · C new | None, and no C shortcut | Add the hints and C, and / for search |
| L8 | Board view is not in the mock (the list is the home) | The board is the default | Make the list the default; keep the board behind the toggle, restyled with the same tokens, ages and avatars |
| L9 | Sidebar: Issues, Agents, Needs you, Projects | The app's own sidebar | **later**: the sidebar belongs to the whole window, not this layout. Saurav decided Issues is a third layout beside the panes, so Projects stay where they are |

## New issue

| # | Mock | Shipped | Fix |
|---|---|---|---|
| N1 | A prompt panel 560px wide, near the top (12vh), with no title | A centered "New issue" dialog with a close button | Use the mock's panel |
| N2 | Borderless 15px text field, min 150px, placeholder "What should be true when this is done?" | A bordered textarea with a resize handle and a focus ring | Borderless field |
| N3 | Footer bar over a hairline: **project chip** (folder icon + name) · **agent chip** (avatar + who it goes to, or "Nobody yet") · ⌘↵ hint · **Cancel** · **Create issue** | One "Open issue" button | Add the footer. The agent chip picks the lead thread among the project's threads, and the issue opens in Working when one is picked (`leadThreadId`) |
| N4 | Title made from the first sentence, at most 110 characters | Same | Keep |

## Issue page

| # | Mock | Shipped | Fix |
|---|---|---|---|
| P1 | Top bar: ‹ · **Issues / #1531** crumb · "5 / 13" · ⌃ ⌄ to step through the list | "‹ BOAT" link | Add the bar, position and stepping (also J/K) |
| P2 | Meta line: #N · project · opened by X 2d ago · part of #P | None | Add it |
| P3 | Title 24px/600, balanced, up to 720px column | #N inline and an 18px title | Match the mock |
| P4 | Property row: status ring + name · priority icon + name · tag icon + labels · GitHub mark + #N | A "Status" label/value grid | Match the mock |
| P5 | Owner card between hairlines: 30px avatar · lead thread · "Lead" · working / waiting on you (accent) · elapsed · thread name · **Open thread** · **Hand off**; helpers listed under it; "No one is on this yet" + Hand off when empty | A plain list of threads, and nothing when empty | Add the owner card, the helpers and Hand off |
| P6 | Description 14px/1.65, clamped at ~340px with a fade and "Show full description" | Plain text, never clamped | Match the mock |
| P7 | Sub-issues: count done, a progress bar, rows | None | Show the sub-issue count line when childCount > 0. **later**: rows need an issue.list by parent, which phase D did not read |
| P8 | **Comments N** heading and a Comments / Activity segmented control; Comments is the default | Everything mixed in one list | Add both views |
| P9 | Comment box: 22px avatar on a vertical rail · bordered surface · header "Claude in *Thread* · Plan" · time on the right | A message with a small avatar and no box | Match the mock |
| P10 | Events (Activity): a dot on the rail, **Who** did what, from **Todo** to **Working**, time on the right | A small line with no rail | Match the mock |
| P11 | Live line under the timeline: "Claude is working · …" while the lead runs | None | Add it from the lead's session state |
| P12 | Composer: bordered surface, borderless 13.5px field, ⌘↵ hint and a light **Comment** button | A bordered textarea with a resize handle | Match the mock |
| P13 | Question entries with options answered inline, and "Open decision" for big ones | The question shows as text | **later**: phase C (agents) owns the decision entries, and the Decisions view answers them today |
| P14 | GitHub chip opens a GitHub side sheet | References as text | **later**: needs the PR read API, which is not built |

## Peek

| # | Mock | Shipped | Fix |
|---|---|---|---|
| K1 | Space opens a sheet over the view with the same props, owner, description and recent comments, plus **Open** | A narrow right drawer with a "Issue" title | Use a large sheet in the same style as the page, with Open page |

## Agents, Needs you, decision viewer

**later**: these are separate places in the mock (v3–v17: an Agents chat, a Needs you viewer). They are outside phase D's layout. They should be their own issues.
