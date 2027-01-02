# Looking for updates

## User intent

Issue 3523, finding 31 of the thread audit: Nessa looked for an update once per
launch, so a person who was offline at that moment was never offered one, and a
download that got stuck looked busy for half an hour.

## Requirements

- **UPDATES-001**: Nessa looks for an update when it starts and every six hours after a check that worked. After a failed check it tries again after 1, 5, 30 and then every 120 minutes. The time a computer sleeps counts. Each failure is in the log. A release is offered once; a newer one replaces the offer.
  Check: `cargo test -p nessa-app updates_001`.
- **UPDATES-002**: A check never changes a release that is being installed.
  Check: `cargo test -p nessa-app updates_002`.
- **UPDATES-003**: A check or download that gets no data for a minute is given up, so the page shows the failure and its retry. The whole download still has to end within 30 minutes.
  Check: `cargo test -p nessa-app updates_003` for the limit itself. That the updater is built with it (`PluginReleases` in `src-tauri/src/updater.rs`) is read, not tested, because building it needs a running app.

## Who owns what

| Fact | Owner | Others |
| --- | --- | --- |
| When to look again | `next_check` in `src-tauri/src/updater.rs` | |
| The release on offer | `UpdateState` in `src-tauri/src/updater.rs` | the panel shows a copy (PANELAPP-010) |
