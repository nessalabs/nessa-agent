# Feature: Try a project's API

## User intent

Saurav, 2026-12-30: "add some developer friendly components like database browser and
postman like thing which we only load when users need and we notice it agents can
suggest that for a project build". On finding things: "discovering these should be aysnc
and isolated in its own code and such that nessa runs ok so we are not filling our code
logic with these and if these fail for some reason that processs should just be killed and
not affect our process". On the mock: "Maybe you can add some colors in get, post, delete,
like normally how Postman and other tools have it. This is a bit too bland".

Somebody who builds an API with an agent wants to try it: does this address answer, what comes
back for a wrong code. Today they leave Nessa for another app and type the request there, or
ask the agent. The goal: the requests an agent wrote for the project are a list beside the
chat, and one press sends one.

This is the last of the project tools, after [services](running-services.md),
[keys](chat-secrets.md) and [databases](project-databases.md). The
[mock](https://claude.ai/artifact/4i2bpxYSbxF3AQ8pzwJUjo) shows all of it. Issue:
[#3370](https://github.com/nessalabs/nessa-agent/issues/3370).

## The pieces

| Piece | What it does alone |
|---|---|
| The reader | A program that does one thing and ends: reads the requests in a folder's `.http` files |
| The gateway's calls | Decide who may ask, run the reader, and stop it when it is late |
| The page | The list, one request to change and send, and its answer, beside the chat |
| Sending | [`localPages.request`](local-pages.md), which was there before |

## Observations and assumptions

Read on 2026-12-30 in the documents of the two editors that use the format:

- Requests stand one after another in a `.http` or `.rest` file, with a line of three or more `#`
  between them. Each has a line with the method and the address, then headers, an empty
  line and the body. The method can be left out, and is GET then. The address can go on in the next lines
  with `?` and `&`.
- `@name = value` stands before the first line of any request and holds for the whole file, also for the requests above it. `{{name}}` is
  replaced by it. A value can use other names. `\` keeps the letter after it.
- A comment before the request, `# @name login`, gives it a name. JetBrains also takes the words after `###`.
- `< ./file` as a body means the bytes of that file. JetBrains runs scripts between
  `{%` and `%}`.
- `{{$guid}}`, `{{$dotenv KEY}}`, `{{login.response.body.token}}` and the names of an
  environment file get their value at the moment of sending.

Read in the code:

- `localPages.request` asks one port of this computer, for a person who may open a terminal in the
  project. It never asks the gateway's own ports, waits 5 seconds for a connection and
  25 for the answer, sends 32 KiB, and reads 4 MiB. It sets `Host` by itself, and leaves out the headers
  of one connection. A redirect is told, not followed. It says whether the request may have arrived.
- It speaks plain HTTP, not HTTPS.
- A message of the gateway holds 55 KB.
- `localPages.request` tries 127.0.0.1 first and `::1` only when nothing answers there. An answer that is
  longer than one message keeps one of eight places until all of it was read.
- `curl -H @file` reads headers from a file, `-d @file` a body, and braces in an address are a
  pattern for curl unless `-g` is given. It shortens `/a/../b`, adds a content type to a body, leaves out an empty header,
  and reads options from a file of the person's.
- `new URL()` shortens `/%2e%2e/x` to `/x`.
- `JSON.parse` changes a number with more than 16 digits, and drops the first of two equal names.
- 1 MiB of nothing but `[` would be some hundred billion letters when it is indented.

## Decisions

- **The requests are the project's own files, and nobody keeps another copy.** An agent writes one with
  the tools it has, Git shares it, and other editors open it. Rejected: a store in Nessa,
  which would be a second truth beside the code, and reading the routes out of the
  code, which is a guess for each framework.
- **The reader has two questions: which requests there are, and the text of one.** The list holds at most 500, in
  48 KiB, each with its method, the first 200 letters of its address, its name, file and a mark made from its whole
  text. The text of one has at most 40 KiB. A larger one is listed, and says that it is too large to show. Rejected: all
  texts in one answer, where a project with fifty requests would lose the last ones.
- **A request is known by its file and its name, and among several of that name by its text.** Without a name it is
  the method and the address as written. Several of one name are told apart by their whole text, and equal ones by their
  order. So when one more of the same name comes, or one of them is changed, it counts as another request: a draft or an answer
  never moves to a request it wasn't made for.
- **The reader runs as the one for databases does**, through Shepherd, with nothing but the
  question in its environment. What the two share gets a crate of its own: `nessa-gateway-readers` runs a program for
  a question about a chat's folder, and `nessa-folder-reader` is what such a program needs: it ends itself, and looks through a folder within a limit, without
  following links, past the folders of packages and builds and past [Nessa's own data](project-databases.md#decisions), and opens a file with
  `open_in_folder`. The databases move onto both, and keep their record, their numbers and their 15
  seconds. Each kind has five places of its own and its own time. This one has 5 seconds, and ends itself after them too.
- **It looks four folders deep**, because these files often stand in `services/api/http`.
- **The reader fills in `@name` values and nothing else.** What gets its value only when it is sent stays in the
  text as `{{…}}`. The page doesn't send a request with one in its address or headers: it names it, and the person types a value
  there. In a body it is sent as it stands, and that is said: templates have braces too. No key
  is read from an `.env` file: that would put it in the window. Scripts never run.
- **Nothing new sends anything.** The window asks `localPages.request` in the chat's own project, so its rules hold here
  too. Whether an address is on this computer is decided by `isLoopback`, which the browser has. Any other is listed, and "on another computer" is
  said in place of sending. So is HTTPS. `localhost`, `127.0.0.1` and `[::1]` all mean this computer, and the page writes
  `localhost` for them.
- **The window decides what is sent from the text it shows**, in one function without I/O. It takes the path from the text and only
  writes letters as codes that can't stand in a path. The limits come from the contract. The gateway checks all of it again.
- **The file is not to be trusted: anybody can write one.** Beside Send stands what will happen, as method, port and path.
  An address with a user part, or with a letter that is not seen or turns the text around, is not sent. Nessa
  sets or leaves out some headers itself, such as `Host`, `Accept-Encoding`, `Content-Length` and those of one connection. The
  gateway knows which, so it names those of this request with the answer, and the page shows them there.
- **The open request never changes by itself.** Opening one takes its text as it is then. When the file changes, the page
  says so, and "Use the file’s" takes the new one. So a press sends what was read, also when an
  agent writes at that moment.
- **What the person changes is a draft in the window.** The file is not written. Each request has its own draft and its own
  last answer, kept while the page is open, so going to another request loses nothing.
- **An answer keeps the text it was sent with.** When the request reads differently by now, the page says that it changed since.
- **One request waits for one answer.** While it does, it can't be sent again. Another request can.
- **It says when a request may have arrived.** After a broken connection or a late answer the page says so,
  and never sends by itself again.
- **JSON is laid out by its own letters**, not read and written again, so a long number and a
  double name stay as they came. Deeper than 100, or longer than 2 MiB when laid out, it is shown as it came.
- **The window reads the whole answer, so its place is free again, and shows the first 1 MiB.** It says how much came, and
  "more than 4 MB" when the gateway cut it. What is no text is told by its kind and size. HTML is shown as text and
  never drawn. A stream of events is said to be one. The time is from Send to the first part of the answer, as the window sees it.
- **Finding is done when a chat is opened, when the page is opened, when a turn of its agent ends, and when a kept
  service begins or stops to answer.** One look at a time, and one that is asked for meanwhile comes after it. The databases' finder is made
  general for this, and both use it.
- **The button is there when a file has a request, or a kept service of the chat answers on its port.** The second is
  for a project without a file: the page starts with a new request to that port. The services feature tells which ports
  answer. With services switched off, only files count.
- **"Copy as cURL" copies the request as it reads**, with the options that keep curl from changing it. So it is also there for
  a request to another computer or with a `{{…}}` in a header or the body, but not with one in its address. curl adds its own `User-Agent` and `Accept`, and the options file of the person still applies, on purpose: it may name a proxy they need. With a control letter in it, other than line breaks and tabs in the body, there is no copy: pasted in a terminal it could run.
- **Agents are told in the description of the tool that starts a service.** That is the moment there is something to try. No tool is added: files are
  enough.

## Where a chat can be

| The chat is | The page | Send |
|---|---|---|
| here, in the main window | yes | yes |
| here, in a copy of its own | yes, with the files of that copy | yes |
| here, in no project | yes, for the folder it works in | yes, by the default project |
| moving, or being deleted | what is read is shown, a new look is refused | yes: the project decides, not the chat |
| on another machine, or in a sandbox | no button | |
| of another gateway of this window, a team's, or shared by somebody else | no button | |
| in the panel, or read on a phone | no button | |
| on Windows, or in Simple mode | no button | |

## State and order

One request on the page:

```mermaid
stateDiagram-v2
    [*] --> ReadingIt: opened
    ReadingIt --> CannotRead: gone, too large, or no answer
    CannotRead --> ReadingIt: Try again
    ReadingIt --> AsItWasRead
    AsItWasRead --> Changed: typed
    Changed --> AsItWasRead: typed back
    AsItWasRead --> ReadingIt: use the file’s
    Changed --> ReadingIt: use the file’s
    AsItWasRead --> Sending: Send
    Changed --> Sending: Send
    Sending --> Answered: status, headers, body
    Sending --> NotAnswered: refused, with why and whether it may have arrived
    Answered --> Sending: Send
    NotAnswered --> Sending: Send
```

What is typed and what is answered are two facts: typing goes on while a request is sent.

| Order | Result |
|---|---|
| Another request is picked before the first one answered | The answer is kept with the first one, and shown when it is picked again |
| Send is pressed twice | Sent once |
| The request is changed after it was sent | The answer stays, and says that the request changed since |
| The file changes a request that is not open, was not typed in and has no answer | It is read again when it is opened |
| The file changes any other | Its text stays, and "The file has changed" stands beside it with "Use the file’s" |
| "Use the file’s" can't be read | What was there stays |
| The request is gone from the file | It goes from the list, unless it is open, was typed in, or is being sent: then it stays, marked |
| One is added above, or two change places | Drafts and answers stay with theirs |
| Looking is asked while one looks | The one after it counts, and the older answer is dropped by the page |
| The list has no room for a request that was opened | It stays with its answer, and the page says that only some requests are listed. "Use the file’s" still reads it |
| The files can't be read, but a service answers | A new request to its port is open, and the page says that it can't look for the project's |
| The open request could not be read, and a look finds it changed | It is read again |
| Looking fails | The list stays as it was, and the page says so |
| The page is closed while a request is sent | It may still arrive. Its answer is dropped |
| The server stops during the answer | "It broke off, and may have arrived" |
| The reader takes longer than 5 seconds | It is ended, and the page says that it got no answer |

## Requirements

- **APITEST-001**: The core reads a file as the editors do: separators, names, a method left out, an address over several lines, a path with a `Host` header, headers, comments, a body, a body from a file, and file values, also inside each other. A value that leads to itself or to nothing stays as it is written. Any text gives an answer, in time linear in the text and what it makes, and never more than its limit.
  Required scenarios: requests-of-a-file, names, method-left-out, address-over-lines, path-and-host, headers-and-comments, body-from-a-file, scripts-left-out, file-values, value-in-a-circle, value-that-explodes, any-text
- **APITEST-002**: Finding gives the requests of the `.http` and `.rest` files of a folder and four folders below it, in a steady order, and the text of one is that of the request with its name, never of another. A file that is too large, can't be read or is no text is left out, a link is not followed, and the rest is not lost for it. More than the limit is cut between two requests and said.
  Required scenarios: files-in-folders, bad-files-left-out, link-left-out, too-many-requests, large-request, too-many-names, one-of-the-same-name, gone
- **APITEST-003**: A reader that is late, crashes, floods or prints nonsense is ended, that one look is refused, and the next one works. The database reader keeps its rules on the shared code.
  Required scenarios: late, crash, flood, nonsense, too-many-at-once, ends-by-itself
- **APITEST-004**: A person reaches the requests of chats in projects whose terminals they may open. An agent has its own files. A chat elsewhere, a visitor and a plugin reach none.
  Required scenarios: person-in-a-project, visitor-refused, plugin-refused, elsewhere-refused
- **APITEST-005**: Only an address on this computer over plain HTTP is sent, to the port, path, method and body that the page shows, and with its headers but those that the answer names as Nessa's. An address or header with `{{…}}` in it, a broken address, method or header, a hidden letter, a user part, a body that is in a file, or more than the contract or one message takes is not sent, and the page says what to change.
  Required scenarios: sent-as-shown, spellings-of-this-computer, elsewhere, https, left-to-fill-in, broken-header, disguised-target, body-in-a-file, too-large
- **APITEST-006**: However picking, typing, sending, answers and new looks fall together, an answer stands with the request it was asked for and knows the text it was sent with, a press sends once and the text that was on the screen, an open request never changes by itself, nothing typed is lost to an answer or a look, and the page can always go on. Explored in full on the page's own state.
  Required scenarios: every-order, controls-that-break-it
- **APITEST-007**: An answer is shown as it came: JSON laid out without changing a letter outside its spaces, other text as text, anything else by kind and size, with its status, time, size and headers, and what was left out is said. A request with no answer says why, and whether it may have arrived. A large answer leaves no place taken.
  Required scenarios: json-as-it-came, deep-json, not-text, cut, all-of-it-read, stream-of-events, no-body, refusals, may-have-arrived
- **APITEST-008**: "Copy as cURL" gives a command that sends the method, address, headers and body on the page, through a real shell and curl, whatever letters are in it, and there is none with a control letter in it.
  Required scenarios: same-request, letters-of-the-shell, no-copy-with-control-letters
- **APITEST-009**: The page has a state for finding, none, a failed look, a request being read, one that can't be shown, one to send, sending, each kind of answer and a changed file. The list, the fields, Send and the parts of the answer work with the keyboard, and each method and kind of status has its color and its word. Its button is there when the chat's folder has a request or a service of the chat answers, also when that began during the chat, and not in Simple mode.
  Required scenarios: each-state, by-keyboard, made-during-the-chat, service-that-answers, not-in-simple, only-own-chats-here
- **APITEST-010** [eval]: An agent starts a server and writes a file with requests. The person opens API beside the chat, sends one and sees its answer, changes another, sends it, and sees that the server got the change.
  Required scenarios: written-sent-changed

## Who owns what

| Fact | Owner |
|---|---|
| What requests a project has | its own `.http` files. Nobody keeps a copy |
| What a file's text means | `nessa-apis-core`, without I/O |
| How much a question and an answer can hold | `nessa-apis-talk`. A test holds the contract to it |
| Whether a person may look | the chats' `terminal_place`, with Cedar |
| Whether a request may be sent, and where it goes | `nessa-local-pages` and the project's terminals, as before |
| How much can be sent, and with which methods | the contract of `localPages.request`, read by the window |
| Whether an address is on this computer, in the window | `isLoopback` of the browser |
| Which ports of a chat's services answer | `src/desktop/services` |
| The running reader and its end | Shepherd, through `nessa-gateway-readers` |
| Whether a chat has requests | `src/desktop/requests/application`, for the button and the page |
| What the page shows, was typed and is waiting for | `src/desktop/requests/model` |

## Adversarial review

An independent review of the first plan tried its claims and found 12 problems. The ones that changed it
most: the text could change between reading it and pressing Send, a request had no name that lasts, so a draft could move to
another one, eight large answers would have blocked the next request for half a minute, fifty requests did not fit in one answer,
and curl changes what it is given.

## Plan

- [x] `state` The page's state with its full exploration.
- [x] `rules` The core: reading a file.
- [x] `reader` The reader, and the two shared crates with the databases on them.
- [x] `call` The gateway's calls, their rights and limits, and the words that say `localPages.request` is only for a phone.
- [x] `page` The page beside the chat, held against the mock.
- [x] `story` The evaluation story, and what agents are told.

Later steps, each with a page of its own:

- `save` Writing a changed request back to its file.
- `checks` Keeping an answer to compare with, for people and agents.
- `signins` Values from the person's [named keys](named-secrets.md), filled in where the window doesn't see them.
- `elsewhere` Addresses on other computers, with a question before one that changes something there.
- `import` Requests from Postman and from a cURL command.

Finding is linear in the names it looks at and the text it reads. The page is linear in what it shows.
