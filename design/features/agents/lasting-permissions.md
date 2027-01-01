# Always and never cover what the question named

## User intent

"Always allow this command" should allow that command. Until now it saved the tool,
so one press on `du -sh` allowed every command in the project, a push included. A
saved answer covers one command, one folder or one site, and says so.

Tracking issue: `#3269`. The
[state page](../../../docs/state/services/sdk/what-a-saved-permission-covers.md) owns
the chart and the model.

## Observations and assumptions

- The agent program sends each call's name and arguments, and the files it is about.
  Nessa reads those, never the title the agent writes.
- A command's text says what it does only with the rest of the call. An option that
  Nessa doesn't know could change what it does.
- A file's written path can lead somewhere else through a link. The worker follows
  links on the same machine, and gives up when a disk does not answer.
- A saved command runs again in whatever folder the agent's shell is then in, inside
  the same project.
- An agent program can remember an "always" by itself. Nessa can't say what that covers,
  list it, or take it back.
- A server that a person's own agent settings name `nessa` already runs as a program of
  theirs. Its shell is taken for Nessa's, for a saved command only.
- Agents differ on a path that goes through a link and then up: some take the `..` away
  before following the link, some after.
- Browser rules already name a site, and a connected app's tool is one thing to allow.

## Requirements

- **LASTING-001**: A rule saved on a command answers only the same command, letter for letter, for the same agent in the same project. A call that names another folder or carries an option Nessa doesn't know is asked about. A command sent as a list of words and a line typed into a shell never share a rule, so a typed line that reads as such a list is always asked about.
  Required scenarios: one-command-only, always-on-a-command-in-a-chat, always-and-never-outlive-a-restart-and-end-when-taken-back
- **LASTING-002**: A rule saved on a file covers the project folder when the file is inside it, and otherwise the file's own folder, with what is below. It goes by where the file really is. A hidden file or folder in between, a folder as wide as a home folder, a path that leads to two places depending on how it is read, and a place that can't be read are asked about.
  Required scenarios: one-folder-only, links-are-followed
- **LASTING-003**: A rule saved on a web page covers that site only. An address with no ordinary host name, and a call that says more than what to read there, are asked about. So is a web search with an option Nessa doesn't know, once searching the web is always allowed.
  Required scenarios: one-site-only
- **LASTING-004**: "Always" is never offered for a push, for a built-in tool that Nessa can't narrow, or for one of Nessa's own tools, except its shell for one command, and the gateway refuses to save one. An "always" that the agent program would remember by itself is left out wherever it also takes an answer for this once.
  Required scenarios: never-saved-as-always, only-nessa-offers-a-lasting-choice
- **LASTING-005**: A saved "never" that covers a call wins over every saved "always". An "always" on a folder needs every file of the call to be in it, and the whole call to be understood. A "never" on a folder needs one place Nessa could read to be in it, whichever file tool the call uses; on reading it also covers a search in that folder, and on changes it also covers a change to a folder above it. When any part of a file call was not understood, no "always" applies and silence never allows it: the person decides. A "never" on a site covers it with any port or user name in the address. A "never" on a folder does not reach a command or a connected app's tool.
  Required scenarios: never-wins
- **LASTING-006**: An "always" saved before rules were narrow is dropped once, with a line in the rule audit, unless it is for a browser site, searching the web, or one connected app's tool. A "never" is kept.
  Required scenarios: old-always-is-dropped
- **LASTING-007**: One thing covered is one rule: a later answer about it replaces the earlier one, and taking it back leaves none. The choice says what it covers, in the panel and the main window, and Settings lists each rule by what it covers.
  Required scenarios: the-choice-says-what-it-covers, settings-says-what-a-rule-covers
- **LASTING-008** [model]: In every order of questions, saved answers and revokes, a call goes through unasked only where an "always" that covers it was chosen, never for a push, and never over a "never".
  Model rules: sdk-what-a-saved-permission-covers#UnaskedOnlyWhereChosen, sdk-what-a-saved-permission-covers#PushAlwaysAsks, sdk-what-a-saved-permission-covers#NeverWins

## Plan

- [x] `reach` What a call is about, and what may be saved about it.
- [x] `store` Rules that name a command, a folder or a site, and the old ones dropped.
- [x] `words` The choices and the Settings rows say what they cover.
- [x] `eval` Always on one command, and another command asking.

## Tradeoffs

- "Letter for letter" asks again for `npm test -- --watch` after `npm test` was saved.
  A pattern would be shorter to live with and much easier to get wrong.
- A command that mentions both git and push is treated as a push, even when it isn't one.
