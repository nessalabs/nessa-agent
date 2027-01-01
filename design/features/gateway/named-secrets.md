# A key in a message is sent as its name

## User intent

> "can we detect in our composer common api key types for open ai anthropic
> higgsfield elevenlabs like most popular ones so we can automatically suggest
> users to store it in vault? and for agent we can automatically convert it to a
> nessa vault thing temortatily and just give it the name like API_KEYX [...]
> when users press send with API keys we can maybe show a thingj ust above
> composer and focus on the api keu name sand give them an optino to save to
> vault? if vault is not setp ask them to enter the 3 digit or more pin iand
> confirm and setup nessa vault and then show hem to save"

(Saurav, 2026-12-26. Issue [#2909](https://github.com/nessalabs/nessa-agent/issues/2909).)

> "lets also have maybe @vault thing so users can trigger vault and save it as
> needed?"

(Saurav, 2026-12-26.)

> "also pressing @ should start showing those options we have under @ do like a
> fuzzy search can you fix that these should be fast we also want to maybe add
> listing tasks or chats there later on but for now just build that"

(Saurav, 2027-01-01.)

A person pastes an API key into a message because they want the agent to use it.
Today the key itself goes to the model, into the saved chat and into every copy
of that chat. They should be able to paste it the same way, and the agent should
be able to use it, while only its name leaves the composer.

The goal is that the key is usable and not told. The step above the composer and
the vault are how.

## The primitives

| Primitive | What it is | Owner |
|---|---|---|
| A secret in text | Where in a text a key stands, whose it is and what to call it. O(n) in the text for each format | `src/desktop/secrets/model/find-secrets.ts` |
| A named secret | A name, a value, whose it is, where it is kept, and the chats it was given to | `named_secrets` in `nessa-gateway-machines` |
| The `@` word | The word starting with `@` that is being written, and which choices fit it. Knows nothing of keys, so chats or tasks can be listed by it later. O(choices × words in a label × label length) for each letter | `src/desktop/model/at-word.ts` |
| Using one | A command with the value in its environment under that name, and the value hidden in what the command says | the `nessa-secrets` tools in `nessa-server` |

A plugin, the phone or a workflow can call the same methods later. The
finder and the `@` word live in the window.

## Observations and assumptions

- Formats come from what the providers and public secret scanners document
  (read 2026-12-26). Higgsfield, Mistral, Cohere and some others give keys
  without a mark of their own. Those are found by the name that stands before
  them, as in `HF_KEY="…"` or "my Higgsfield key is …".
- The vault takes a password of 4 digits or more. That was decided on
  2026-12-22 ([short passwords](vault-short-password.md)) and stays: with 3
  digits a guesser has a tenth as many to try.
- A command that is given a key can do anything with it, such as write it to a
  file or send it somewhere. Hiding covers the key as it is written, and any 16
  letters of it in a row. It does not cover a key that the command turned into
  something else. The person chooses which chat gets a key for that reason.
- A team's chat has no tools that use a person's credentials, so the step is not
  shown there and what is typed is sent. A chat that works in a sandbox or on
  another machine is told by the tool that a key can't be used there.
- Files and pictures attached to a message are not searched.
- The floating panel, the phone and a chat shared by someone else send what is
  typed, as before.

## Requirements

- **NAMEDSECRET-001**: Text with a key of a known format, or a long random value assigned to a name that says it is a key, is found with whose it is and a name to use. Placeholders, variables, ids, hashes and links are not. The same key twice is one key, and two keys get two names.
  Required scenarios: known-formats, named-by-what-stands-before-it, what-is-not-a-key, one-key-twice
- **NAMEDSECRET-002**: Pressing Send with a key in the message sends nothing. A step above the composer names the key, with the name ready to be typed over, and offers to save it in the vault or to use it in this chat only. Escape goes back to the message as it was. A key that is not one is sent as typed.
  Required scenarios: the-step-opens, not-a-key, from-the-overview
- **NAMEDSECRET-003**: In every order of presses and answers, a message goes at most once, and it goes only after every key in it is kept or was said not to be one. A key that could not be kept leaves the message in the composer, and the step says why. A message that was changed meanwhile is not sent. Once Send needs no more answers from the person, the message goes also when they move to another chat before it left. The check for keys loads after the window opens. A message sent before that waits for it and is never sent unchecked, nor once its text or attachments changed. If the check can't load, the message stays in the composer and the window says so.
  Required scenarios: every-order, typing-after-a-refusal, sent-before-the-check, the-check-does-not-load
- **NAMEDSECRET-004**: Saving to a vault that is locked or not set up asks for its password first, in the vault's own dialog, and then goes on by itself. Closing that dialog keeps the step open and sends nothing.
  Required scenarios: vault-dismissed
- **NAMEDSECRET-005**: The message that is sent has `$NAME` where the key was, and a last line that tells the agent how to use it. The key is in no saved message, answer, record or log.
  Required scenarios: only-the-name-is-sent, the-message-that-goes, no-part-of-the-key-is-left
- **NAMEDSECRET-006**: A key for one chat is kept in the gateway's memory only and can't be used after a day. It leaves memory at the next call about keys, or when the gateway stops. A saved key is kept in the vault and nowhere else. No method answers a key, only its name, whose it is and its last four letters. A locked vault may hide a key, and that is said. One that was never set up holds none.
  Required scenarios: held-for-a-day, saved-in-the-vault, no-answer-holds-a-key, a-vault-nobody-set-up
- **NAMEDSECRET-007**: One person has one key under one name. The same name with the same key again only gives it to the chat. The same name with another key is refused, and nothing is replaced. One person never sees, uses or deletes another person's key.
  Required scenarios: same-again, name-taken, apart-by-person, the-one-shown-is-the-one-used
- **NAMEDSECRET-008**: Whether a chat may use a key is Cedar's decision, asked for each command. It may when the key's person is the one whose chat it is and the key was given to that chat. Writing `$NAME` of a saved key in another chat gives it to that chat.
  Required scenarios: every-policy-counts, given-to-another-chat, a-saved-name
- **NAMEDSECRET-009**: A command runs with the key in its environment, in the chat's folder, for a turn its person started, on this computer only. What it says comes back with the key hidden. A call stopped before its command starts runs nothing.
  Required scenarios: runs-with-the-key-and-hides-it, elsewhere-is-refused
- **NAMEDSECRET-010**: Keeping, giving, using and deleting a key are recorded before they happen and as they ended, also when refused, and never with the key. A key whose day is over is recorded as ended by time, and is never used while that record is missing. Nothing happens that can't be recorded. A command whose end can't be recorded is answered as an error, not with its output.
  Required scenarios: every-change-and-use-is-on-record, nothing-happens-without-a-record
- **NAMEDSECRET-011**: Settings lists the keys by name under Security and deletes one. A deleted key can't be used from then on.
  Required scenarios: listed-and-deleted
- **NAMEDSECRET-013**: The list above the composer offers the saved keys and a new one (NAMEDSECRET-015). Picking a key puts its `$NAME` where the `@` word stood. A new key can be pasted there, named, and kept as in the step for a found key, and its `$NAME` takes the same place. Nothing is sent by it. Escape, or a space, leaves the word as text.
  Required scenarios: opens-when-typed, picked, a-new-key, never-sends, enter-picks
- **NAMEDSECRET-015**: `@` at the start of a word in the message opens the list at once, with everything there is to pick. Each further letter narrows it without asking the gateway again: a choice fits when the letters stand in its name in order, from the start of one of its words, or in the same way in its kind ("vault"). Names that fit come first. Keys already known to the window are shown while it asks for the newest. With nothing that fits there is no list, and Enter sends the message. After Escape, writing on in the same word opens nothing, until another `@` word is begun or the text before it changes. An `@` inside a word, as in an address, opens nothing, and neither does one that came with other text, as in a paste, a saved draft or a message that was put back, until its word is written on.
  Required scenarios: opens-on-the-sign, only-when-written, narrows-as-typed, stays-with-its-word, known-keys-at-once, nothing-fits, escape-leaves-the-word
- **NAMEDSECRET-014**: The name of a kept key is drawn as a pill with a key: in the message being written, in the message that was sent, and where the agent writes it. The line that tells the agent how to use the key is not shown. The text itself stays `$NAME` everywhere, and a `$NAME` that is no kept key stays text.
  Required scenarios: drawn-as-a-pill, known-names-only, the-telling-line-is-not-shown
- **NAMEDSECRET-012**: A person pastes a key into the window's composer, sets up the vault from there, and the agent uses the key it was only given the name of.
  Required scenarios: a-pasted-key-becomes-a-name

## How it goes

```mermaid
sequenceDiagram
    participant P as Person
    participant W as Window
    participant G as Gateway
    participant V as Vault
    participant A as Agent
    P->>W: Send "try sk-proj-…"
    W->>P: What to call it, and where to keep it
    P->>W: OPENAI_API_KEY, Save to vault
    opt the vault is locked or not set up
        W->>P: The vault's own dialog
    end
    W->>G: secrets.set
    G->>G: Record what is asked
    G->>V: Keep it, given to this chat
    G->>G: Record how it ended
    W->>G: Send "try $OPENAI_API_KEY"
    G->>A: The message
    A->>G: run_with_secrets
    G->>G: Cedar: may this chat use it?
    G->>G: Record the use
    G->>A: What the command said, with the key hidden
```

The step above the composer:

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Picking: @ is typed at the start of a word
    Picking --> Picking: the word grows or shrinks
    Picking --> Closed: a name is picked, Escape, or a space
    Picking --> Asking: a new key
    Closed --> Asking: Send with a key in the message
    Asking --> Closed: Escape, or the message changed
    Asking --> Unlocking: Save to vault
    Unlocking --> Asking: the vault's dialog was closed
    Unlocking --> Keeping: the vault is open
    Asking --> Keeping: Use in this chat
    Keeping --> Asking: refused, with why
    Keeping --> Closed: every key is kept, and the message goes or the name takes the place of the @ word
    Asking --> Closed: nothing in it is a key, and it goes as typed
```

| What happens | What follows |
|---|---|
| The message changes while the vault's dialog is open or a key is being kept | Nothing is sent. A key that was kept stays kept |
| Send is pressed again meanwhile | Nothing more happens |
| The answer to keeping a key is lost | The step says so. Trying again gives the same name and key, which changes nothing |
| One of two keys was kept, and the other is refused | The step stays for both. Trying again is safe for the first |
| The chat's pane is closed while the step is open | Nothing is sent |
| A key is kept for one chat while the vault is locked, and the vault turns out to hold another key under that name | The one in memory stands in front: it is the one listed, given, used and deleted. The one in the vault comes back once the other is gone. A chat that was given only the vault's one goes on with that |
| Two keys are saved at once | One after the other. Neither is lost |
| A key is deleted while a command runs with it | That command goes on. The next one is refused |

## Who owns what

| Fact | Owner |
|---|---|
| The saved keys | the vault, in one entry with who saved each and the chats it was given to |
| The keys for one chat | the gateway's memory |
| Whether a chat may use a key | Cedar, `named_secrets/infrastructure/cedar` |
| Whether a turn may call the tool | the agent tools' own admission |
| How a password opens the vault | [short passwords](vault-short-password.md) |

## Bounds

A key has 20 to 2,048 printable letters without spaces. A name has up to 64
capital letters, digits and underscores and starts with a letter. One person's
gateway keeps up to 64 keys in each place. A key remembers the last 16 chats it
was given to. The vault's largest entry goes from 16 KiB to 64 KiB for this;
files written before open as they did.

## Plan

- [x] `find` Finding a key in a text.
- [x] `keep` The named keys, the policy, the record and the methods.
- [x] `use` The tools.
- [x] `step` The step above the composer, and the row in Settings.
- [x] `story` The evaluation story.
