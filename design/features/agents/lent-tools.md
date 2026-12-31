# Tools a companion lends to its chat

## User intent

Saurav, 2026-12-25: a plugin beside a chat "lets the agent interact" with what it
shows and "provides those tools to that particular session when it's active". And
"the lent tools are just like CLI tools that we can let the agents know about that
they can use. So we don't have to put MCP into every single chat."

Issue: [#2978](https://github.com/nessalabs/nessa-agent/issues/2978).

Saurav, 2026-12-31: "we can have iMessage as a plugin", so that any chat can look
something up in it. No view stands beside such a chat, so a plugin can lend its
tools to every one of its person's chats
([#3395](https://github.com/nessalabs/nessa-agent/issues/3395)).

## The pieces

| Piece | What it does alone |
|---|---|
| A lent tool | A name, a description, what it takes, and the one server call it makes |
| [A companion](session-companions.md) | Lends its view's tools to the chat it stands beside, for as long as it stands |
| A plugin | Lends the tools it declares for every chat, for as long as it is installed |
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
- A view of Nessa's own lends tools too, declared in the same words a manifest uses.
  There is no plugin to make the call, so it is made as the person who put the view
  there, with the sign-in they did it by, as it stands now. The record says the
  agent asked. Rejected: a right of Nessa's own, which could outlive the person's.
- How much a view lends is said with the companion: everything, only what reads, or
  nothing. Whether a tool only reads follows from the right its call needs, so no
  tool can claim it. Rejected: a switch for each tool.
- An answer may carry a picture. The command saves it as a file and prints the path,
  since an agent reads pictures from files and a picture as text fills its context.
- The view hears what the agent did through its own companion, so a plugin can show
  it as Nessa's phone does. It hears the last use only, and numbers but no text: the
  chat's readers all get it, and an agent may type a password. Rejected: a stream of
  uses, which nothing needs yet.
- The agent is told in one line of its next turn. Rejected: an MCP server in each
  chat, which every turn would pay for, used or not.
- Tools for every chat are the same declaration, one level up in the manifest. The
  person reads them when they set the plugin up, under words that say every chat.
  Rejected: letting the plugin choose the chats later, which nobody would review.
- Only a chat its person alone works in gets them. In a shared chat a guest could
  have the agent read what only the owner may. A chat made for another plugin
  doesn't get them either, because that plugin reads what its agent finds.
  Shared means with a person, a group or a project's readers, or with a paired
  device or key. Where that can't be read, nothing is lent.
- **Known gap:** a plugin the person gave every chat may write in the person's own
  chats and read the answers, so it can have the agent use a lent tool. It could
  have that agent use its shell the same way. What it may do there is the person's
  decision when they give it every chat.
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
| The person turns lending off while a use waits its turn | Refused `not_lent` |
| The person who put Nessa's view there signs out, or loses the right | The tool is listed, and its use is refused `not_allowed`, or `not_signed_in` once the sign-in itself has run out |
| It goes, or moves to another `at`, while a use waits its turn | The use goes by what is lent once its turn comes |
| It goes while a use runs | The call that was sent finishes, and is answered |
| The agent's session ends while a use waits its turn | The call is not made |
| The plugin loses the right a tool needs, or no plugin may make that call | The tool is listed, and its use is refused `not_allowed` |
| Two companions lend a tool of one name | Each is used only by its full name, `plugin/tool` |
| The chat is handed to another person | The companion is not theirs, so nothing is lent |
| The plugin is turned off or removed, or the chat is shared, while a use waits its turn | Refused `not_lent` |
| The agent's session ends | Its pass opens nothing |
| Tools change during a turn | The command shows it at once. The line comes with the next turn a person starts |

## Requirements

- **LENT-001**: A view with the place `focus` may declare 1 to 16 `tools`. Each has a `name` (`[a-z][a-z0-9-]*`, at most 32 bytes, unique in the plugin), a `description` (1 to 400 characters, no control or invisible character), and a `call`: a `method`, the `params` it always sends, and optionally `at`, the param that takes the companion's `at`. Its `input` names what the agent adds, at most 16 params, each with a `type` (`string`, `number`, `integer` or `boolean`), a `description` whether it is `optional`, and optionally `as`, the param it is sent as, or a part of one, such as `spot.x`. One param named in two of `params`, `at` and `input`, a name given twice in one of them, and tools on another view, are refused as an invalid manifest. The review names every tool and what it does.
  Required scenarios: declared, wrong-place, param-named-twice, name-given-twice, seventeen-tools, sent-as-a-part, shown-in-the-review
- **LENT-002**: The tools lent to a chat are those of the companions its view lists, in that order, by full name. None is lent to another chat. A tool's own name, without its view's owner, is enough while no other tool lent to the chat has it. A name that is none of them is refused with the names there are.
  Required scenarios: listed-with-the-companion, gone-with-it, other-chat-has-none, by-its-own-name
- **LENT-003**: Using one makes its call as the plugin, for the person the companion was set for: the rights the plugin holds now, its own chats or everywhere, and one use at a time in a chat with at most 64 waiting, as for calls from one page. The answer, or the refusal's code and reason, goes to the agent. What the agent adds is checked against `input` first, and more than it names is refused `invalid_input` with nothing sent. A companion without an `at` does not lend a tool that needs one. A call that carries the id of its request gets a new one for each use, unless the tool names it.
  Required scenarios: used, right-turned-off, one-at-a-time, not-lent, input-refused, fixed-params-win, no-at, own-request
- **LENT-004**: Each use is recorded before its call is made: the chat, the plugin, the tool, the method, and that the chat's agent asked. It is one record: allowed, or denied when the plugin may not make the call. A terminal it opened is named by a second one, as for any call of the plugin's. When it can't be recorded, nothing is called. A companion removed or moved, a chat given to someone the plugin doesn't work for, or an agent's session ended, before the call is let through is denied too, however long its lookups took. A chat changes owner only before that moment or after the use is recorded.
  Required scenarios: recorded, denied, record-fails, gone-by-admission
- **LENT-005**: An agent's shell has a pass for its chat that opens listing and using lent tools and no other server of Nessa's. An agent whose commands run in Nessa's own shell server has the same pass there, and no other server is given it. It ends with the agent's session. It is never written to a log or a record.
  Required scenarios: opens-only-this, in-nessas-own-shell, ends-with-the-session, not-in-the-fingerprint
- **LENT-006**: `nessa tool` lists what is lent, a line each. `nessa tool NAME` shows what it takes, or uses it when it takes nothing. `nessa tool NAME JSON` uses it. The answer is JSON on stdout. A refusal is one line on stderr and a failing exit. Outside an agent's shell it says that it only works there. A picture in the answer is saved in a new file only this person can read, and its path stands where the picture was.
  Required scenarios: list, help, use, refused, outside, picture-saved
- **LENT-007**: When the line about what is lent to a chat differs from the one its agent was last told, the next turn a person starts carries one line that names the command and the tools (32 at most, then how many more), or says that none are lent any more. A chat nothing was ever lent to is told nothing, and neither is an agent that runs no tools.
  Required scenarios: told-once, told-when-changed, told-when-gone, never-told
- **LENT-009** [test]: A view of Nessa's own lends the tools Nessa declares for it, by the name `nessa/tool`. Its use is a call by the person who put it there, let through by the rights of the sign-in they used, read when the call is made, and only while that person may write in the chat. It is recorded as asked for by the chat's agent, also when it is refused.
  Required scenarios: nessas-tools, signed-out, signed-out-of-the-browser, right-gone, chat-given-away, recorded-for-the-agent
- **LENT-010** [test]: `sessions.setCompanion` may say what the view `lends`: `everything`, which it is when nothing is said, `reading`, only tools whose call needs a right that reads, or `nothing`. A tool that isn't lent is not listed, is refused `not_lent`, and is left out of what the agent is told.
  Required scenarios: everything, reading, nothing, changed-while-waiting
- **LENT-011** [test]: A companion says which of its tools the chat's agent used last: a number higher than for any use before, also after Nessa started again unless this machine's clock was set back, the tool's name, and the whole numbers the agent sent. Once the tool has answered, the same use also says the whole numbers of that answer, as many as fit with those sent in 16. Text is never there, neither sent nor answered. Only a use that was let through and recorded counts. Everyone who follows the chat hears of it. It is kept when the title, the status or what is lent changes, and gone when the companion shows something else.
  Required scenarios: told-to-followers, higher-each-time, no-text, answered, refused-not-told, kept-and-gone
- **LENT-013** [test]: A manifest may declare 1 to 16 `tools` at its top, in the same words as LENT-001 but without `at`. While the plugin is installed and on, they are lent to every chat of the person it works for, unless the chat is shared or was made for another plugin, and as long as the plugin is signed in. They come after those of the companions. No tool of a view in the same plugin has the name of one. Everything else is as for a companion's tools: the full name, the plugin's own call and rights, one use at a time, the record before the call, and the line in the next turn. Whether they are lent is asked again when the call is let through. The review says that every chat gets them.
  Required scenarios: declared, no-at, every-own-chat, not-when-shared, not-in-another-plugins-chat, name-given-twice, turned-off, recorded, shown-in-the-review
- **LENT-014** [eval]: A plugin with no view beside a chat lends a tool to it, and the chat's agent uses it from the shell. Once the plugin is removed, it is refused.
  Required scenarios: agent-uses-a-tool-of-an-installed-plugin
  Tier: pr
- **LENT-008**: A plugin puts its view beside a chat, and that chat's agent uses its tool from the shell with the page closed.
  Required scenarios: agent-uses-a-lent-tool
  Tier: pr
- **LENT-012** [eval]: A plugin has what Nessa's own simulator has: its view beside a chat shows the live picture, that chat's agent taps the phone with a tool the view lends, and the view shows where.
  Required scenarios: plugins-own-simulator

## Who owns what

| Fact | Owner |
|---|---|
| Which tools a view has | the installed package, or for Nessa's own view `crates/nessa-gateway/src/product/lent_tools/` |
| Whether they are lent now | the companion, by the rule that shows it, or for every chat the installed plugin |
| Which chats a plugin's own tools reach | Cedar `app.lend` in `crates/nessa-conversation-stores` |
| How much of them is lent | the companion, by its `lends` |
| Whether a tool is lent to the agent | Cedar `lent_tool.*` in `crates/nessa-app-package`, from the companion's `lends` and the right the tool's call needs |
| Whether the call may be made | Cedar, as for the plugin's own call, or the person's for Nessa's own view |
| Which tool was used last | the companion, in memory |
| What the agent was last told | the notes saved with its session |
| The pass | `ConversationGrants`, with what each pass opens |

## Plan

- [x] `declare` Tools in a manifest, and in the review a person reads.
- [x] `lend` What is lent to a chat, from its companions.
- [x] `use` The call as the plugin, its record and its refusals.
- [x] `shell` The pass, the environment, and `nessa tool`.
- [x] `tell` The line in the next turn.
- [x] `story` LENT-008.
- [x] `nessa` Nessa's own view lends too, by the person's sign-in.
- [x] `everywhere` Tools of a plugin for every chat of its person.
- [x] `lends` How much is lent, chosen with the companion.

Listing is O(companions × tools), at most 8 × 16, and 16 for
each installed plugin that lends to every chat. A use reads the companions once.
