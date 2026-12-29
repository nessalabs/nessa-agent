---
name: desktop-verification
description: Verify desktop window UI changes in real browsers (Chromium and WebKit) with the evaluation suite's desktop stories and the coherence probe — run the checks that cover a change before handing it off, reproduce a reviewer's finding as a story, measure the frame budget, and report the numbers as evidence. Use when changing or reviewing anything a person sees or does in src/desktop (layout, motion, focus, drag, titlebar, responsive widths, Settings, the Agents overview), when a reviewer reports a visual or timing bug, or when asked about the performance budget.
---

# Desktop verification

The rule this skill serves is
[Browser verification for UI](../../../CODING_STANDARDS.md#browser-verification-for-ui);
read it first. The checks are stories in the evaluation suite, described in
[`verification/eval/README.md`](../../../verification/eval/README.md) and
[docs/design/eval-suite.md](../../../docs/design/eval-suite.md). A new check is
a story in its area's folder there, tied to its rule.

## 1. Pick the checks that cover the change

Each row names the rule to pass to `pnpm eval --only <rule>`.

| The change touches | Rule |
| --- | --- |
| anything in `src/desktop/` (always, first) | `SMOKE-001` |
| any file `scripts/visual-review/ui-sources.mjs` counts as UI, when the visual coherence review is due | `pnpm eval:coherence -- --shots <dir>`, read by the visual coherence review; `COHERENCE-001` |
| the drifting ambient light (`ui/ambient-light.tsx`, `.desktop-ambient-light`) | `AMBIENT-001` |
| `ui/icon-button.*`, or any icon-only control | `ICONBTN-001` |
| a key cap (`<kbd>`), a list row (`ui/list-row.*`, the kit's sidebar rows), the identity at a sidebar's foot (`ui/identity.*`) or another repeated pattern | `SHAREDCTL-001` |
| titlebar, column heads, side columns, Settings chrome, the picture band, anything that slides | `SAFEAREA-001` |
| a control in a window's or pane's top row, beside the titlebar's Add and the sidebar toggle | `SAFEAREA-001`, `BROWSERTAB-002`, `TERM-003` |
| anything in a window's top row, a new page or place, a full-window surface, `adapters/titlebar.ts` | `TITLEBAR-001`, `TITLEBAR-003` |
| a cover (`ui/cover.ts`: Settings, the Agents overview, the New channel flow, a full view, the splash), its entrance, or the motion setting | `COVER-001` |
| the side rail, its toggle or a full view, the window frame (`.workspace-window`), anything that places a column from the workspace's edge | `COLUMNS-001` |
| drag and drop, `drop.ts`, `drag.ts`, pane headers | `DRAG-001` |
| keys, `focus.ts`, panes being added, closed or focused, dialogs, the overview | `FOCUS-001` |
| widgets: `src/desktop/widgets/`, a widget's pane or the window, Escape for the widget in front | `WIDGET-001` |
| MCP Apps: `src/desktop/widgets/app/`, the sandbox proxy, `src-tauri/src/app_sandbox.rs` | `MCPHOST-001` |
| an app's review: reading it while the app's call or message waits, and who asks, and what | `APPREV-001` |
| an agent's command in a review, including bidi (`said.ts`, `ApprovalCommand`) | `REVIEW-008` |
| a permission question in the menu-bar panel (`question-dock.tsx`, `permission-words.ts`) | `PANELASK-008`, `MENUPNL-002` |
| a file an agent published, its card, a held picture and saving it | `PUBFILES-001` |
| a session row's own actions (`session-list.tsx`, `session-row-actions.tsx`) | `SESSROW-001` |
| widths: approval card, composer, column titles, Settings sidebar | `RESP-001` |
| the header picture, its Customize button | `RESP-002` |
| a Settings page: masthead, tabs, title on scroll, search landing, focus ring (`src/desktop/settings/ui/`) | `SETPAGE-001` |
| `index.html`'s load fallback, the panel's stage and window size | `LOADFALL-001` |
| where the window's workspace comes from, the gateway source's connect and reconnect wait, the index's failure sentences, the empty workspace | `GWSTATE-001` |
| a conversation the window listed but could not read | `UNREAD-001` |
| a saved record the open chat could not read (`src/conversation/ui/unreadable-part.tsx`) | `UNREADABLE-001` |
| the window reading a gateway: its handshake, the conversation list, a transcript, a turn made elsewhere | `GWWIN-001` |
| motion, FLIP, rendering, selectors, or a perf claim | `PERFBUDGET-001` |
| startup time, heap, paint, one long transcript | `STARTLOAD-001`, `CLS-001`, `ALPHAPERF-001`, `LONGCHAT-001` |
| a seeded large workspace | `WSLOAD-001` |

For anything else, search `verification/eval/*/stories/` for the component, its
selector or its rule. A behaviour the change adds or alters that no story covers
is a gap: add the story.

## 2. Run

A story drives the built window against a built gateway, so build both first,
and again after changing either. An old build silently tests old code. Terminal
stories need the gateway built with terminals, the way
[the eval-world action](../../../.github/actions/eval-world/action.yml) does it.

```sh
cargo build -p nessa-server             # the gateway
pnpm eval:web                           # the window
pnpm eval --only SMOKE-001 --only SAFEAREA-001
pnpm eval --only BROWSERTAB-003 --engine webkit --tier full
pnpm eval:coherence -- --help           # the screens it can shoot
```

`--only` takes a rule ID, a story file's name or an area, and repeats. Iterate on
the stories that cover the change; run them all once on the final tree. The
`--tier pr --changed-from origin/main` form is what CI runs.

## 3. Read the output

- One line per story that did not pass, then
  `eval: N cases, N passed, N failed, N not reached`. Receipts go to
  `target/eval/results.json` and `target/eval/junit.xml`.
- **`notReached` is not a pass.** The line names what was missing: a gateway or
  window that is not built, or a browser that is not installed. The command can
  look clean with nothing run. Fix what is missing, or report the check as not
  run and why.
- **A passing total does not cover a rule that was filtered out.** `--engine`
  and `--tier` drop a requested rule without a line, and the rest can still
  pass. A receipt does not record its engine, so give each engine its own run
  and `--out`. Then find a passed receipt in that run's `results.json` for each
  rule the change needs there, and name any that is missing.
- **`over budget … before this check started` is not a result either.** The
  story never ran. Run it alone.
- A failure that main has too is reported as inherited, with main's run. It
  still leaves the screen unproven: look at that screen yourself.
- perf: `PERFBUDGET-001` prints its frame numbers only when it fails. When it
  passes, report the pass and how many runs. For a perf claim, measure and
  report max and median, and attribute every over-budget frame before
  proposing a fix.

## 4. WebKit

The app runs in WKWebView, so Chromium alone is not evidence. When a failure is
WebKit-only:

1. Re-run that story alone with `--engine webkit`. Only a story that needs
   `world.window.webkit` runs there; a run that says `0 checks` checked nothing.
2. Decide whether it is Playwright's WebKit or the product: Playwright's WebKit
   differs from WKWebView in places (pointer events outside the viewport).
   Reproduce it in the app (`pnpm app`) before calling it a bug, and say which
   you did.
3. For an intermittent WebKit failure, re-run it a few times and report the
   count ("failed 1 of 3").

## 5. Prove the check bites (revert probe)

A check that passes against the bug proves nothing. For a fix, or a new check:

1. Run the check on the fixed tree — it holds.
2. Revert the fix in the source (only the fix's hunk), and **show that the
   revert landed** (`git diff` the hunk, or print the changed lines). Rebuild what
   the revert changed (`pnpm eval:web`, or the gateway).
3. Run the same check — it must fail, with the failure the bug produces.
4. Restore the fix, confirm `git diff` is back to the intended change, and run
   the check once more — it holds.

This is [evidence and closure](../../../CODING_STANDARDS.md#evidence-and-closure)'s
revert rule applied to browser checks. A revert changes the tree others may be
building from: do it in a tree only you are editing, or agree it first.

## 6. Turn a reviewer's reproduction into a script

A reviewer's scratch script that found a real bug becomes a story in
its area's `stories/` under `verification/eval/`: tie it to its rule, make it assert
numbers (rects, frame times, the active element, zone sequences) rather than
print them, and do the revert probe above to show it catches the bug.

## 7. Report

Report against [evidence and closure](../../../CODING_STANDARDS.md#evidence-and-closure):

- the exact tree (`git rev-parse HEAD` plus "with uncommitted changes to …"),
  engines, sizes, and the commands run;
- per check: held / failed / could not run, with the failing lines verbatim;
- for a perf claim or a perf failure: the table (max, median, over-50 per row, runs, throttle, calibration
  ratio), and attribution for any over-budget frame;
- for a fix: the revert probe — failing before, holding after;
- what was checked by hand, and what was not run or not reached and why;
- anything intermittent, with its count, and anything WebKit-only, with
  whether it was reproduced in the app.

Label a hypothesis as one. A green run of the wrong check, engine or build
is not evidence.

## Evidence on the pull request

The lines that prove the check go on the pull request, in the description and
in one comment. Screenshots stay local: never commit them or put them in a pull
request; describe what a shot showed in words instead.

Quote only the short lines: the `eval:` total, "passed" or "not run" for each
needed rule on each engine it applies to, each line that did not pass, and the
assertion lines from a revert probe. Leave out the JSON document and the
server warmup.
