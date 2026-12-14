# Feature: Devices lists connected devices

## User intent

Places › Devices lists the devices the person has connected, not every cloud Nessa could connect to. A cloud that is not connected is reached from Add device › Cloud, which offers every cloud (Saurav, 2026-12-14: "remove boat and agent 37 from the list … would be nice to see just our connected devices there; users can always go to add device and they can see that option there").

Sources:

- [Devices dashboard state](../../../docs/state/services/desktop/workspace/devices-dashboard.md)

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| DEVICELIST-001 | The Devices list shows a cloud tile only while that cloud's last read says connected; a cloud that is disconnected, locked or cannot be read has no tile, and Add device › Cloud still offers every cloud. A cloud that connects shows its tile on the list's next read. | `spec-test: verification/eval/desktop/stories/devices-connected-only.ts`, `src/desktop/devices/model/devices.test.ts`, `src/desktop/devices/ui/devices-view.test.tsx` |

Locked is not listed: the gateway answers locked whenever the vault is locked or not set up, before it can read whether anything is saved, so a locked answer says nothing about the person's clouds. The cloud's page, reached from Add device › Cloud, shows Locked and Unlock. A cloud whose read fails has no tile until a later read says connected; the hub's unreachable notice already says the gateway isn't answering.

## Scenarios

- `devices-lists-only-connected-clouds-and-offers-the-rest-in-add-device` (`DEVICELIST-001`): open Places › Devices with Boat and Agent37 both disconnected, verify no `[data-devices-cloud-id]` tile once Agent37 has answered, open Add device › Cloud and verify Boat and Agent37 are offered, have the gateway answer Boat connected, go back twice to the list and verify the Boat tile shows `connected` and is the only cloud tile.

## State

The list's reads are unchanged; the tile is a pure function of each cloud's last read state (`cloudListed` in `src/desktop/devices/model/devices.ts`), checked over every state by `devices.test.ts`. No new state, event or transition.
