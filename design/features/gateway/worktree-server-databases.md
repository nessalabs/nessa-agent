# Feature: A Postgres database of its own for a chat's worktree

## User intent

The third part of [database copies](worktree-databases.md). Saurav, 2026-12-31: "Yes let's do the
conflicts first", to building conflicts, then database copies, then clearing up. What was promised: each
worktree gets a quick copy, nothing falls back to the person's own database, and a database that isn't on
this computer stays shared, with a warning. Issue: [#3432](https://github.com/nessalabs/nessa-agent/issues/3432).

## Observations and assumptions

- `CREATE DATABASE … TEMPLATE` copies a database inside the server, in seconds. It fails while anybody is
  connected to the source, and a project's own server mostly is.
- `pg_dump` reads one moment of a database while others write. It must not be older than the server. People who run
  Postgres in Docker often have it only in the container.
- A name of a database has at most 63 bytes. A longer one is cut without a word.
- An address holds a password. So neither the record nor the audit may hold the address.

## Requirements

- **SERVERDATA-001**: A new worktree gets a copy of each Postgres database on this computer that an address in the project's ignored `.env` files names, on the same server, before its setup and its agent begin. The copy is one moment of the project's data, also while others are connected and write. It gets its name only when it is whole. The project's database is only read, and nobody's connection to it is ended.
  Model rules: gateway-worktree-server-databases#NoHalfCopy, gateway-worktree-server-databases#CopiedIsThere, gateway-worktree-server-databases#TheirsStays
  Required scenarios: nobody-is-connected, others-are-connected-and-write, in-a-container, one-copy-for-two-addresses, a-half-copy-has-another-name
- **SERVERDATA-002**: Each such address in the `.env` files a worktree gets names the copy instead, also when no copy could be made. Only the name of the database changes in the file. A file where that can't be done is left out, and the agent is told.
  Model rules: gateway-worktree-server-databases#NeverTheirDatabase
  Required scenarios: a-plain-address, a-name-from-a-variable, a-name-in-the-options, a-host-from-a-variable, a-name-that-would-be-too-long, elsewhere-stays, the-rest-of-the-file-stays
- **SERVERDATA-003**: A copy that fails, takes too long or would be too large holds up neither the chat nor the other copies. The agent is told before it works which databases are its own, which have no copy and why, and which are somewhere else and so shared with everybody who uses them.
  Model rules: gateway-worktree-server-databases#SaidWhatIsMissing
  Required scenarios: may-not-make-databases, each-says-why, too-slow, the-server-is-off, shared-is-said
- **SERVERDATA-004**: A copy is dropped when its worktree goes, also when Nessa stopped in between, or the server was off then. Nessa drops or replaces only a database whose name it made up and wrote down before the database was there. When one by that name is there already, it stays, and the copy is missing. A worktree that comes back gets a new copy.
  Model rules: gateway-worktree-server-databases#NothingIsLeftUnlisted, gateway-worktree-server-databases#TheirsStays
  Required scenarios: goes-with-its-worktree, while-something-is-connected, the-server-was-off, nessa-stopped-meanwhile, never-the-projects, a-name-that-is-taken, again-when-a-worktree-comes-back
- **SERVERDATA-005**: Each copy that was made, failed or dropped is on record with the chat, the server's host and port, the names, why it failed and who caused it. No password is on any record, in any log or among a program's arguments.
  Required scenarios: on-record
- **SERVERDATA-006** [eval]: Two chats each change a row of the project's Postgres database, and neither sees the other's change. The project's stays as it was.
  Required scenarios: two-chats-side-by-side

## Decisions

- **The copy's name is the project's name, `_nessa_`, and ten letters made from the worktree's folder.** Added to the end, it works
  for `/${NAME}` too, so nobody has to know what the variable holds. It can be worked out again from the folder, so an
  address and its copy can't drift apart. While it is being made, the name has `_nessa-` instead.
- **The quick way first, then `pg_dump`.** The server copies by itself when nobody is connected. When somebody is,
  `pg_dump` and `psql` do it, from this computer when they are new enough, or from the container that has the port.
  Rejected: ending the person's connections, and one starting copy for all, which gets old and has to be looked after.
- **Written down first, on one list.** Each name is on the list before its database is there, and leaves it after the
  database is gone. A name whose worktree is gone is dropped when Nessa next looks at its copies.
- **The same limits as for files.** 1 GiB for each, 20 of them, and 15 seconds for all together.
- **A new program does it.** It is the one that reads databases, so a server that hangs doesn't hold Nessa.

## Limits

- An address in separate variables, such as `DB_HOST` and `DB_NAME`, isn't found, and neither is one in code. It still names the person's database.
- Roles belong to the whole server and aren't copied. Rights on tables are.
- Only Postgres. MySQL and others stay shared.

- When Nessa stops in the moment between writing a name down and hearing that it was taken, the name stays on the list. The database by that name is then dropped later. It would need the same ten letters by chance.
- A copy is dropped through the address in the project's `.env` file. When that address is gone or names another server, the copy stays there and Nessa tries again each time it looks.
- When a worktree comes back and no new copy can be made, an older copy that couldn't be dropped may still be there.

## Later

- "Set back" for these copies.
- Separate variables.

## Who owns what

| Fact | Owner |
|---|---|
| Which server databases a project names | the reader's search in `nessa-databases` |
| What an address in a `.env` file names | `nessa-databases-core`, without I/O |
| Making, naming and dropping one copy | the reader's program |
| Which names Nessa made up and hasn't dropped | one list in `nessa-away` |
| Which copies a worktree has, and which are missing | the worktree's own record, through `OwnCopies` |
