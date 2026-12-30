# Folder, file and agent icons

## User intent

Saurav, 2026-12-23: the folder icons in the Library and Projects, and the
Claude, Codex and Antigravity icons in tabs, did not look polished. File icons
felt congested and their symbols sat off centre; an icon printed on a folder
broke its look; the Codex logo sat to one side of its tile. Picked on the
[icon canvas](https://claude.ai/artifact/ALmr9BeZEJ6CnXvHfKVkbs): frosted glass
folders with a glow in the project's own colour, reading well in dark and light,
file icons in full colour, and each agent's logo centred on a coloured tile.

Saurav, 2026-12-30: Student workspace and Experiments showed a coloured letter
beside the line icons of Tasks, Projects and Library. They should have icons that
fit the theme.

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
- Codex has two published drawings. Tiles show its cloud; the model picker and
  Settings keep the one-colour knot that the design system ships.
- An app package may name an icon file, but neither of these two does, and a
  picture would not follow the theme. Nessa draws their icons itself, in the same
  set as Library's, and picks one by the app's id, as it does the app's name. An
  icon says nothing about who made the app; trust is shown in Settings.
- Experiments is a test tube because Settings › Advanced is already a flask.
- The small one-colour icons in menus are a different family and stay as they
  are, the Library's Type menu included (LIBRARY-026).

## Requirements

- **DRAWNICON-001**: Every face in tabs, lists and headers is a square tile of one size for one asked size. An agent's face is its provider's published logo, unaltered, with the middle of its ink within 0.25 px of the middle of its tile; an agent with no published logo shows its initial on a grey tile.
  Required scenarios: agent-tiles-place-published-logos, antigravity-picture-fills-its-box, agent-without-a-logo-shows-its-initial
- **DRAWNICON-002**: Wherever the Library shows a file as an icon (every row of the list, and grid cards of kinds with no sketched preview), it is the icon of the file's kind. Every Library kind has a symbol of its own and, except for the plain ones, which are grey, a colour of its own. A chat's files and an open artifact use the same drawings for the kinds a chat knows: document, page, dashboard, and a blank grey sheet for anything else.
  Required scenarios: every-file-kind-is-told-apart
- **DRAWNICON-003**: A project's folder is one drawing in the Library and on the Projects page. It glows in the hue of the project's icon, or of its name when it has none or its icon is not known yet, the same in both places; an icon with no colour gives a folder with no glow. It follows the window's dark and light themes. A folder a person makes in the Library is the same drawing, smaller, and glows in the hue of its name; it has no glow while it is being named for the first time.
  Required scenarios: folder-glows-in-the-project-hue, a-made-folder-glows-in-its-name
- **DRAWNICON-004**: In the app's own window, in Chromium and WebKit, a published file shows its kind's icon in the middle of its place in the Library, a project's folder has one hue in the Library and on the Projects page and changes with the theme, and an agent's tab shows a square tile with the logo's ink within 0.25 px of its middle.
  Required scenarios: drawn-icons-in-the-window, drawn-icons-in-the-window-webkit
- **DRAWNICON-005**: Student workspace and Experiments each have a line icon of their own, the same drawing wherever the app is shown: on its own in the sidebar, a new tab, the chat's companions, the quick switcher and Settings › Plugins, and on the neutral tile of Nessa's own pages in tabs and headers. Any other app shows the first letter of its name on a coloured tile, and in the quick switcher and Settings › Plugins the general app icon.
  Required scenarios: named-apps-have-their-own-icon, app-icons-in-the-window, app-icons-in-the-window-webkit

## Plan

- [x] `src/agents/vendors/tiles.ts`: each provider's tile, logo and the box its ink fills.
- [x] `src/desktop/ui/app-face/agent-art.tsx`: tile and logo as one drawing, so
  rounding to whole pixels cannot move one against the other.
- [x] `src/desktop/ui/file-glyph/`: the file icons, used by the Library and by `ArtifactGlyph`.
- [x] `src/desktop/ui/folder/`: the glass folder, and the folder of a project.
- [x] `src/desktop/ui/app-face/app-glyphs.ts`: which apps have an icon of their own.
- [x] Lightbox: `src/desktop/ui/drawn-icons.states.tsx`.

## Verification

- `src/desktop/ui/drawn-icons.test.tsx`
- `verification/eval/desktop/stories/drawn-icons.ts`
- `verification/eval/desktop/stories/drawn-icons-webkit.ts`
- `src/desktop/settings/ui/plugins-tab.test.tsx`
- `verification/eval/desktop/stories/app-icons.ts`
- `verification/eval/desktop/stories/app-icons-webkit.ts`
