# Trace every number on a dashboard

## User intent

Saurav, 2026-12-17: a data dashboard in Nessa where "each number in that
dashboard can be traced back to the code or source that we got it from". Later
the same day: dashboards will be big, so tables hold huge row counts, a card
drills down to the rows inside it, and a point shows its value on hover. The
numbers are deterministic: "they shouldn't be coming from agents, but they
could come from the scripts agents wrote". Each source has the one script that
pulls it, with its own refresh cycle, and one chat edits the dashboard's
design. A quiet Source toggle at the bottom right says where the data comes
from and what updates it. Built-in themes show the same data, and a big
formula can be read full size.

Sources:

- [Trace a dashboard number](../../../docs/state/services/desktop/workspace/dashboard-trace.md)
  owns which traces the panel shows and when it fills the dashboard.
- [Artifact library](../gateway/artifact-library.md) LIBRARY-004 owns the
  `dashboard` kind (`application/vnd.nessa.dashboard+json`, `*.dashboard.json`).

## Observations and assumptions

- A dashboard is one JSON file, format `nessa.dashboard/1`, published with
  `publish_file`. It holds its sources (each with its rows, the file they came
  from and the script that pulls them), its metrics (each a formula over one
  source) and its blocks (stat tiles, donut, trend, bars, table).
- The window works every number out from the rows when it reads the file. The
  file holds no computed numbers.
- No script runs yet: a source's script, cadence and last pull are what the
  file says. A run state comes only from the caller (today only the gallery);
  without one the page shows none.
  Running scripts on a schedule is a later piece with its own model.

## Requirements

- **DASHBOARD-001**: Every number a dashboard shows is worked out by the one evaluator from its source's rows; a number that cannot be worked out shows a dash that opens its trace and names why, never a guess. Filters compare plain values or plain text only, so working out a number takes time in proportion to the rows and cannot stall the window.
  Required scenarios: numbers-from-rows, no-guessing, bounded-filters
- **DASHBOARD-002**: The formula a trace shows is code that, run over the same rows with the evaluator's own helpers, gives the very number shown. A metric refused before its formula runs (it is in a loop, or past the depth budget) shows no code, only its reason and its inputs.
  Required scenarios: shown-code-gives-shown-number
- **DASHBOARD-003** [model]: In every run of five panel events (open, follow, drill, back, close, maximize, restore, file replaced), the same trace never sits twice in a row, the panel is never full size with nothing in it, drill fills it with only its target, and a replaced file keeps only traces that still exist.
  Model rules: desktop-workspace-dashboard-trace#NoRepeat, desktop-workspace-dashboard-trace#NeverFullEmpty, desktop-workspace-dashboard-trace#ShownExist, desktop-workspace-dashboard-trace#DrillFills
  Required scenarios: every-five-event-run
- **DASHBOARD-004**: A dashboard an agent published opens from its chat card; clicking a number opens where it comes from (formula, source, rows), the panel can fill the dashboard, and Escape steps back out.
  Required scenarios: published-dashboard-traces-a-number
- **DASHBOARD-005**: Each source names the one script that pulls it, how often the file says it runs and when it last pulled; a run state (running, or failed with the error) shows only when the one that runs the script gives it, and the page never works out a next run on its own. A source with no script says it does not refresh. The Source toggle, at the end of the page, lists every source and the chat that edits the dashboard.
  Required scenarios: source-script, source-running, source-failed, source-static
- **DASHBOARD-007**: A published dashboard is untrusted input, so reading it and working it out keep to one budget (`model/dashboard/budget.ts`), which the evaluator and the helpers the shown code calls read alike: a chart has at most 1,000 parts (weeks of a trend, groups unless it names a top of at most 1,000, items of a donut or stats row), a rows grid shows at most 50 columns and names the rest as cut, a metric is worked out through at most 32 others, blocks nest at most 32 splits deep, and every number is finite when read and every ratio below 10^13, so a shown percent stays below 10^15. The reader refuses what no budget can fix: a ratio of a metric that is not there or that is not a number or rows, any block, meter, stat whole or stat trend over a metric that gives the wrong kind, a percent or days format on what is not a number, and a donut that names a metric twice. Work stays in proportion to the file: every metric reads its source once. Past the budget the number shows a dash that opens a trace naming why, and its block keeps its place with the reason; the window never stalls, overflows the stack or shows ∞, NaN or a number the trace prints differently. A metric's value, or its reason when it has none, depends only on its own inputs, never on the order of the file: metrics that loop are named together, as one loop.
  Required scenarios: week-budget, depth-budget, finite-only, every-metric-graph, dashboard-past-the-budget-explains-its-dash
- **DASHBOARD-006**: A dashboard shows in one of three built-in themes (Ink, Blue, Color), starting from the file's own and switched from its header; a theme the file names that is not built in is refused.
  Required scenarios: theme-from-file, theme-switched, unknown-theme-refused

## Plan

- [x] `kind` LIBRARY-004 names the dashboard kind; the chat shows it as an artifact chip.
- [x] `model` `model/dashboard/`: reader, evaluator, shown code built from the evaluator's helpers, the trace panel reducer with its exhaustive test; `DashboardTrace.tla` with four controls.
- [x] `view` Dashboard page from nessa_ui parts (stat tiles, meters, sparkline, pie, chart tooltip, virtual table), trace rail sharing the comments rail's chrome, full-size trace, drill-down, hover details, Source toggle.
- [x] `gallery` Lightbox feature "Artifacts/Dashboard": every variation, themes, drill, hover, 10,000 rows, every source state.
- [x] `eval` Story `dashboard-trace-published.ts`.
- [x] `budget` One evaluation budget (parts, depth, nesting, largest ratio, grid columns) read by the reader, the evaluator and the shown-code helpers; the evaluator works metrics out without recursion; a dash for a problem is a button that opens its trace; a trace opened from the keyboard and a held Space have no motion (#2314).
- [ ] `runner` Scripts that run on their schedule, owned by the dashboard, with a state model and stale results dropped by version. Not in this change.

## Adversarial review

Round 1 found the shown formula was written apart from the evaluator, so the
two could disagree; the shown code now calls only the helpers the evaluator
exports, and a test runs it. Rows became null-prototype objects and keys are
read with `Object.hasOwn`, so a field named `constructor` cannot reach a
prototype. Round 2 found name clashes between a list and its rows in the shown
code; one naming owner in `trace.ts` decides every name.

Round 3 (#2314, after #2303 merged) found the structural cause behind
five hardening findings: the file is untrusted and its evaluation had no work
budget, so each size (weeks, chain depth, nesting, number range) could be
pushed past what a synchronous render can take. One budget now bounds all of
them. Its first draft cut chains by the depth of the path that reached a
metric, which made the answer depend on the file's order; the depth is now
each metric's own height, and the exhaustive test runs every graph of three
metrics in every order. Review round 1 of that change found two more
structural causes. Each block drew a missing value its own way, so one
change to the dash missed the donut; now a dash is always the traced button
and every one-metric block with a problem is the same problem card. And a
loop was named after whichever member the walk met first; metrics are now
grouped into loops (strongly connected parts) before anything is worked
out, and a loop is named by all its members. Review round 2 found the
reader, the evaluator and the shown-code helpers each partly deciding what
is valid or within budget; the budget became one constant with no
parameter. Round 3 still found the evaluator and the blocks deciding which
operations a ratio, a donut or a stat trend could take, so the review loop
stopped patching and changed the structure: one table in the reader says
what each operation gives (a number, groups, weeks or rows) and what each
use takes (ratio inputs, every block, a stat's whole and trend), and the
evaluator refuses only through the helpers the shown code calls, so the
parity test now also checks that a refused formula's code gives nothing.

Codex round 1 found the same cause twice more. A loop's reason was built
once per member, so a large loop took quadratic work; it is now built once
for the group. And the depth refusal happens outside the formula, so a deep
ratio showed `divide(...)` code that gives a number beside a dash. Each
problem now says whether the formula gave it or the metric graph refused
it before the formula ran. A graph refusal shows no code, and the parity
test checks every problem by that stage, with no ratio skipped.

## Verification

- `src/desktop/workspace/model/dashboard/dashboard.test.ts` (DASHBOARD-001).
- `src/desktop/workspace/model/dashboard/formula-code.test.ts` (DASHBOARD-002, DASHBOARD-006).
- `docs/state/tla/services/desktop/workspace/DashboardTrace.tla`, `scripts/state-docs/probes/dashboard-trace.mjs`, `src/desktop/workspace/model/dashboard/trace-selection.test.ts` (DASHBOARD-003).
- `verification/eval/desktop/stories/dashboard-trace-published.ts` (DASHBOARD-004).
- `src/desktop/workspace/model/dashboard/budget.test.ts` (DASHBOARD-007: every graph of three metrics, each a count, a rows list, a ratio just under the depth budget, or a ratio of any two of them, in all six file orders, values and reasons compared, against a reference definition), `verification/eval/desktop/stories/dashboard-past-the-budget.ts` (DASHBOARD-007), Lightbox states DashOpensItsTrace, PastTheBudget, DonutWithoutValues, OpenedFromTheKeyboard, OpenedByPointer, ManyFields.
- Lightbox `Artifacts/Dashboard` states SourceScript, SourceRefreshing, SourceFailed, StaticSource, BlueTheme, ColorTheme, SwitchedTheme (DASHBOARD-005, DASHBOARD-006).
