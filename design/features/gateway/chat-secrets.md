# Feature: The keys a chat needs, has, and is waiting for

## User intent

Saurav, 2026-12-30: "add some developer friendly components like database browser and
postman like thing which we only load when users need and we notice it agents can
suggest that for a project build". On the mocks: "pay attentioni to the alignemnet and UI
stuff when you code". On the order: Services, then Secrets, the database browser and the
API tester, each built into Nessa in its own code.

A project stops when a key is missing. The agent can't make one up, so it asks in words,
and the person has to know that a key pasted into the message is kept safe. The goal: the
agent asks for a key by its name, the person gives it in the place where it is asked for,
the agent goes on by itself, and at any time the person sees which keys this chat has and
can change or take back one.

This is the second of the project tools, after
[services](running-services.md). The
[mock](https://claude.ai/artifact/HztUJk29V3w6pXHokrj5ft) shows all of them.

## The pieces

| Piece | What it does alone |
|---|---|
| Asking for a key | `ask_for_secret`, a tool of the server that already runs commands with keys. It puts a [small view](../agents/chat-views.md) of the kind `key` in the chat: a name, whose it is and what for |
| Giving it | Keeps the key under that name for this chat, then answers the view |
| The keys of a chat | A page beside the chat: what is asked for, what the chat may use, what else is saved |
| Changing one | A new value under the same name |
| Taking one back | The chat may no longer use it. It stays saved |

## Observations and assumptions

- Named keys exist and stay as they are ([named secrets](named-secrets.md)): one owner for
  the keys, Cedar for their use, the vault for what is saved, and a command that gets a key
  without the agent seeing it.
- A press on a view gives the agent exactly one turn, also after a restart (CHATVIEW-002).
  When that turn is over the view is open again, with the second number of its version one
  higher (CHATVIEW-003). So the version says whether what the agent asked last was ever
  answered.
- Whoever may send a message in a chat may press a view, and may also type "the key is
  ready". A press is therefore no proof of a key, and the agent finds out by using it.
- The tools for keys are not in a team's chat, and answer only in a chat whose folder is on
  this computer.
- A key has 20 to 2,048 printable letters without spaces, because less can't be hidden
  safely in what a command says.
- A name remembers the last 16 chats it was given to (named secrets). An older chat loses
  it, and its agent asks again.
- A service that Nessa keeps running gets no key. A later gateway starts nothing by itself,
  but the key would stand in the record of the process. That is a later step.
- Which keys a project needs is read from its files by nobody yet. The search is a later
  step, in a program of its own that is killed when it is late.

## Decisions

- **No second record of what is missing.** The ask is a view in the chat's journal, and the
  keys are in the ring. The window puts the two next to each other.
- **The tool stands with the other tools for keys, not in `show_view`.** So it is missing
  where they are missing and refuses where they refuse. `show_view` refuses the kind `key`.
- **The gateway writes the buttons and the words for a place that can't draw the view.**
  They are saved with it, so what comes back from a press is never the agent's.
- **Keep first, then answer.** Nessa's windows answer the view only after the gateway said
  that the key is kept and given to this chat. The answer has the name, never the value.
- **An ask is answered once.** It waits while its view is open and was not answered since
  the agent last changed it. After "Not now", or after a key was given, the same view asks
  no more, also when the key is taken back. The agent asks again with a new one.
- **A key that was given while nobody told the agent can still be told.** The view then says
  that the chat has it, with one button.
- **A name that is saved already is given with one press.** Nothing is typed again.
- **Another value is never put over a kept one by accident.** `secrets.set` goes on
  refusing it (NAMEDSECRET-007). Changing one is a call of its own, `secrets.replace`. It
  changes the one that is listed. When there are two under one name, that is the one this
  chat uses, or the one in memory when it uses neither.
- **Taking back goes to every place that can be read.** With a locked vault, the one in
  memory is taken back. One that only the vault can have is refused as locked.
- **Whether a chat has a key is Cedar's answer,** the same one a command gets.
  `secrets.list` gives it for a chat when it is asked to. While the vault is locked the page
  says so and calls nothing missing that may be in it.
- **The value is not shown again,** not even to the person. The mock had an eye button.
  NAMEDSECRET-006 says that no method answers a key, and it stays so: the last four letters
  tell two keys apart.
- **A window goes by the gateway's answer, not by its own copy of the list.** The copy can be
  old: a day ends, the gateway restarts, another window takes a key back. So the list is read
  again when an ask appears and after every refusal, and "Tell the agent" asks the gateway
  first. The list that comes back with a change counts as old as the moment the change was
  sent. When anything else was asked since, it is dropped and the list is read again.
- **While the page is open, the card in the chat only says "Asked for in Keys".** One ask has
  one field.
- **"Ask me first" of the mock is not built.** It is a question for each command, which the
  [reviews](../agents/reviews-and-questions.md) own. The page has given and not given.
- **The page's button is worked out in the window,** from the person's own keys and the
  chat's views, and only in their own chat on this computer. The gateway's list of what
  stands beside a chat goes to everybody who can read it, so it is not there.
- **Asking needs no permission.** The call only shows a view, so it is one of the calls that
  [go through with no question](../agents/unasked-calls.md) in the owner's own turn.
- **Each ask is a view of its own.** The tool takes no earlier one, so asking again never
  moves a card the person has scrolled past.
- **A policy that can't answer counts as "this chat doesn't have it"** in the list. The
  person can then give it again, and the command itself is still decided by Cedar.
- **The page is called "Keys",** as in the rest of Nessa. A saved key is deleted in
  Settings, not here.
- **What the agent writes under "what for" is its own words.** It has no field for a value,
  but nothing stops it from writing one there, as in any message.

## Where a chat can be

| The chat or window | The ask | Giving, and the page |
|---|---|---|
| here, in the main window | shown | yes |
| here, in the panel | shown | opens Nessa's main window, where the vault's dialog is |
| in a sandbox, or on another machine | refused, and the agent is told why | no |
| a team's | there is no such tool | no |
| shared with a guest | the guest reads it | only the person whose chat it is |
| of another gateway, or read on a phone | its words | no |
| in Simple mode | shown | giving, without the page |

## State and order

```mermaid
stateDiagram-v2
    [*] --> Asked: the agent asks
    Asked --> Keeping: a key is pasted
    Asked --> Keeping: the saved one is given
    Asked --> Settled: Not now
    Keeping --> Asked: refused, with why
    Keeping --> Given: kept, and given to this chat
    Given --> Answering: by itself, or by the button when the window had closed
    Given --> Asked: that button was pressed, and the key is gone
    Answering --> Settled: the agent gets its turn
    Asked --> Ended: the agent ends it
    Settled --> Ended: the agent ends it
    Settled --> [*]
    Ended --> [*]
```

When the agent asks again, that is another view. The model is on the [state page](../../../docs/state/services/gateway/chat-secrets.md).

| Order | Result |
|---|---|
| Two windows give the same key | It is kept once. One answer goes, the other window sees the view answered |
| Two windows give different keys | The second is refused: the name holds another key |
| The answer to keeping it is lost | The view says so. Trying again gives the same name and key, which changes nothing |
| The answer to the press is lost | It is a message on its way, as any press, and goes once |
| The window closes after the key was kept | The view says that the chat has it, and one press tells the agent |
| The vault is locked | Its password is asked for in the vault's own dialog, then it goes on. Closing that dialog keeps the view open |
| A key is gone while the window still shows it as given | "Tell the agent" asks the gateway, sends nothing, and the card has its field again |
| "Not now" is pressed on one card while the other keeps the key | The first of the two is sent, the other is not |
| The name holds another key | What was typed stays, and one press uses the saved one instead |
| The agent changes or ends the view while the key is being kept | The key stays given. Nothing is sent, and the view shows what the agent made of it |
| The gateway restarts, a day ends, or the key is taken back between the press and its turn | The agent's command is refused as `secret_not_here`, which tells it to ask |
| A key is changed or taken back while a command runs with it | That command goes on with what it got. The next one gets the new key, or is refused |
| A key is taken back, and its name is written in a message again | The chat has it again. The person wrote it |

## Requirements

- **CHATSECRET-001** [test]: `ask_for_secret` puts one view in the chat that names a key, whose it is and what for, with the gateway's own two buttons. A name or a service that `secrets.set` would refuse is refused here, and so is a chat that could not use the key. `show_view` can't make such a view. The agent is told to ask with it wherever it was told to have a key pasted.
- **CHATSECRET-002** [model]: However giving, "Not now", the agent's changes, a lost answer, a closed window and two windows fall together, a window says that a key is ready only after it was kept for that chat, the agent hears it at most once for each time it asked, what was answered asks no more until the agent asks again, and what is asked can always be answered.
  Model rules: gateway-chat-secrets#ToldOnlyAfterKept, gateway-chat-secrets#AnsweredOnce, gateway-chat-secrets#RefusedIsShownRight, gateway-chat-secrets#AskCanBeAnswered, gateway-chat-secrets#GivingEnds
- **CHATSECRET-003** [test]: Giving a key in the view keeps it in the vault, or for a day in this chat only, and then answers the view. A refusal says why on the view, keeps what was typed and sends nothing. The value is held by the open view alone: it is in no draft, store, message, record or log.
- **CHATSECRET-004** [test]: `secrets.replace` puts a new value under a listed name and leaves its place and its chats, and refuses a name that is not there. `secrets.revoke` takes a key back from one chat in every place that can be read. Both are recorded before they happen and as they ended, never with the key, and are refused when they can't be recorded.
- **CHATSECRET-005** [test]: The page beside a chat shows what is asked for first, then the keys this chat has, then the person's other saved ones. It gives, changes and takes back one, adds a new one, and has a state for none, many, a locked vault, a refusal and a list that can't be read. Its button is there while the chat has or is asked for a key, as far as the chat's messages are loaded.
- **CHATSECRET-006** [eval]: An agent asks for a key it lacks. The person pastes it into the view, the agent runs a command with it, and the person takes it back beside the chat, after which the next command is refused.
  Required scenarios: asked-given-taken-back
- **CHATSECRET-007** [test]: Where a key can't be given, the view shows what is asked for without a field: in the panel it opens Nessa's main window, elsewhere it is words only.

## Who owns what

| Fact | Owner |
|---|---|
| That an agent asked, and whether that was answered | the session journal, as any view |
| The keys, and which chats have them | `named_secrets` in `nessa-gateway-machines` |
| Whether a chat may use one | Cedar, `named_secrets/infrastructure/cedar` |
| What a name and a service may be | `SecretName` and `ServiceName` there. The tool uses them |
| Which name is missing | nobody keeps it. `src/desktop/secrets/model` works it out |

## Plan

- [x] `calls` `secrets.replace`, `secrets.revoke`, and which keys a chat has.
- [x] `ask` The tool and the view's kind.
- [x] `give` The view in the chat and in the panel.
- [x] `page` The page beside the chat.
- [x] `story` The evaluation story.

## Adversarial review

- Reviews of the code found that a window's copy of the list could be old, so a card could
  say that a chat has a key that is gone, with no way to give one. The model had let a window
  see the truth, so it could not show that. Now each window has a copy that may be old. They
  also found that a chat could be shown another key than the one it uses when two are kept
  under one name.
- A review of the pull request found that a window took the list that was answered last for
  the newest one. Two keys given at once could leave one out.
- An independent review of the first plan found that a press is no proof of a key, that a
  view opens again after its turn and would have asked for ever, and that `show_view` would
  have asked for keys in chats that can't use one. The tool moved to the server for keys,
  and "asked" is now read from the view's version.
- It found two rules of the model that could not fail. They are gone, and named secrets'
  own tests go on holding them.
