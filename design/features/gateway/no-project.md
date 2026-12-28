# Feature: Work that is in no project

## User intent

Saurav, 2026-12-25: "we had that idea of having, default conversations
project, which now that we have [Recents], I don't think we need that", "i also
want to be able to create local one off issues that needs no projects", and
"only thing i wanted here was to get rid of that conversations as a default
project".

Work is in a project somebody made, or in none. A chat in no project is
found under New tab, Chats, and in Recents while it is open; a task in no project is under Tasks. "No project" is not a project of
its own, so nothing lists it as one and it has no settings.

## Observations and assumptions

- The gateway never stored a project for this: a chat in it has no `projectId`,
  and a task keeps the value `default`. That value stays, and means "in no
  project" ([channels](../../../docs/design/channels.md)).
- A chat in no project works in the gateway's own workspace, on the computer the
  gateway runs on. It has no home to change.
- The lead chat a person had in Conversations keeps its messages and is
  listed with the other chats. Its agent keeps the instructions it was started
  with, as every chat does, so it still speaks as a lead.
- Two choices still take `default`: where its tasks come from
  (`issues.setSource`) and the decision helper's rules. The window offers the
  rules on the Decisions page once a chat or task in no project has asked
  something, and offers no task source.
- The window's layouts without Recents (Three columns, Chats in sidebar) reach
  these chats through one row named "No project". It has no settings.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| NOPROJECT-001 | `projects.list` lists only projects somebody made. | `spec_sessarea_060_only_made_projects_are_listed_and_files_are_not_told` in `crates/nessa-gateway-sessions/src/projects/answers_tests.rs` |
| NOPROJECT-002 | "No project" has no settings, coordinator, picture, folder copy or home: asking to set one is refused and nothing is stored. | `spec_noproject_002_no_project_has_no_settings_and_is_not_listed` in `crates/nessa-conversation/tests/conversation/channels/home_and_sharing.rs`, `no_project_has_no_settings` in `crates/nessa-gateway-sessions/src/contract_tests/projects.rs` |
| NOPROJECT-003 | The window's sidebar and Projects page in the Issues layout, the Library's project folders and the quick switcher's projects never offer "No project". | `verification/eval/issues/stories/work-in-no-project.ts`, `src/desktop/issues/adapters/store/project-tabs-root.test.ts`, `src/desktop/workspace/model/session-search.test.ts` |
| NOPROJECT-004 | A person with no projects makes a task from Tasks: New task starts on "No project", and the task is made in no project, opens and is listed under Tasks. Its page stays open when the list of projects changes, and a link in it opens as a loose tab. | `verification/eval/issues/stories/work-in-no-project.ts`, `src/desktop/issues/adapters/store/project-tabs-root.test.ts` |
| NOPROJECT-005 | A chat started from Recents is in no project and says so in its record (SPACE-005). | `verification/eval/issues/stories/recents-chat-belongs-to-no-project.ts` |
