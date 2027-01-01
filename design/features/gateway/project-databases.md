# Feature: Look at a project's database

## User intent

Saurav, 2026-12-30: "add some developer friendly components like database browser and
postman like thing which we only load when users need and we notice it agents can
suggest that for a project build". On finding things: "discovering these should be aysnc
and isolated in its own code and such that nessa runs ok so we are not filling our code
logic with these and if these fail for some reason that processs should just be killed and
not affect our process". On the mocks: "pay attentioni to the alignemnet and UI stuff when
you code".

Somebody who builds with an agent wants to see what is in the database: did the new table
come out right, which rows did that command write. Today they leave Nessa for another
app, or ask the agent and read a table made of dashes. The goal: Nessa notices the
project's database, and the person looks at its tables beside the chat.

This is the third of the project tools, after [services](running-services.md) and
[keys](chat-secrets.md). The [mock](https://claude.ai/artifact/76gRCsh9o7DGnxxBuPkJLf)
shows all of it. Issue: [#3344](https://github.com/nessalabs/nessa-agent/issues/3344).

## The pieces

| Piece | What it does alone |
|---|---|
| The reader | A program that does one thing and ends: finds a folder's databases, lists the tables of one, or reads rows |
| The gateway's calls | Decide who may ask, run the reader, and stop it when it is late |
| The page | Tables, rows, filters, order, and SQL that only reads, beside the chat |
| The agent's tool | Reads the same databases in the agent's own chat |

## Observations and assumptions

Tried on 2026-12-30 with Postgres 16, as its superuser:

- In `BEGIN READ ONLY`, a query inside `SELECT * FROM (…) AS r LIMIT n` can't write to a
  table in its own transaction, also not through a function, a `WITH … DELETE`, `nextval` or
  a large object, and can't make the transaction writable.
- What still goes through is a function that acts outside its transaction: `dblink_exec`
  wrote a row on a connection of its own, and `lo_export` wrote a file. The rights of the
  user in the address decide those.
- A text that closes the bracket and goes on with `; commit; insert …` writes when it is sent by the
  simple protocol. Preparing the same text is refused: it is more than one command.
- With `standard_conforming_strings` off, which a database or role can choose, a backslash in
  a value ends its quotes too early.
- A query goes on after its client was killed. With `client_connection_check_interval` it
  ended within a second and a half. Without it, it still ran.
- Parts of a result that is ordered by a column with few values overlap, though nobody writes.

Tried with SQLite 3.55:

- A file opened for reading can still be asked to `ATTACH` or `VACUUM INTO` another one. An
  authorizer refuses both.
- Reading a database in WAL mode leaves a `-wal` and a `-shm` file next to it.
- After a program died while it wrote, the file can't be opened for reading only.
- It has no time limit of its own, and an unfinished read can hold up a write.
- A name in double quotes that is no column is taken as text.

Read in the code and in documents:

- Shepherd runs a program in a group of its own and ends the whole group, also when the
  gateway stops, but not when the gateway is killed. It gives a program no input, so what
  is asked goes in its environment. Output past its limit loses the oldest part.
- `postgres://…@localhost/…?hostaddr=…` goes to the second address. The driver also refuses
  addresses that other tools write, such as `?schema=public`.
- A project says where its database is in `.env` files, by names such as `DATABASE_URL`,
  or has a SQLite file in its folder.
- An address on this computer may be a tunnel to another. Nobody can tell.
- A chat's own copy of the project gets [a copy of its own](worktree-databases.md) of each SQLite
  file that Git ignores, and [one of each Postgres database](worktree-server-databases.md) on this
  computer that its ignored `.env` files name. Any other Postgres it shares with every chat.

## Decisions

- **Each question is a program of its own, run through Shepherd.** It is the `nessa` program
  started with another first word, with an environment of nothing but the question. No connection
  is held between questions. A crash, a flood of output or a database that never answers
  ends that program and nothing else. It also ends itself after 15 seconds, for when the
  gateway was killed. Rejected: a connection kept in the gateway, where a driver's mistake
  is Nessa's; and one long-lived program, which needs its own rules for when it is stuck.
- **All of it stands in crates of its own**: `nessa-databases-core` for what may be asked and
  how it is written as SQL, `nessa-databases-talk` for what the gateway and the reader say to each
  other, `nessa-databases` for the reader, `nessa-gateway-databases` for the calls. The rest of the gateway knows one port.
- **Only databases on this computer.** That is a SQLite file in the chat's folder, or a Postgres
  whose one host is a socket, `localhost` or a loopback number. Another one is listed with
  its host and "on another computer", and can't be opened yet. Nothing is sent to it.
  Rejected for now: reading those too, which needs certificates that many hosts sign
  themselves, and a way to tell production from the rest.
- **The core reads the address itself**, into user, password, host, port and name, and
  leaves out all other options. The reader connects to those and to nothing else. An address
  with an `@` after its server is left out: its password has a sign that should have been written
  as a code, and a part of it would be taken for the name. One that names no database is left out
  too: the server would pick one by the user, which is never told, so two could look like one.
- **The reader finds the address, and no one else gets it.** A database is known by where
  it was found: a file and a name in it, or a SQLite file. The gateway, the window, the
  agent and the record get that, its kind, host, port and name.
- **Every question says which server it is about**, by the kind, host, port and name that
  the page was told. When the `.env` file names another one by now, the answer is "This is another
  database now", and the page opens that one from the start.
- **Only reading.** Postgres in a transaction that only reads, as a query inside
  another. SQLite opened for reading, with an authorizer that allows reading alone.
  Changing a cell is a later step with rules of its own.
- **The exact text is prepared first, and only that text is then run.** Preparing refuses a second
  command, and running it by the simple protocol gives every value as text. The reader
  sets how quotes and letters are read before anything else, for both kinds.
- **What a database's own functions do is said, not prevented.** The page and the tool say
  that SQL runs with the rights of the user in the address. An agent can run the same with a command.
- **The server's message is shown, cut to 500 letters,** without its details, hints and
  context. An error in reaching or signing in to the server is put into Nessa's own words.
- **Rows come 200 at a time.** A table is always ordered by its primary key after what was
  picked, so parts fit together. Without a key, and for typed SQL, there is no "Show more":
  the page says that these are the first 200. No total is shown: counting reads the whole table.
- **An answer fits one message of the gateway, which holds 55 KB.** The reader adds rows until
  48 KiB, and "Show more" goes on from there. A cell is cut at 2,000 letters, and says so. A row that is
  too large by itself has all its cells cut to fit. SQL so long that
  it leaves no room for a row is refused. Rejected: one answer in several messages,
  which the gateway would have to keep between them.
- **The list of tables has names only.** What the columns are comes with the rows, read at the same
  moment. A database with 200 tables would not fit in an answer otherwise.
- **Filters compare what is seen.** "Is" and "contains" go by a cell's text. "More than" and
  "less than" go by the column's kind. In SQLite, where a column declared as text or a number keeps
  its values that way, the declaration decides; in any other column each value is compared as it is kept, and bytes by their first 2,000.
- **The SQL box shows the query, not what Nessa puts around it.** One `;` at the end is taken off.
- **The newest question comes first.** A page has one question at a time and counts them. Asking another
  ends the reader of the one before, and Postgres then ends its query by itself. It also waits at
  most 2 seconds for a lock, so looking doesn't hold up a migration.
- **Finding is done when a chat is opened, and again when a turn of its agent ends,** one
  at a time for each folder. It looks at the `.env` files and SQLite files in the folder and up to three
  folders below it, at most 20,000 names, without following links,
  and says so when it stopped there. The page looks through the same owner as the button, so both know the same. If it is late or fails, the button stays as it was and
  nothing is said. The page looks again when it is opened, and there a failure is said.
- **Nessa's own data is no project's database.** A folder with `auth/secrets.sqlite3` and a
  `conversations` folder is where Nessa keeps its data, or a copy of that, such as a backup made before
  an update. Finding passes over it, and nothing in it is opened when it is asked for by name. It is known by what
  is in it and not by its path, as a copy can have any name. A chat whose folder is inside it, as the one
  for chats in no project is, finds its own databases as ever. Looking for requests goes the
  same way through a folder and passes over it too. This is about what belongs to a project, not a
  guard: an agent that may run commands can still open such a file with one.
  Rejected: looking less deep, which loses databases such as `apps/api/data/dev.db`.
- **The button is worked out in the window**, as the one for keys is and with the same
  question of whose chat it is and where it works. It is not there in Simple mode.
- **An agent's reading goes by the rule that lets it run a command**, which it could use
  for the same. A person needs the right to open a terminal in that project. Visitors, plugins
  and phones have no call for this yet.
- **What was typed is kept.** An error, a late answer or reading again leaves the SQL
  in the box until the person changes it or picks a table.

## Where a chat can be

| The chat is | The page | The agent's tool |
|---|---|---|
| here, in the main window | yes | yes |
| here, in a copy of its own | yes | yes |
| here, in no project | yes, for the folder it works in | yes |
| here, in the panel | no button | yes |
| moving, or being deleted | what is read is shown, a new question is refused | refused |
| on another machine, or in a sandbox | no button | refused, and told why |
| of another gateway of this window | no button | that gateway's own |
| a team's, or shared by somebody else | no button | refused |
| read on a phone | no button | the tool's words |
| on Windows | no button | refused |
| in Simple mode | no button | yes |

## State and order

```mermaid
stateDiagram-v2
    [*] --> Finding
    Finding --> NoneFound: no database
    Finding --> CannotLook: late, or it failed
    CannotLook --> Finding: Try again
    NoneFound --> Finding: Look again, or a turn ended
    Finding --> Opening: the first one here, or the one picked
    Opening --> CannotOpen: refused, with why
    CannotOpen --> Opening: Try again, or another database
    Opening --> Reading: its tables are known
    Opening --> NoTables: it has none
    NoTables --> Opening: read again
    Reading --> Shown: rows
    Reading --> Refused: an error, the rows before stay
    Reading --> Finding: it is not there any more
    Reading --> Opening: it is another database now, or another was picked
    Reading --> Reading: something else is asked before the answer
    Shown --> Reading: another table, filter, order, SQL, more, or again
    Refused --> Reading: another table, filter, order, SQL, or again
    Shown --> Opening: another database
    Refused --> Opening: another database
```

Every question has a number, which goes along with it. Only the answer to the newest one counts,
and the gateway refuses an older one that reaches it while the newest is being answered.

"Try again" asks exactly what was refused, except when the database is another one now or gone:
then it looks for databases again.

| Order | Result |
|---|---|
| Another table is picked before the first one answered | The first reader is ended, and its answer is dropped |
| Another database is picked while rows are read | The rows are dropped, and so are the filter, the order and the SQL |
| "Show more" is pressed, and a filter is set before it answers | The rows of "more" are dropped, never added to the filtered ones |
| "Show more" fails | The rows before stay, and "Show more" can be pressed again |
| The table was dropped in the meantime | The server's message, and the list of tables is read again |
| The `.env` file now names another server | "This is another database now", and nothing of the two is mixed |
| The `.env` file is gone | "Not there any more", and the page looks for databases again |
| The agent makes the first database during the chat | The button is there when its turn ends |
| The window only learns of a turn when it is over | The button is there all the same: a later time of the chat's last change counts as an ended turn |
| "Show more", a filter or SQL is refused, and "Try again" is pressed | The same is asked again |
| A second change is made before the first one answered | Both hold |
| Finding answers after a newer finding was asked | Dropped |
| A read takes longer than 10 seconds | Postgres or the reader ends it, and the page says that it took too long |
| The reader takes longer than 15 seconds | It is ended, and the page says that it got no answer |
| Five readers run already | One more is refused as busy, at once |
| The window closes while a reader runs | It ends within its 15 seconds and changes nothing |
| The gateway stops while a reader runs | Shepherd ends it |
| The gateway is killed while a reader runs | The reader ends itself within 15 seconds |

## Requirements

- **DATABASE-001**: Finding gives the databases of a folder from the Postgres addresses in its `.env` files and from its SQLite files, in a steady order and each once, with those on another computer marked. A file that is too large, can't be read or leads out of the folder is left out, and none of the rest is lost for it.
  Required scenarios: env-files, sqlite-files, options-left-out, elsewhere-marked, bad-files-left-out, link-out-of-the-folder, too-many-names
- **DATABASE-002**: No question changes a table in its own transaction: not a statement that writes, one behind a `;` or a closed bracket, a function that writes, or one that tries to make the transaction writable, in Postgres and in SQLite. SQLite opens no file but the one asked for and those it keeps beside it.
  Required scenarios: postgres-writes, sqlite-writes, second-command, closed-bracket, writable-again, other-file
- **DATABASE-003** [property]: For any names and values, the SQL written for a table, its filters and its order is one statement that names that table and compares with those values. A name or a value never ends its quotes, given that a backslash is an ordinary letter, which the reader sees to.
- **DATABASE-004**: An answer has at most 200 rows and 48 KiB, says whether there are more, and marks each cell that was cut and each that is null. "Show more" goes on where the answer ended, with no row twice while nobody writes. A reader that is late, crashes, floods or prints nonsense is ended, that one question is refused, and the next one works. A newer question of a page ends the older one.
  Required scenarios: equal-values-in-parts, wide-rows, one-row-too-large, sql-that-leaves-no-room, too-many-tables, cut-and-null, too-slow, crash, flood, nonsense, ends-by-itself, newer-ends-older, too-many-at-once, older-that-comes-late, much-work-in-few-steps
- **DATABASE-005**: A person reaches the databases of chats in projects whose terminals they may open, and an agent those of its own chat. Only one on this computer is read, decided from the very address that is connected to. A chat elsewhere, a visitor and a plugin reach none.
  Required scenarios: person-in-a-project, agent-in-its-chat, another-chat-refused, visitor-refused, plugin-refused, elsewhere-refused, two-hosts-refused, hostaddr-left-out, another-database-now
- **DATABASE-006**: Nessa puts no user or password in an answer, an error of its own, a record or a log. What a database returns goes to who asked, and to no record or log. Each reading of tables or rows is recorded before it is done and as it ended, and a refusal too: who, which chat, which database, and the table or that it was SQL. Without the record nothing is read.
  Required scenarios: nothing-secret-said, on-record, refusal-on-record, no-record-no-read
- **DATABASE-007**: Filters find the rows whose cells show what was asked for, for text, numbers, dates, true and false, JSON and null, in Postgres and in SQLite. A column that is not there is an error, never a text.
  Required scenarios: postgres-kinds, sqlite-kinds, missing-column
- **DATABASE-008**: However picking, filtering, "Show more", errors and late answers fall together, the rows shown are those of the database, table, filter and order the page says, parts are added only to the question they belong to, what was typed is not lost to an answer, and the page can always go on. Explored in full on the page's own state.
  Required scenarios: every-order, controls-that-break-it
- **DATABASE-009**: The page has a state for finding, none, one that can't be opened, one on another computer, no tables, no rows, rows, more rows, an error in the SQL and a cut cell. Tables, order, filters, links to other rows, columns and SQL work with the keyboard. Its button is there when the chat's folder has a database, also one made during the chat, and not in Simple mode.
  Required scenarios: each-state, by-keyboard, made-during-the-chat, not-in-simple, only-own-chats-here
- **DATABASE-010** [eval]: An agent makes a table and fills it, and reads it back with its tool. The person opens Database beside the chat, sees those rows, filters them, and is refused when their SQL would delete them.
  Required scenarios: made-seen-filtered-refused
- **DATABASE-011**: A folder that holds Nessa's own data, or a copy of it, gives no databases, at whatever depth and under whatever name, and none in it is read when it is asked for by name. A folder that only has an `auth` or a `conversations` folder is not taken for one, and a chat that works in a folder inside Nessa's data still finds its own.
  Required scenarios: nessas-own-data

## Who owns what

| Fact | Owner |
|---|---|
| Where a project's databases are | the project's own files. Nobody keeps a copy |
| Which folder holds Nessa's own data | `is_among_nessas_own` in `nessa-folder-reader`. A test in `nessa-server` holds it to where a fresh gateway puts its files |
| What may be asked, and how it is written as SQL | `nessa-databases-core`, without I/O |
| The address, and whether it is on this computer | the reader, at the moment it is used |
| That nothing is written | the transaction in Postgres, the file's mode and the authorizer in SQLite |
| Whether a person may ask | the chats' `terminal_place`, with Cedar |
| Whether an agent may ask | the chat's tool admission, as for a command |
| The running program and its end | Shepherd |
| Whether a chat has a database | `src/desktop/databases/application/found-databases.ts`, for the button and the page |
| What the page shows, and which question is newest | `src/desktop/databases/model` |
| How large a question and an answer can be | `nessa-databases-talk`. A test holds the contract to it |

## Plan

- [x] `state` The page's state with its full exploration.
- [x] `rules` The core: addresses, and what is asked as SQL.
- [x] `reader` Finding, tables and rows, for SQLite and Postgres, against real ones.
- [x] `calls` The gateway's calls, the agent's tool, rights, limits and the record.
- [x] `page` The page beside the chat, held against the mock.
- [x] `story` The evaluation story.

Later steps, each with a page of its own:

- `change` Changing cells, saved together and undone, and an agent that asks before it changes rows.
- `copy` A copy of the database for each chat's own worktree.
- `keys` A database whose address is one of the person's [named keys](named-secrets.md).
- `elsewhere` Databases on other computers, for people only.
- `more` MySQL, and a database inside a container that has no open port.

Finding is linear in the names it looks at. Reading is linear in the rows it returns; what
the database does for them is its own.

## Adversarial review

An independent review of the first plan tried its claims and found 15 problems. The ones that
changed it most: typed SQL could write by the simple protocol, an address on `localhost` could
lead to another computer, parts of an ordered table overlapped, "Show more" could mix two servers, the
button would not come for a database made during the chat, and a killed reader left its
query running. Databases on other computers left the first version with it.
