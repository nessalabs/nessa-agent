# Feature: A database of its own for a chat's worktree

## User intent

Saurav, 2026-12-30, about the worktree research: "plan and mock for databases". On
2026-12-31, "Yes let's do the conflicts first", to building conflicts, then database copies,
then clearing up. What was promised: each worktree gets a quick copy of the database, and
when no copy can be made, nothing falls back to the person's own database.

Two chats that work side by side each change tables and rows. In one database they break each
other, and the person's own data. This plan covers SQLite files. Postgres comes after it, in a
plan of its own. Issue: [#3426](https://github.com/nessalabs/nessa-agent/issues/3426).

## Observations and assumptions

Tried with SQLite 3.55 and a file of 293 MB, in both journal modes:

- A copy by SQLite's own backup takes half a second. It holds one moment of the file, also
  while another program has a write open that isn't done.
- In one step it holds writers off for that long when the file isn't in WAL mode. In small steps it
  starts again after each write, and may never end.
- A lock that keeps readers out makes it fail as busy.
- Reading a file in WAL mode leaves `-wal` and `-shm` beside it, as any reader does.

Read in the code: a worktree gets the project's ignored `.env` files. An absolute
address in one still opens the project's own file. A SQLite file that Git ignores isn't copied.

## Requirements

- **OWNDATA-001**: A new worktree gets a copy of each SQLite file that Nessa finds in the project and that Git ignores there, at the same place, before its setup and its agent begin. Each copy is one moment of its file, also while another program writes. The project's file is only read. A file Git follows is left to Git, and one that is already in the worktree stays. A kept worktree that comes back gets new copies. The `-wal`, `-shm` and `-journal` files SQLite keeps beside a database that Git ignores are never open changes or a chat's work, unless their name isn't readable text: then they are kept.
  Model rules: gateway-worktree-databases#NoHalfCopy
  Required scenarios: at-the-same-place, one-moment-while-written, into-a-folder-by-another-name, before-the-setup, what-git-follows-stays, again-when-a-worktree-comes-back, a-folder-of-the-project-with-the-same-name-stays, what-sqlite-keeps-beside-a-database-is-nobodys-work, what-sqlite-left-does-not-keep-the-worktree, what-sqlite-left-and-an-agent-staged-is-not-kept-either, a-name-that-is-no-text-is-kept-as-work
- **OWNDATA-002**: An address in the ignored `.env` files a worktree gets, that names a SQLite file in the project's folder, names the same place in the worktree instead. That is so also when there is no copy of that file, so nothing in the worktree opens the project's. Only the path itself changes in the file. A file where that can't be done is left out, and the agent is told. So is a file whose addresses use a variable that Nessa doesn't know all values of, because there are too many, one is too long, or a file that Git follows beside it can't be read whole. The project's own `.env` files stay as they are.
  Model rules: gateway-worktree-databases#NeverTheirDatabase
  Required scenarios: an-absolute-address, an-address-put-together, by-another-name-of-the-folder, others-stay, a-path-the-new-one-ends-in, a-variable-stays-a-variable, a-value-that-is-known-late-is-not-crowded-out, what-can-not-be-written-is-refused, a-file-that-grows-too-large-is-refused, what-can-not-name-the-worktree-is-left-out, what-is-no-readable-env-file-holds-nothing-up, no-value-is-forgotten, what-is-put-together-in-too-many-ways-is-refused, an-ordinary-file-stays, a-value-that-adds-to-itself, work-ends-in-time, a-database-beside-something-unknown-stays-known, an-empty-value-and-one-that-is-not-there, what-the-worktrees-branch-says, a-shared-file-too-large-to-read
- **OWNDATA-003**: A copy that fails, takes too long or would be too large isn't there at all, and holds up neither the other copies nor the chat. The chat's agent is told which databases are its own, and which are missing and why, before it works. That holds too for one an address names in a place where Nessa doesn't look for databases, and for one in another repository inside the project. A worktree that can't get a word on its databases kept isn't used.
  Model rules: gateway-worktree-databases#SaidWhatIsMissing, gateway-worktree-databases#NoFileWithoutAWord
  Required scenarios: in-use, too-large, too-slow, the-others-are-there, a-place-without-a-look, a-left-out-file-is-told-whatever-else-is-not, why-a-search-found-nothing, the-agent-is-told, a-long-list-fits, nothing-after-something, many-chats-wait-for-each-other, nessa-stopped-meanwhile
- **OWNDATA-004**: Each copy that was made or failed is written down with the chat, the file, why it failed and who caused it.
  Required scenarios: on-record
- **OWNDATA-005** [eval]: Two chats each change a row of the project's database, and neither sees the other's change. The project's stays as it was.
  Required scenarios: two-chats-side-by-side
- **OWNDATA-006**: A person can set a chat's own copy back to what the project has at that moment, or try again for one that is missing. It is done whole in one transaction, or the file stays as it was, also when another program has it open. It is refused while a turn of a chat in that worktree works or its setup runs, and for a file that isn't one of the chat's copies, such as one that is linked to the project's own, or has such a link beside it. A try for a missing copy replaces nothing that is there by then. A request that is sent again, when it was done or may have been, is answered and not done again; the last eight for each database are kept. Each try that isn't refused for a working turn is on record with who asked, before anything changes, and with how it ended: done, as it was, or not known.
  Model rules: gateway-set-back-database#NotWhileItWorks, gateway-set-back-database#NeverHalf, gateway-set-back-database#DoneIsDone, gateway-set-back-database#OnceForEachRequest, gateway-set-back-database#NothingLostUnasked
  Required scenarios: while-another-program-has-it-open, as-it-was-when-refused, with-pages-of-another-size, the-projects-data-of-now, a-missing-one-is-tried-again, only-a-copy-of-the-chat, never-the-projects-file, nothing-is-lost-unasked, each-try-is-on-record, asked-again-is-done-once, what-a-stopped-try-left-is-cleared, not-while-a-turn-works, not-while-its-setup-runs, no-setup-starts-meanwhile, each-refusal-has-its-name
- **OWNDATA-007**: The agent is told of each time its data was replaced with the next message a person sends, before it works on that message, also when Nessa stopped in between and nobody can tell whether it was done.
  Model rules: gateway-set-back-database#TheAgentKnows, gateway-set-back-database#WordOfAFile
  Required scenarios: each-time-has-its-own-words, told-when-nobody-can-tell
- **OWNDATA-008**: The Database page says that a database is the chat's own copy and sets it back after the person agreed to lose the chat's changes, each time anew. It lists each database that has no copy, says why, and tries again where that can help. After a refusal it looks again at what is there. A page that waits for a database to be set back asks nothing else until it is answered.
  Required scenarios: what-has-no-copy-is-listed, asked-before-it-goes-back, not-while-the-chat-works, what-has-no-copy, made-by-the-chat-meanwhile, says-when-more-are-missing, every-order
- **OWNDATA-009** [eval]: Two chats change their copies, and one is set back. It has what the project has by then, the other chat's copy and the project's stay, and its agent works on in it.
  Required scenarios: set-back-through-the-gateway

## Decisions

- **What the Database page finds is what is copied.** One search decides what a project's
  databases are. It looks three folders deep now, for projects with several apps in one repository.
- **The program that reads databases makes the copy.** SQLite's code opens a file that
  somebody else wrote, so it runs outside Nessa and is ended when it takes too long.
- **One step, not many.** A writer waits for a moment. The other way a busy database never gets a copy.
- **At most 1 GiB for each file, 20 files, and 15 seconds for all of them.** A chat's first message waits for it.
- **A chat goes on without its copy.** The agent may not need the data, and it can make an empty
  database by the project's own migrations. Rejected: stopping the chat, and using the project's file.
- **A file SQLite keeps beside a database is nobody's work.** People often ignore `*.db` and not
  `*.db-wal`. Taken as work, such a file would stop worktrees from being made, or land beside the
  person's own database, where SQLite could play it back into it.
- **An address is changed in place.** Nessa looks for paths in the text, with variables, `~` and percent codes
  spelled out, and replaces only those letters. Reading a line and writing it anew lost comments and unknown variables.
- **A variable has every value that some `.env` file beside it gives.** Each tool reads those files in its own
  order. So an address that names the project's data with any of the values names the worktree.
- **A search that is cut short never counts as "nothing there".** There is a limit on the values, the ways to put
  them together and the work for one file. A file that reaches one is left out and told. Before, the rest was
  forgotten, and an address could still name the project's data.
- **The address of a server isn't followed.** `postgresql://${USER}:${PASS}@${HOST}/${NAME}` names no file, and with a
  few `.env` files it can be put together in thousands of ways. Followed, it left out ordinary files.
- **A line is used once in a value.** `PATH=$PATH:./bin` adds to what the line before it gives, or another file
  when there is none, never to its own.
- **Only the part that names the project's folder changes.** `${ROOT}/${NAME}.db` keeps `${NAME}`, so a test file that
  sets it still gets its own database. An address that is one variable stays as it is, and the files that set the
  variable change. When Git follows one of those files, it doesn't change, so the address is written out.
- **Setting back asks first.** What the chat did to its copy is lost, and no copy of it is kept. The question says so.
- **What is there is written into, not replaced.** A server the agent started may have the file open. A new file in
  its place would leave that server on the old one, so SQLite's own backup writes into the file in one transaction.
- **What the chat did to its copy isn't kept when the worktree goes.** It is a copy. Migrations are files in Git.

## Limits

- An address in a `.env` file that Git follows, in code or in another file can still name the project's own database.
- A path with a variable that no `.env` file beside it sets, or only a later line, stays as it is. So does one in a comment.
- A path inside the address of a server, such as `postgresql://…?sslcert=/project/a.db`, stays as it is.
- An address put together from quoted pieces, as a shell does it, stays: `DB="$ROOT"/dev.db`.
- An agent that commits by hand can still commit a `-wal` file. It is told not to.
- An `.env` file over 1 MiB is left out, and the agent is told.
- A database outside the project's folder is not copied, and its address stays.
- A program that the agent left running can swap the chat's file for a link to the project's own in the moment between Nessa's check and SQLite opening it. The project can then lose what was written to it since the copy was read, or its database can be damaged.
- A turn that another chat's report begins before the person's next message works on the new data without being told. When eight older notes wait for the agent, this one waits for the message after.
- A set-back that was refused is tried when the same request is sent again. What the agent wrote in a turn between the two goes with it. An app sends a request again only when its connection broke, within a minute.

## Later

- Offering the chat's new tables to the person's own database when the work is added.
- Postgres on this computer.

## Who owns what

| Fact | Owner |
|---|---|
| What databases a project has | the reader's search in `nessa-databases` |
| A copy of one file, at one moment | the reader, by SQLite's own backup |
| Which copies a worktree has, and which are missing | the worktree's own record, through `OwnCopies` in `nessa-away` |
| What an address in a `.env` file names | `nessa-databases-core`, without I/O |
| The time a copy was set back | the worktree's own record, kept before the file changes |
| What an agent is told | its chat's notes, as for setup |

The states are in [A worktree's own databases](../../../docs/state/services/gateway/worktree-databases.md) and
[Setting a worktree's database back](../../../docs/state/services/gateway/set-back-database.md).
