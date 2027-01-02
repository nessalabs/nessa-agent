# Feature: Saved agents and skills with fixed versions

## User intent

Saurav, 2026-12-30: agents and skills are two things Nessa keeps, each with
versions, so that what one version does can be measured against another. An agent
can be turned into the file of another tool and back. First without a page of its own.

Saurav, 2026-12-31: agents and skills get a page in Settings, and those already on the
computer can be added.

Issues `#3381` and `#3436`.

## Observations and assumptions

- Nessa keeps no skills. Each agent program loads what lies in its own folders, so
  nobody can say which text a chat ran with.
- `SKILL.md` is the same file for every tool. The files that describe an agent are not:
  Claude's is Markdown with a header, Codex's is TOML.
- A frame between a window and the gateway holds 64 KiB.
- An answer can be lost, and the request is then sent again.
- People have agents and skills already: Claude's in `~/.claude`, Codex's in `~/.codex`
  (or where `CLAUDE_CONFIG_DIR` and `CODEX_HOME` point), and skills that several tools
  share in `~/.agents/skills`. Skills there are often links into another folder.
- Skills of 100 KiB and more exist, some with dozens of files.

## Decisions

- **One thing with two kinds.** An agent and a skill are both a set of text files with
  a name, versions and one version in use. Only what their files may say differs.
- **A name is for life.** It is the identity, so it never changes, and nothing is ever
  deleted, only put away. A name in an old number always means the same thing.
- **A version never changes.** Its files are kept with their digest, the database
  refuses to change or delete them, and a file changed on disk is not served.
- **Saving is not using.** The first version is in use at once. A later one is used
  when somebody says so, so it can be tried first.
- **An `AGENT.md` holds only what Nessa applies.** Another tool's own fields are
  kept under `x-claude` or `x-codex`, and only go back into that tool's file.
- **Turning a file says what became of each field.** What the other tool has
  no place for is told, not left out in silence. Comments are the exception: they are not
  fields, and only those inside a kept field stay.
- **They are a person's own.** Not a team's and not a project's.
- **A chat keeps names and numbers, never text.** A version never changes, so its number
  is enough, and the text is read again each time the agent program starts. Nessa's own
  words around the list of skills belong to it: with other words the program would start
  anew and forget the chat, so a test holds them as they are.
- **Nessa tells the agent about its skills and hands them out.** The agent program's own
  skills are switched off in such a chat. So the same text reaches every agent, and Nessa
  knows which version was read and when.
- **The numbers come from what a turn already reports.** The spans of a turn are read as
  they end, also when telemetry is switched off, and become one row. No text is kept.
- **Success is only whether the turn ended by itself.** Whether the work was good is not
  something Nessa can count. That needs a person or a check, later.

- **Adding is by reference.** A caller names where something lies, and the server reads it
  again, turns it and saves it. No text goes out and back, so what is saved is what was there.
- **Added ones are copies.** What changes in the folder afterwards is told, and becomes
  the next version only when the person adds it again. Nothing is written into the folders.
- **The server alone reads and writes the headers.** A caller says the description, the
  model and the skills as values, and sees them as values. So there is one reader of them.
- **A look is not a version.** Color and picture change nothing an agent reads, so they
  lie beside the versions, with a record of each change.

## AGENT.md

```markdown
---
name: reviewer
description: Reads a change and looks for faults
agent: claude
model: claude-sonnet-5-6
effort: high
skills:
  - find-security-problems@3
  - write-plainly
---
Read the whole change before you say anything.
```

Only `name` and `description` are needed. A skill without a number means the version in
use when a chat starts.

## Starting a chat

`sessions.create` takes `startsWith` with an agent, up to 32 skills, or both.

| What is not said | What is taken |
|---|---|
| The version of an agent or a skill | The one in use at that moment |
| The coding agent, model or effort of the chat | What the `AGENT.md` says, then what the chat would have had anyway |
| A skill that the saved agent names too | The one in the call wins over the agent's |

The model and the effort of an `AGENT.md` count only when the chat runs on the coding
agent it names. Its effort is left out when the caller picked a model that has no such
level; when the model is its own, the agent is `definition_not_usable`. More than 32
skills, the agent's own among them, are not usable either. A fork, a side chat and a chat that came from another machine are plain
chats: they start with nothing saved and are not counted.

## Who owns what

| Fact | Owner |
|---|---|
| Which version is newest and in use, and what may follow | `nessa-definitions-core` |
| What the files may say, their digest, and turning them | `nessa-definitions` |
| Each person's agents and skills, every version, and the record of changes | `nessa-definitions-store` |
| Who may read and change them | The Cedar policy in `nessa-definitions-store` |
| Who may look into the folders of the computer | The gateway's own policy, as `agents.manage`: its administrators |
| The rows of finished turns and loads, and their sums | `nessa-definitions-store` |
| What lies in the folders of Claude and Codex | Those folders. `nessa-definitions-folders` reads them each time and keeps nothing |
| Where those folders are | `account_folder` and `home_folder_from_system` in the server: the folders the agent programs use without an added account |
| Where a header ends | `frontmatter_end` in `nessa-agent-domain`, which its reader uses too |
| Whether a found one is new, changed or already kept | `nessa-definitions`, from the digests of the versions |
| Which looks exist | The page. The server keeps two plain words |
| Which versions a chat started with | The chat's pinned start, in `nessa-conversation-stores` |
| What a turn did | The spans of the agent engine, read by `crates/nessa-chat-definitions/src/turn_numbers.rs` |
| How they are asked for from outside | `nessa-gateway-definitions` |

## Rules

- **DEFS-001**: A version reads as it was saved for as long as it is kept, also after a restart. A version whose files are no longer what their digest says is not served.
  Required scenarios: a-version-stays-as-it-was-saved-and-outlives-a-restart, a-version-changed-on-disk-is-not-served
- **DEFS-002** [provable]: A new version takes the next number and leaves the version in use as it was. A save that did not know the newest version is refused, and the same files make no new version.
  Required scenarios: a-save-over-an-older-version-is-refused, the-same-files-make-no-second-version
- **DEFS-003** [provable]: The version in use is always one that exists, and it moves only when somebody who knew the last one says so.
  Required scenarios: the-version-in-use-is-moved-forward-and-back, a-new-version-is-tried-before-it-is-used
- **DEFS-004** [provable]: Putting away and taking back changes nothing else. What is put away can be read and takes no change.
  Required scenarios: an-archived-one-is-kept-and-takes-no-change
- **DEFS-005**: Files stay inside their folder, and a skill or an agent that a tool could not read is refused with the file, the field and the reason.
  Required scenarios: an-unusable-file-is-refused-by-its-field, files-stay-inside-and-under-the-limits, the-digest-tells-apart-where-a-text-ends, a-refusal-says-which-file-and-field
- **DEFS-006**: An agent turned from Claude's or Codex's file into an `AGENT.md` and back has every field it had. Comments outside a kept field are not carried over. What was changed in Nessa since then wins over what was kept aside.
  Required scenarios: a-claude-agent-comes-back-with-everything-it-had, a-codex-agent-comes-back-with-everything-it-had, a-file-turned-into-its-own-format-loses-nothing, a-model-chosen-in-nessa-wins-over-the-one-kept-aside, a-name-changed-in-nessa-wins-over-the-one-kept-aside, kept-text-survives-blank-lines-and-tabs, a-name-that-reads-as-something-else-is-still-a-name
- **DEFS-007**: Turning a file says for every field whether it stayed the same, was changed, was kept aside or was dropped.
  Required scenarios: a-model-goes-only-to-the-tool-that-runs-it, what-the-other-tool-has-no-place-for-is-told-as-dropped, a-turned-agent-is-told-field-by-field
- **DEFS-008**: The same request again is answered as before and not made again; the same request id with other content is refused. Every change leaves a record with who made it and what was there before, written with the change or not at all.
  Required scenarios: a-repeat-is-answered-and-not-made-again, a-repeated-switch-is-answered-and-not-made-again, a-change-without-its-record-is-not-made, the-record-says-who-and-what-was-there
- **DEFS-009**: Only the person themselves reads and changes their agents and skills. A plugin, a guest, a visitor and a device with a grant are refused by the Cedar policy. Every answer of the policy, yes and no, is kept with who asked, through what and for which call before anything is shown; the same answer again adds to its count. When the policy gives no answer, or it can't be kept, nothing is shown.
  Required scenarios: each-person-has-their-own, the-policy-admits-only-the-person-themselves, a-policy-without-a-name-is-refused, only-the-person-themselves-is-answered, nothing-is-shown-when-the-policy-gives-no-answer
- **DEFS-010**: An agent can be saved only when the skills it names, and the versions it names of them, are there.
  Required scenarios: an-agent-names-only-skills-that-are-there
- **DEFS-011**: At most 500 agents and skills and 1,000 versions of each are kept for a person. One more is refused and nothing is dropped. A long list, also of versions with long notes, is read in pages that fit one message.
  Required scenarios: a-long-list-comes-in-pages-by-name, one-more-than-the-most-is-refused, a-thousand-versions-are-kept-and-no-more, an-answer-fits-one-frame
- **DEFS-012**: A chat started with a saved agent or skills keeps exactly the versions it started with, whatever is used later and also after a restart. A name without a version means the one in use then.
  Required scenarios: a-chat-uses-and-counts-one-version, a-chat-keeps-the-versions-it-started-with, no-version-means-the-one-in-use-then, a-skill-asked-for-wins-over-the-agents-own, a-chat-is-told-the-versions-it-was-given, a-chat-that-asked-for-nothing-is-a-plain-one
- **DEFS-013**: A start that can't be had makes no chat: a name or version that is not there or is put away, a text over 96 KiB, an agent program that takes no instructions, or a caller who is not the person themselves. What the caller says wins over the saved agent.
  Required scenarios: a-start-that-cannot-be-had-makes-no-chat, what-is-put-away-or-missing-starts-nothing, a-name-that-is-not-there-is-not-found, what-the-caller-says-wins-over-the-agents-own-model, an-effort-the-model-lacks-is-left-out-or-not-usable, a-start-that-was-not-finished-is-chosen-again, a-text-over-the-limit-is-not-told, only-the-person-starts-with-their-own
- **DEFS-014**: `load_skill` gives a chat only its own skills, in the version it started with, and names their other files. Only a chat with skills has the tool.
  Required scenarios: only-a-chat-with-skills-has-the-tool, a-skill-is-read-in-its-version-with-its-other-files-named, a-name-that-is-not-the-chats-is-answered-with-those-that-are, the-answer-is-the-text-itself
- **DEFS-015**: In a chat that started with something saved, Claude and Codex tell the model of no skills but Nessa's.
  Required scenarios: such-a-chat-hides-the-programs-own-skills
- **DEFS-016**: Every turn that ends in such a chat is counted once: how it ended, how long it took, its tokens, and its tool calls with those that failed and those that were refused. No text is kept. Counting never holds up or fails a turn. The rows stay, a few hundred bytes for a turn.
  Required scenarios: each-turn-is-told-once-with-how-it-ended, a-turn-that-ends-in-an-error-is-told-as-failed, a-turn-that-finds-no-room-is-left-out
- **DEFS-017**: Each version has its own sums and its own list of turns, newest first and in pages. A turn counts for every version the chat started with, and says how often a skill was loaded in it.
  Required scenarios: each-version-has-its-own-sums-and-a-turn-counts-once, turns-come-newest-first-in-pages-and-by-version, a-store-from-before-the-numbers-opens-and-keeps-what-it-had
- **DEFS-018**: A version holds up to 100 files, 256 KiB in one and 1 MiB in all, and is read in parts that each fit one message. A save names what stays of the version it began from, so only what changed is sent.
  Required scenarios: the-parts-of-a-file-make-the-whole-file, a-change-keeps-the-rest-of-a-long-file, a-long-file-is-changed-from-the-version-it-was-read-in, the-text-below-the-header-is-found, the-contract-names-the-limits-that-are-kept
- **DEFS-019**: The description, the coding agent, the model, the effort and the skills are read and written as values, and every other field, the comments and the text below stay as they were. A value that was there already changes nothing. A text without a header that comes with a description gets one, so nobody else writes headers. The list says them for the version in use, with how many turns it ran.
  Required scenarios: a-header-field-changes-and-the-rest-stays, a-text-without-a-header-gets-one, comments-stay-and-a-value-said-again-changes-nothing, the-list-says-what-runs-and-how-often, a-save-changes-the-header-and-the-look-is-listed
- **DEFS-020**: A look makes no version, is changed also on what is in use, and leaves a record with what it was before.
  Required scenarios: a-look-is-two-plain-words, a-look-makes-no-version-and-leaves-a-record, a-store-from-before-the-looks-opens-and-keeps-what-it-had
- **DEFS-021**: The agents and skills in Claude's, Codex's and the shared folder are listed with whether each is new, changed or already kept, what becomes of its fields and which skills it needs. One that lies in two of them is listed once. Nothing outside a skill's own folder is read. What can't be used is listed with the reason, files that stay behind are counted, and a folder that can't be read in full is named.
  Required scenarios: only-agents-and-skills-of-the-folders-are-found, a-skill-is-read-with-its-text-files, what-is-too-much-is-read-no-further-and-refused, a-linked-skill-is-found-once-and-leads-nowhere-else, a-folder-that-cannot-be-read-is-told, what-lies-too-deep-or-is-named-too-long-is-told, the-folders-are-the-ones-the-agent-programs-use, the-id-of-a-found-one-reads-back, what-is-found-becomes-what-nessa-keeps, what-lies-there-is-listed-in-pages-with-how-it-stands, what-was-found-comes-in-pages-that-fit
- **DEFS-022**: Adding a found one saves what lies there at that moment. A new one is in use at once, a changed one becomes the next version and is not used yet, also when an older version already has its text. The record of the change names where it came from. Without the skills it names, an agent is not added.
  Required scenarios: what-is-on-the-computer-is-added-and-used, a-long-skill-and-its-agent-come-in-from-the-computer, what-was-changed-there-becomes-the-next-version, a-repeat-is-answered-also-when-the-file-is-gone, what-cannot-be-used-is-not-added
- **DEFS-025**: A found skill comes with where it was installed from when its installer wrote that down for exactly that folder: the record `skills` keeps in `.agents/.skill-lock.json`, or under `XDG_STATE_HOME`. Sign-in data in an address is left out, and a folder on this computer is not an origin. A copy made in an agent's own folder (`installMode: copy`) comes without one, because the record doesn't say which folder that is. Nothing is read from a name. A missing or broken record leaves the origin out and hides no skill.
  Required scenarios: a-skill-is-told-with-where-its-installer-got-it, without-a-readable-record-every-skill-is-still-found, an-origin-is-told-plainly-and-without-sign-in, where-a-skill-was-installed-from-comes-with-it, the-record-is-the-one-the-installer-writes

## When something fails

| What | What happens |
|---|---|
| The store can't be opened, or the policy can't be read at start | Every call says `not_supported`, and the rest of Nessa runs |
| The store fails during a change | `unavailable`; the change and its record are both there or neither is, so the same request can be sent again |
| The policy gives no answer | `unavailable`, nothing is shown |
| A saved text can't be read when a chat's agent program starts | That start fails with `unavailable` and is tried again with the next message. The chat never runs without what it was started with |
| Nessa stops in the middle of a turn, or a row can't be written | That turn is missing from the numbers. A failed write is logged |
| A chat was being made and Nessa stopped before it was there | The same request chooses its versions again, and those are the chat's |
| A folder of Claude or Codex can't be read | Its name is in `unread`; the other folders are listed |
| The record of installed skills is missing, too large or can't be read | The skills are listed without an origin; a broken record is logged |
| A found file is gone or changed when it is added | Gone: `definition_not_found`. Changed: what is there now is added |
| A save begins from a version that is not there | `definition_version_not_found`, nothing is saved |
| Two pages save at once | The second did not know the newest version: `definition_changed` |
| A chat is deleted | Its rows stay, with the chat's id and counts and nothing it said |

## Not here

Tuning, judging whether the work was good, what a turn cost, saved agents
in plugins' chats, tools and permissions of an agent, files that are not text,
agents and skills of a team or a project, plugins and agents that save versions, writing
back into the folders of Claude and Codex, a saved agent spoken to in the middle of a chat,
the folders of added accounts, the skills that come with plugins of those programs, and Kiro's and OpenCode's files.
