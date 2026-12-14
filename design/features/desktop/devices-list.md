# Feature: Devices lists connected devices

## User intent

Places › Devices lists the devices the person has connected, not every cloud Nessa could connect to. A cloud that is not connected is reached from Add device › Cloud, which offers every cloud (Saurav, 2026-12-14: "remove boat and agent 37 from the list … would be nice to see just our connected devices there; users can always go to add device and they can see that option there").

Sources:

- [Devices dashboard state](../../../docs/state/services/desktop/workspace/devices-dashboard.md)

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| DEVICELIST-001 | The Devices list shows a cloud tile only while that cloud's connection is saved (connected or locked); a cloud that is disconnected or cannot be read has no tile, and Add device › Cloud still offers every cloud. A cloud that connects shows its tile on the list's next read. | `spec-test: verification/eval/desktop/stories/devices-connected-only.ts`, `src/desktop/devices/model/devices.test.ts`, `src/desktop/devices/ui/devices-view.test.tsx` |

Locked stays listed: the connection is saved and the tile's page is where it is unlocked.

## Scenarios

- `devices-lists-only-connected-clouds-and-offers-the-rest-in-add-device` (`DEVICELIST-001`): open Places › Devices with Boat and Agent37 both disconnected, verify no `[data-devices-cloud-id]` tile, open Add device › Cloud and verify Boat and Agent37 are offered, connect Boat, go back and verify the Boat tile shows `connected` and is the only cloud tile.

## State

The list's reads are unchanged; the tile is a pure function of each cloud's last read state (`cloudListed` in `src/desktop/devices/model/devices.ts`), checked over every state by `devices.test.ts`. No new state, event or transition.
