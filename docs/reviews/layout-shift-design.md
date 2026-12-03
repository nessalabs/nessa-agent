# Review brief: layout shift check

Design-only round. No product code exists yet. The reviewer does not edit
files.

- **Checkout:** `/agent/repos/nessa-agent`
- **Branch:** `cursor/layout-shift-check-b874`
- **Base:** `origin/main` at `8f04a5d345ba9ab79357292ba82a809f8cf46a8e`
- **Head:** same commit. Uncommitted: `docs/design/layout-shift.md` and this
  brief. No other working-tree changes.
- **Intended behavior:** a manual Playwright check finds layout shifts on a
  cold Slow 4G load at 390×844, 1440×900, and the shipped window size, and
  later fixes reserve the final size instead of hiding the jump. The design
  is `docs/design/layout-shift.md`.
- **Standards:** `CODING_STANDARDS.md`, especially gates 4, 13, 15, 16, and
  17, the local code review gate, and agreement across fields. This round is
  the design, so gate 15's table is the invariants and the expected-movement
  rule, not an implementation.
- **Owned scope:** falsify the design. Do not propose a second product
  feature. Do not review unrelated code.

Try to break these claims with a concrete input:

1. A shift the person did not ask for can be classified as expected, and the
   check would exit 0.
2. A movement the person did ask for, in the region the step named, can be
   classified as unexpected, and the check would fail on the product working
   as designed.
3. Two owners of the browser, the server, or the selectors fall out of the
   decision.
4. A fix the decision allows can hide, fade, or delay a jump.
5. A page a person can open without a credential is missing, or a page that
   needs a credential is treated as measured.
6. The widths miss the phone width, the 1440 width, or a shipped window.

Report findings as blocker, major, minor, or nit. For each one: the claim it
breaks, the concrete case, and the smallest change to the design that makes
the claim true. If a claim holds, say so in one line. Say which files were
read and what was not checked.

## Round 1

Reviewed against the uncommitted design, base `8f04a5d34`. The reviewer
broke the first draft of the expected-movement rule, the page list, and the
moment the score starts. Dispositions, all applied to the design before any
product code:

| Finding | Disposition |
| --- | --- |
| Blocker. 500 ms and "while the send step is in progress" pardon different windows. The scripted reply's first text is at 1600 ms. | The send step does not use the 500 ms bound. Only the focused transcript and its activity line are expected, until the reply settles. |
| Major. The live-time step pardons the push it is there to catch, and a fresh send never reaches a length change. | The step opens the sample session that has already been working for 38 seconds, then clears its region. Any later position change is unexpected. |
| Major. The score started after fonts had loaded, so the swap could not fail the check. | The observer is installed before navigation. Load shifts are unexpected. |
| Major. `icon.html` and `index.html?surface=setup` were missing, and the two previews were not in the procedure. | Both are load-and-report. The previews are loaded. The sample URL has an empty query. |
| Major. The call pill ships at 336×48 and the output window at 960×720. | Those are their shipped sizes. 390 and 1440 stay on every page. |
| Major. Chrome alone is not the engine the desktop ships in. | WebKit samples layout boxes on the same pages. A fix's note quotes both. |
| Minor. Cache, throttle, and selectors needed one owner. | They go through `preparePage` and `lib/selectors.mjs`. Video is the only new `openPage` argument. |
| Minor. `?seeded` is not the sample. | The measured desktop URL sets neither `gateway` nor `seeded`. |

## Round 2

Reviewed the implementation. The reviewer did not edit files. Two majors,
both applied:

| Finding | Disposition |
| --- | --- |
| Major. A zero-width first read stores "below", so the first real width glides instead of being the opening read. | An empty box returns before `now` is set. The first non-empty width is still the opening read and does not glide. |
| Major. Pardoning `.workspace` hides a sidebar or panel move during the overview. The cover is an absolute layer. | Open and close pardon `.workspace-content` only, the list and the panes the cover skips. The sidebar is not pardoned. The cover writes each skipped box's size before the skip, because size containment would drop it. Descendant boxes the skip does not lay out resume when the cover lifts; that resume is the close, and the recording shows the columns in the same place on either side of it. |

## Codex, on the pull request

| Finding | Disposition |
| --- | --- |
| P1. New prose comments in the title, the cover, and the check. | The rationale is in this design. The new comments are gone. Tests keep the behavior. |
| P2. An empty box during the overview step pardons a sidebar control that was never in the region. | Removal stamps the region a node was in. An empty box is not a pardon. |
| P2. Chromium's move limit only sees the node the Layout Instability API names, so a container can carry a button past 8 px. | The session score stays the API. The move limit reads the sampled control positions. |

## Phone follow-up

Measured after round 2, at 390×844. Choosing an overview row leaves the
overview, and on a 4× CPU the staged leave outlasts the 500 ms pardon. The
rows are already detached when they report, so `closest` cannot stamp them,
and the run scored 0.4007 unexpected. The step now stays open until the
overview has left, or 500 ms when it stays, and an empty box during that
streaming step is the click. A box that stays, and the sidebar, are not
pardoned. Re-measured: unexpected score 0.0003, exit 0. After removal stamps the
region, the same width scored 0 and no control moved. The category list,
the session-row menu, and the signing copy control are not on screen at this
width, and the report names those misses.
