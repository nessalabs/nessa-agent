# Feature: Saved agents and skills with fixed versions

## User intent

Saurav, 2026-12-30: agents and skills are two things Nessa keeps, each with
versions, so that what one version does can be measured against another. An agent
can be turned into the file of another tool and back. First without a page of its own.

Issue `#3381`. Starting a chat with one version, loading skills by version and the
numbers for each version come next, on the same issue.

## Observations and assumptions

- Nessa keeps no skills. Each agent program loads what lies in its own folders, so
  nobody can say which text a chat ran with.
- `SKILL.md` is the same file for every tool. The files that describe an agent are not:
  Claude's is Markdown with a header, Codex's is TOML.
- A frame between a window and the gateway holds 64 KiB.
- An answer can be lost, and the request is then sent again.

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

## Who owns what

| Fact | Owner |
|---|---|
| Which version is newest and in use, and what may follow | `nessa-definitions-core` |
| What the files may say, their digest, and turning them | `nessa-definitions` |
| Each person's agents and skills, every version, and the record of changes | `nessa-definitions-store` |
| Who may read and change them | The Cedar policy in `nessa-definitions-store` |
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

## When something fails

| What | What happens |
|---|---|
| The store can't be opened, or the policy can't be read at start | Every call says `not_supported`, and the rest of Nessa runs |
| The store fails during a change | `unavailable`; the change and its record are both there or neither is, so the same request can be sent again |
| The policy gives no answer | `unavailable`, nothing is shown |

## Not here

A page for them, tuning, tools and permissions of an agent, files that are not text,
more than 54 KiB in one version, agents and skills of a team or a project, plugins and
agents that save versions, and Kiro's and OpenCode's files.
