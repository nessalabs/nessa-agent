# Feature: Light, dark, or as the system is

## User intent

A person who finds the dark window hard to read can choose Light, or have the
window match their computer, in Settings › Appearance. The window was always
dark, so it stays dark until they choose.

The colour theme and the icon family are not offered there: Saurav asked on
2026-12-28 to take both out of Settings until the themes are better, keep the
way icons are switched in code, and use Nessa's own icons.

Source: the design review of every screen, flaw “light-dark”, accepted by
Saurav on 2026-12-23 with the note that the choice should stay quiet.

## Observations and assumptions

- `color-scheme-preference.ts` owns the choice, through the shared
  [stored preference](../../../docs/state/services/desktop/workspace/window-preferences.md).
  `followColorScheme` is the only writer of the page's `dark` class; code
  blocks, apps in a chat and widgets read what it decided.
- Two states and one owner, with synchronous transitions (choose, the system
  changes, another window chooses): no result arrives late, so there is no
  version to check and no separate model.
- The host's window theme is the whole app's on macOS and Linux, as Tauri
  documents. The menu bar panel follows the system appearance it reports, so
  it turns with the choice. The voice call's window and first-run setup stay
  dark by design.
- A window starts from a dark page and changes when its script runs, so a
  person on Light can see a moment of dark as a window opens.

## Requirements

- **SCHEME-001**: The window is dark until a person chooses, and follows the system only while told to match it.
  Required scenarios: dark-until-chosen, follows-the-system
- **SCHEME-002**: A choice reaches the whole window and every other open window at once, is told to the host, stays when the host refuses it, and is there after a restart.
  Required scenarios: another-window-changes-it, host-refuses, choose-light-and-reopen
- **SCHEME-003**: Settings offers no colour theme and no icon family; the window wears Graphite and Nessa's own icons, also where another choice was saved before, and code can still draw another icon family.
  Required scenarios: not-offered, saved-theme-ignored, saved-icons-ignored, family-switched-in-code, saved-look-ignored-in-the-window, saved-look-ignored-in-the-window-webkit

## Verification

- `src/desktop/model/color-scheme.test.ts`
- `src/desktop/adapters/color-scheme-preference.test.tsx`
- `src/desktop/settings/model/settings-catalogue.test.ts`
- `src/desktop/adapters/theme-on-document.test.tsx`
- `src/desktop/ui/icons/icon-families.test.tsx`
- `verification/eval/desktop/stories/color-scheme.ts`
- `verification/eval/desktop/stories/fixed-look.ts`
- `verification/eval/desktop/stories/fixed-look-webkit.ts`
