# Feature: Visual coherence

## User intent

From [CODING_STANDARDS.md](../../../CODING_STANDARDS.md#visual-coherence-review): desktop screens keep rows in each column aligned without near-miss edges (1-6 px apart), keep each leading icon on the first line of a multi-line row, and show at most one action per row at rest or on hover.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| COHERENCE-001 | Desktop workspace and Settings screens have no row alignment near-misses (leading icons may share a centre line instead of a left edge), no leading icons off the first line of a multi-line row, and at most one row action at rest or on hover. | `spec-test: verification/eval/desktop/stories/visual-coherence.ts`, `verification/eval/src/coherence-marks.test.ts` |

## Scenarios

- `coherence-workspace-and-settings-rows-aligned-and-clean` (`COHERENCE-001`): open the desktop workspace and Settings in Chromium, measure rows at rest and on hover with the coherence probe, and verify zero findings and zero runtime errors.
