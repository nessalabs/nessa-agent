# Tools a companion lends to its chat

## User intent

Saurav, 2026-12-25: a plugin beside a chat "lets the agent interact" with what it
shows and "provides those tools to that particular session when it's active". And
"the lent tools are just like CLI tools that we can let the agents know about that
they can use. So we don't have to put MCP into every single chat."

Issue: [#2978](https://github.com/nessalabs/nessa-agent/issues/2978).

## The pieces

| Piece | What it does alone |
|---|---|
| A lent tool | A name, a description, what it takes, and the one server call it makes |
| [A companion](session-companions.md) | Lends its view's tools to the chat it stands beside, for as long as it stands |
| `nessa tool` | A command in the agent's shell that lists and uses what is lent to its own chat |

## Decisions

- A tool is a server call with a name, so it can do nothing the plugin could not
  do itself, and it works while the plugin's page is closed. Rejected: asking the
  page to do it, which works only while the page is open.
- Tools are declared in the manifest, on the view that stands beside chats. The
  person sees them when they review the plugin. Rejected: naming them in
  `sessions.setCompanion`, where a plugin could change them later.
- What a tool always sends is fixed by its declaration, and one field may take the
  companion's `at`. The agent can't change either, so a tool of one phone does not
  reach another.
- A use is the plugin's own call, checked as one, and never the person's. The
  agent asked for it, and the record says so.
- The agent is told in one line of its next turn. Rejected: an MCP server in each
  chat, which every turn would pay for, used or not.
- The command and an MCP server would be the same two operations, list and use,
  over the socket agents already reach Nessa by. Only the command is built.
- The agent's shell gets a pass that opens these two operations for its chat and
  nothing else. Everything the shell starts can read it. The pass its MCP servers
  hold opens much more, so it is not used here.
- **Left out:** a switch in a chat that offers the same two operations as MCP, for
  an agent without a shell or whose shell can't reach the socket.
- **Left out:** agents that run on another machine or in an organization's sandbox.
  The socket is on this one, so they get no pass and are told nothing.
- What a tool takes is a short list of plain params, not a JSON Schema. The call
  checks its own params in full, so this only has to tell the agent what to send
  and refuse what the tool does not name.

- An update that adds tools but asks for no new right is not reviewed again, as one
  that adds a view is not. A tool can do nothing the plugin could not already do.
- Whether the agent has a pass follows from where it runs: on this machine, with the
  socket open. The line to the agent goes by the same.

## State and order

| Order | Result |
|---|---|
| The companion goes, then its tool is used | Refused `not_lent` |
| It goes, or moves to another `at`, while a use waits its turn | The use goes by what is lent once its turn comes |
| It goes while a use runs | The call that was sent finishes, and is answered |
| The agent's session ends while a use waits its turn | The call is not made |
| The plugin loses the right a tool needs, or no plugin may make that call | The tool is listed, and its use is refused `not_allowed` |
| Two companions lend a tool of one name | Each is used by its full name, `plugin/tool` |
| The chat is handed to another person | The companion is not theirs, so nothing is lent |
| The agent's session ends | Its pass opens nothing |
| Tools change during a turn | The command shows it at once. The line comes with the next turn a person starts |

## Requirements

- **LENT-001**: A view with the place `focus` may declare 1 to 16 `tools`. Each has a `name` (`[a-z][a-z0-9-]*`, at most 32 bytes, unique in the plugin), a `description` (1 to 400 characters, no control or invisible character), and a `call`: a `method`, the `params` it always sends, and optionally `at`, the param that takes the companion's `at`. Its `input` names what the agent adds, at most 16 params, each with a `type` (`string`, `number`, `integer` or `boolean`), a `description` and whether it is `optional`. One param named in two of `params`, `at` and `input`, a name given twice in one of them, and tools on another view, are refused as an invalid manifest. The review names every tool and what it does.
  Required scenarios: declared, wrong-place, param-named-twice, name-given-twice, seventeen-tools, shown-in-the-review
- **LENT-002**: The tools lent to a chat are those of the companions its view lists, in that order, by full name. None is lent to another chat.
  Required scenarios: listed-with-the-companion, gone-with-it, other-chat-has-none
- **LENT-003**: Using one makes its call as the plugin, for the person the companion was set for: the rights the plugin holds now, its own chats or everywhere, and one use at a time in a chat with at most 64 waiting, as for calls from one page. The answer or the refusal's code goes to the agent. What the agent adds is checked against `input` first, and more than it names is refused `invalid_input` with nothing sent. A companion without an `at` does not lend a tool that needs one. A call that carries the id of its request gets a new one for each use, unless the tool names it.
  Required scenarios: used, right-turned-off, one-at-a-time, not-lent, input-refused, fixed-params-win, no-at, own-request
- **LENT-004**: Each use is recorded before its call is made: the chat, the plugin, the tool, the method, and that the chat's agent asked. It is one record: allowed, or denied when the plugin may not make the call. A terminal it opened is named by a second one, as for any call of the plugin's. When it can't be recorded, nothing is called. A companion removed or moved, a chat given to someone the plugin doesn't work for, or an agent's session ended, before the call is let through is denied too, however long its lookups took. A chat changes owner only before that moment or after the use is recorded.
  Required scenarios: recorded, denied, record-fails, gone-by-admission
- **LENT-005**: An agent's shell has a pass for its chat that opens listing and using lent tools and no other server of Nessa's. It ends with the agent's session. It is never written to a log or a record.
  Required scenarios: opens-only-this, ends-with-the-session, not-in-the-fingerprint
- **LENT-006**: `nessa tool` lists what is lent, a line each. `nessa tool NAME` shows what it takes, or uses it when it takes nothing. `nessa tool NAME JSON` uses it. The answer is JSON on stdout. A refusal is one line on stderr and a failing exit. Outside an agent's shell it says that it only works there.
  Required scenarios: list, help, use, refused, outside
- **LENT-007**: When the line about what is lent to a chat differs from the one its agent was last told, the next turn a person starts carries one line that names the command and the tools (32 at most, then how many more), or says that none are lent any more. A chat nothing was ever lent to is told nothing, and neither is an agent that runs no tools.
  Required scenarios: told-once, told-when-changed, told-when-gone, never-told
- **LENT-008**: A plugin puts its view beside a chat, and that chat's agent uses its tool from the shell with the page closed.
  Required scenarios: agent-uses-a-lent-tool
  Tier: pr

## Who owns what

| Fact | Owner |
|---|---|
| Which tools a view has | the installed package |
| Whether they are lent now | the companion, by the rule that shows it |
| Whether the call may be made | Cedar, as for the plugin's own call |
| What the agent was last told | the notes saved with its session |
| The pass | `ConversationGrants`, with what each pass opens |

## Plan

- [x] `declare` Tools in a manifest, and in the review a person reads.
- [x] `lend` What is lent to a chat, from its companions.
- [x] `use` The call as the plugin, its record and its refusals.
- [x] `shell` The pass, the environment, and `nessa tool`.
- [x] `tell` The line in the next turn.
- [x] `story` LENT-008.

Listing is O(companions × tools), at most 8 × 16. A use reads the companions once.
