# Feature: Terminal resume settings

## User intent

From [terminal-helper.md](../../../docs/state/services/desktop/workspace/terminal-helper.md): Settings › Terminal lets the person enable terminal resume, add allow rules for specific programs, inspect which kept terminals will come back under those rules, and disable resume to forget kept programs.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| TERMRESUME-001 | Enabling terminal resume and adding an allow rule in Settings › Terminal marks matching kept terminals as coming back, marks unmatched ones as not coming back, and turning resume off forgets kept programs. | `spec-test: verification/eval/desktop/stories/terminal-resume.ts` |

## Scenarios

- `terminal-resume-settings-rule-kept-programs-and-disable` (`TERMRESUME-001`): open Settings › Terminal, toggle `terminal-resume` on, add an allow rule for `resume-probe.sh`, verify the matching kept terminal shows `data-terminal-resume-comes-back="true"` while an unmatched one shows `"false"`, then turn resume off and verify kept programs are cleared.
