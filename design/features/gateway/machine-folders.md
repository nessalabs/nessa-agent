# Look through a computer's folders from the window

## User intent

Saurav, 2026-12-26, about the picker for a place: "show it as a modal", "make it
like you know how Finder in Mac is", and "that would work well, like if we are
running this in cloud as well as if we are running it in local".

Issue: [#2951](https://github.com/nessalabs/nessa-agent/issues/2951).

## The pieces

| Piece | What it does alone |
|---|---|
| A computer's folders | One gateway tells its owner what is in a folder of the computer it runs on, finds a name below a folder, and makes a folder |
| [The pickers](../desktop/app-pickers.md) | The window draws them. The computers it can show are the gateways it is connected to |

A path the person picks is a choice and gives nobody access. Whoever uses it later,
such as a new project or a [linked folder](../agents/linked-folders.md), is checked
by its own owner.

## Requirements

- **MACHFOLDER-001**: The owner is told the usual places of the computer: the home folder first, then Desktop, Documents and Downloads where they are.
  Required scenarios: usual-places
- **MACHFOLDER-002**: A folder is listed with its folders and files by name, whatever the case of the letters. Names that begin with a dot, and names that are not text, are left out. A listing that is longer than one answer goes on from the last name given.
  Required scenarios: lists-by-name, hidden-left-out, goes-on
- **MACHFOLDER-003**: A path that is relative, steps back with `..`, is a Windows network or device path, is missing, is a file, or that the computer doesn't let Nessa read is refused, each with its own reason.
  Required scenarios: refused-with-reason
- **MACHFOLDER-004**: A new folder is made only where no other thing has the name. A name that would lead elsewhere is refused. The same request sent again makes nothing more and is told the same folder.
  Required scenarios: makes-one, name-taken, name-refused, repeat-makes-nothing-more
- **MACHFOLDER-005**: A name is looked for below a folder within two seconds and 20,000 names. What was found by then is told, and that there may be more. Hidden folders, folders of installed packages and links are not looked into.
  Required scenarios: finds-below, stops-in-time, crowded-folder
- **MACHFOLDER-006**: Only who may administer the computer is told. The owner's phone asks as the owner. A member and an installed app can't ask, and an agent has no tool for it.
  Required scenarios: only-the-owner

## Decisions

- **Making a folder is not audited.** An empty folder changes nobody's access and
  no data. The refusals and outages are told as for every call.
- The last 256 made folders are remembered by who asked and the request's id, for
  a call whose answer was lost. They are gone when the gateway stops.

## Who owns what

| Fact | Owner |
|---|---|
| Who may look | the gateway's permission `machines.manage`, decided by Cedar |
| What is in a folder | the file system, read when asked, kept nowhere |
| Which names a new folder may have | `FolderName` in `nessa-gateway-machines` |

Listing a folder of n names is O(n log n), since it is sorted before a page is cut.

## Where it is checked

- MACHFOLDER-001 to 005: `crates/nessa-gateway-machines/tests/machine_folders.rs`.
- MACHFOLDER-006: `crates/nessa-gateway/tests/product/areas.rs`.
