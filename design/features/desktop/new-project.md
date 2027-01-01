# The New project dialog

## User intent

"can we simplfy this dialog box here" (Saurav, 2027-01-01, about New project with its labels, resource box, issues list and folder row).

## Observations and assumptions

- Only the name is needed. Everything else has a good first answer.
- A link pasted into the instructions reaches the agents the same way the separate link field did: that field wrote it into the instructions.
- Until GitHub is connected, the list of places for tasks holds one entry, so there is nothing to pick. Project settings still has it.

## Requirements

- **NEWPROJ-001**: New project shows a name, instructions, and one row of menus: Add (files or folders), where its agents work, and where its tasks are kept. The tasks menu shows only when GitHub lists a repository or one is already chosen; without GitHub the project keeps its tasks in Nessa. When the repositories could not be read, the menu says so.
  Required scenarios: tasks-with-repositories, tasks-without-github, tasks-unread
- **NEWPROJ-002**: A project made from the dialog works in the folder picked in its menu. Picking in a menu with Command or Control and Return does not make the project, and the row of menus fits the dialog.
  Required scenarios: made-in-a-chosen-folder, made-in-a-chosen-folder-in-webkit

Choosing the folder is [APPPICK-009](app-pickers.md). Making a project from the dialog end to end is THREAD-008.

## Plan

- [x] `unit` `src/desktop/workspace/ui/channel-creation/new-project-dialog.test.tsx`
- [x] `eval` Stories `verification/eval/desktop/stories/new-project.ts` (Chromium) and `new-project-webkit.ts` (WebKit).

## Verification

- `src/desktop/workspace/ui/channel-creation/new-project-dialog.test.tsx`
- `verification/eval/turns/stories/thread-channel-made-from-sidebar.ts`
- `verification/eval/desktop/stories/new-project.ts`
- `verification/eval/desktop/stories/new-project-webkit.ts`
