# Folder, file and agent icons

## User intent

Saurav, 2026-12-23: the folder icons in the Library and Projects, and the
Claude, Codex and Antigravity icons in tabs, did not look polished. File icons
felt congested and their symbols sat off centre; an icon printed on a folder
broke its look; the Codex logo sat to one side of its tile. Picked on the
[icon canvas](https://claude.ai/artifact/ALmr9BeZEJ6CnXvHfKVkbs): frosted glass
folders with a glow in the project's own colour, reading well in dark and light,
file icons in full colour, and each agent's logo centred on a coloured tile.

## Observations and assumptions

- These are drawings. They keep no state, ask nothing and have no ordering, so
  there is no state machine to model: each is a pure function of a kind, a mark
  or a hue. The one value that arrives late, a project's icon and its hue, stays
  owned by `ProjectIcons` (PROJ-018).
- The theme is the `dark` class on an ancestor, as everywhere in the window. The
  drawings follow it in CSS and never read it themselves.
- A provider's logo is never redrawn. It is only placed and sized. Claude,
  OpenCode and Kiro use the published drawing in `src/agents/vendors/marks.ts`.
  Codex's cloud and Antigravity's colour drawing come from the same published
  icon set (LobeHub, MIT); Antigravity's is kept as a picture because its many
  blurs are slow to draw in every row.
- The small one-colour icons in menus are a different family and stay as they
  are, the Library's Type menu included (LIBRARY-026).

## Requirements

- **DRAWNICON-001**: Every face in tabs, lists and headers is a square tile of one size for one asked size. An agent's face is its provider's published logo, unaltered, with the middle of its ink within 0.25 px of the middle of its tile; an agent with no published logo shows its initial on a grey tile.
  Required scenarios: agent-tiles-place-published-logos, agent-without-a-logo-shows-its-initial
- **DRAWNICON-002**: A file shows the same icon for its kind in the Library's list and grid. Every kind has a symbol and a colour of its own, except the plain ones, which are grey. Chats' files and open artifacts use the same drawings.
  Required scenarios: every-file-kind-is-told-apart
- **DRAWNICON-003**: A project's folder is one drawing in the Library and on the Projects page. It glows in the hue of the project's icon, or of its name when it has none, the same in both places; an icon with no colour gives a folder with no glow. It follows the window's dark and light themes.
  Required scenarios: folder-glows-in-the-project-hue
- **DRAWNICON-004**: In the app's own window, in Chromium and WebKit, a published file shows its kind's icon in the middle of its place in the Library, a project's folder has one hue in the Library and on the Projects page and changes with the theme, and an agent's tab shows a square tile with the logo's ink within 0.25 px of its middle.
  Required scenarios: drawn-icons-in-the-window, drawn-icons-in-the-window-webkit

## Plan

- [x] `src/agents/vendors/tiles.ts`: each provider's tile, logo and the box its ink fills.
- [x] `src/desktop/ui/app-face/agent-art.tsx`: tile and logo as one drawing, so
  rounding to whole pixels cannot move one against the other.
- [x] `src/desktop/ui/file-glyph/`: the file icons, used by the Library and by `ArtifactGlyph`.
- [x] `src/desktop/ui/folder/`: the glass folder, and the folder of a project.
- [x] Lightbox: `src/desktop/ui/drawn-icons.states.tsx`.

## Verification

- `src/desktop/ui/drawn-icons.test.tsx`
- `verification/eval/desktop/stories/drawn-icons.ts`
- `verification/eval/desktop/stories/drawn-icons-webkit.ts`
