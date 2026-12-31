# The desktop app and its gateway use the same data

## User intent

`NESSA_INSTANCE=main just dev` starts a gateway and a window. The window finds
that gateway, not the record an older run left behind. Before this, the gateway
followed the environment and the app followed `service.instance` in its settings
file, so the window said "Couldn't read your folders" and nothing was logged.

A gateway home is a data root and an optional instance. With the stage it names
the folder that holds the gateway's credentials, chats, logs and published
address.

## Requirements

- **GWHOME-001**: A development build registers no gateway, so it uses the home its run names: `NESSA_DATA_DIR` and `NESSA_INSTANCE`, the same variables the gateway reads, with the same defaults when unset. The settings file's `service.dataRoot` and `service.instance` are not used. When they name another home, the app logs both homes and carries on with the run's.
  Checked by the `spec_gwhome_001_*` tests in `src-tauri/src/local_data.rs`.
- **GWHOME-002**: A packaged build registers the gateway itself, so it uses the home in the settings file and hands that home to the gateway. Its own environment does not change it.
  Checked by `spec_gwhome_002_an_app_that_registers_its_gateway_keeps_the_settings`.
- **GWHOME-003**: When the published address is refused, `host.log` gets the reason and the folder the address was read from. The window asks again and again, so the same reason is written once until the answer changes.
  Checked by `spec_gwhome_003_a_refused_endpoint_is_logged_once_with_its_reason_until_the_answer_changes`.
- **GWHOME-004**: Launchers of installed apps belong to one gateway: Nessa removes those its gateway does not list. A development run with a home of its own keeps them in a folder of its own, so switching `NESSA_INSTANCE` removes nothing from the other. The default home and packaged builds keep the folder they had.
  Checked by `spec_gwhome_004_*` in `src-tauri/src/local_data.rs` and `src-tauri/src/app_launchers.rs`.
- **GWHOME-005**: In a development build Nessa's hello to its panel names the gateway home. A panel that uses another one leaves, and Nessa starts a new panel. A packaged build names none, so there the version and the build decide.
  Checked by the `spec_gwhome_005_*` tests in `src-tauri/tests/app_link/app_link.rs` and `src-tauri/src/roles/link_tests.rs`.

## Tradeoffs

- Refusing to start when the two differ was the alternative. The run's value is always the one its gateway uses, so using it connects instead of stopping.
- A development window opened alone (`just app`) needs the same variables as the gateway it should find.
- The vault still falls back to the stage's port, not `NESSA_PORT`, when no address was published. That is older than this feature and not changed here.
