# Commands a plugin adds to a chat

## User intent

Plugins should be able to add to a chat's menu, know which chat they were
picked on, and show their page beside it (Saurav, 2026-12-21: "i think we
should support these"), built from primitives that compose (2026-12-22).

Sources:

- [Plugin views, panes and chat actions (#2454)](https://github.com/nessalabs/nessa-agent/issues/2454)
- [Plugin pages in panes](app-panes.md) and
  [references](app-references.md)

## Decisions

- A command is something a person can do to a thing in Nessa, that a plugin
  adds. It joins two things that exist: a reference (which thing) and a view
  (which page answers). `command + reference -> view`. The plugin names it;
  Nessa draws it, and the person picks it.
- The plugin says what kind of thing a command is for and not where it is
  drawn, so a new place for commands, such as a button or a shortcut, asks
  nothing new of a plugin. Rejected: a list a place.
- A command always opens a page. A plugin has no code that runs without one,
  and this adds none.
- Picking a command allows nothing. The page is told which chat; reading or
  changing it still needs the permission it needed before, asked of Cedar on
  the app's own session. So the setup sheet does not list commands, and an
  update that adds one asks for nothing again.
- A plugin's commands come after everything of Nessa's in a menu, under the
  plugin's name, so none comes between two of them. An app cannot be named Nessa,
  nor Nessa with separators after it.
- What was picked waits in the window until the page listens, one for a view:
  a newer pick replaces one that still waits. It is never kept, so a page drawn
  again after a restart is told nothing.
- Only a chat on the window's own gateway has commands, since that is where the
  plugin is installed and signs in.

- A button and a shortcut are the person's choice and not the plugin's: the
  plugin names neither, so it cannot take a key or a place from Nessa or from
  another plugin. Rejected: a shortcut the manifest proposes.
- Both are kept with the window's other settings, not on the gateway, since a
  shortcut belongs to a keyboard. So a plugin added again has them again.
- Who holds a key is asked each time and not stored: what Nessa itself binds
  comes first, then the plugins' commands in the order they are listed.
- An assigned shortcut always has a second modifier. That leaves ⌘C, ⌘Q and the
  rest of the single-modifier keys to the computer and the text being edited,
  and Ctrl with Alt, which types characters on many keyboards, to typing.

## Requirements

- **PLUGCMD-001**: A manifest's `commands` names one to eight. Each has an `id`
  and a `title` under the limits a view's have
  ([APPPANE-001](app-panes.md)), the id unique among the app's commands; `on`,
  the kinds of reference it is for, each once and at least one, where `chat` is
  the only kind; and `view`, one of the app's own that a pane can show. Anything
  else is refused as an invalid manifest before anything is recorded, and so are
  commands on an app that runs a program, which has no views. The gateway names
  the commands in the installed list, where an app whose setup has not finished
  has none yet.
  Required scenarios: commands-named, commands-refused, commands-listed
- **PLUGCMD-002**: Every menu of a chat (its row's in each list, its tab's and
  its pane's) ends with the commands installed plugins have for a chat, under
  each plugin's name, in the order the manifest names them. A chat that has not
  started, or is on another gateway, has none. A removed plugin's commands go
  with it.
  Required scenarios: menu-lists-commands, nessas-own-items-come-first,
  no-commands-before-the-chat-starts,
  other-gateways-chat-has-none
- **PLUGCMD-003**: Picking one opens its view as the view `opens`, by the rules
  of [APPPANE-002](app-panes.md), and tells the page `nessa/command` with the
  command's `id` and the `reference` of the chat, once, after the page has said
  it is listening and has been told its view and place. A view already in a pane
  is focused and told, without a reload. A pick whose page closes before it
  listened is dropped, and so is one the app no longer declares when the page
  listens.
  Required scenarios: command-opens-view, open-view-is-told, told-once,
  told-after-context, newest-pick-waits, closed-page-drops-its-pick,
  removed-command-is-not-told, only-the-pane-is-told
- **PLUGCMD-004**: A page told of a chat it may not read is refused that chat as
  if it did not exist.
  Required scenarios: told-chat-still-refused
- **PLUGCMD-005**: A plugin's page in Settings lists its commands for a chat,
  each with a switch that shows it as a button in the header of every chat whose
  menu has it (PLUGCMD-002). The button is named by the command's title and does
  what picking the command in that chat's menu does. At most three show in a
  window, the first three listed; with three on, another cannot be turned on, and
  one that was on already waits for room and can be turned off. A pane narrower
  than 480 px shows none. The choice is kept in the
  window's settings, and does nothing while the plugin does not list the command.
  Required scenarios: shown-as-button, button-picks-the-command,
  three-buttons-at-most, fourth-choice-waits,
  narrow-pane-has-no-buttons, choice-is-kept, unlisted-command-has-no-button
- **PLUGCMD-006**: On that page the person may give a command a shortcut, or
  remove it: ⌘ with ⇧, ⌥ or both on a Mac, Ctrl with Shift elsewhere, and a
  letter or a digit. Another key is refused with what is taken, and one that
  Nessa (the shortcut that shows Nessa Panel included), the computer or another listed command holds is refused naming the
  holder. Escape stops asking and leaves Settings open. A shortcut something ahead of it holds later does nothing, and the page
  names the holder. Settings' list of shortcuts, the command's menu item and its
  button say the shortcut while it works.
  Required scenarios: shortcut-assigned, shortcut-removed, other-keys-refused,
  held-key-names-its-holder, escape-stops-asking, later-holder-wins,
  shortcut-is-said
- **PLUGCMD-007**: The shortcut does what picking the command in the menu of the
  chat in front does. With no chat in front (another kind of pane, a page, the
  agents overview or a widget over the panes, or the switcher or Settings open),
  or one whose menu does not have it, it does nothing. While a plugin's page has
  the keyboard the shortcut is not heard, as no key of the window is.
  Required scenarios: shortcut-acts-on-the-chat-in-front,
  nothing-in-front-does-nothing

## Verification

- PLUGCMD-001: `spec_plugcmd_001_*` in
  `crates/nessa-app-package/tests/static_package.rs` and
  `crates/nessa-gateway/tests/product/socket/installed_apps.rs`.
- PLUGCMD-002: `src/desktop/installed-apps/model/chat-commands.test.ts`,
  `src/desktop/workspace/ui/chat-commands.test.tsx`,
  `crates/nessa-types/src/app_identity.rs`,
  `verification/eval/desktop/stories/plugin-command.ts`.
- PLUGCMD-003: `src/desktop/installed-apps/model/frame-bridge.test.ts`,
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`,
  `src/desktop/installed-apps/adapters/picked-commands.test.ts`,
  `src/desktop/installed-apps/ui/use-frame-bridge.test.tsx`,
  `verification/eval/desktop/stories/plugin-command.ts`.
- PLUGCMD-004: `verification/eval/desktop/stories/plugin-command.ts`.
- PLUGCMD-005: `src/desktop/installed-apps/model/command-choices.test.ts`,
  `src/desktop/installed-apps/ui/app-commands.test.tsx`,
  `src/desktop/workspace/ui/chat-commands.test.tsx`,
  `verification/eval/desktop/stories/plugin-command-shortcut.ts`.
- PLUGCMD-006: `src/desktop/installed-apps/model/command-choices.test.ts`,
  `src/desktop/installed-apps/ui/app-commands.test.tsx`,
  `src/desktop/installed-apps/adapters/summon-chord.test.ts`,
  `src/desktop/workspace/ui/chat-commands.test.tsx`,
  `verification/eval/desktop/stories/plugin-command-shortcut.ts`.
- PLUGCMD-007: `src/desktop/workspace/ui/chat-commands.test.tsx`,
  `verification/eval/desktop/stories/plugin-command-shortcut.ts`.
