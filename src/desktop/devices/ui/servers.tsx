import { useEffect, useRef, useState } from "react"
import { cloudProvider } from "../../clouds/model/clouds"
import {
  GatewayRegistryError,
  canReconnect,
  cloudBoxActions,
  connectedBoxDetail,
  mayCost,
  gatewayStatusLabel,
  type GatewayRegistryPort,
  type GatewaySnapshot,
} from "../../workspace"
import {
  CloudBoxRow,
  OtherMachinesGroup,
  deleteChoice,
  lostMachineChoices,
  notesOf,
  useCloudBoxes,
} from "./cloud-box-rows"
import { isMachine } from "../model/machines"
import { RowActions, type RowChoice } from "../../settings/ui/row-actions"
import { Group, ItemRow } from "../../settings/ui/settings-controls"
import { MachineGlyph } from "./machine-glyph"

function choice(
  id: string,
  icon: RowChoice["icon"],
  label: string,
  run: () => unknown,
): RowChoice {
  return { id, icon, label, run: () => void run() }
}

export function Servers({ registry }: { registry: GatewayRegistryPort }) {
  const [gateways, setGateways] = useState<readonly GatewaySnapshot[]>(() =>
    registry.list(),
  )
  const [rowError, setRowError] = useState<{ of: string; says: string } | null>(null)
  const [pendingIds, setPendingIds] = useState<ReadonlySet<string>>(() => new Set())
  const pendingRef = useRef(new Set<string>())
  const mountedRef = useRef(true)
  const registryGenerationRef = useRef(0)

  const cloudBoxes = useCloudBoxes(registry.cloudBoxes, gateways)

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  useEffect(() => {
    registryGenerationRef.current += 1
    pendingRef.current.clear()
    setRowError(null)
    setPendingIds(new Set())
    setGateways(registry.list())
    return registry.subscribe(setGateways)
  }, [registry])

  const runRowAction = async (
    gatewayId: string,
    action: () => Promise<void>,
    fallbackError: string,
  ) => {
    if (pendingRef.current.has(gatewayId)) return
    const generation = registryGenerationRef.current
    pendingRef.current.add(gatewayId)
    setRowError(null)
    setPendingIds(new Set(pendingRef.current))
    try {
      await action()
    } catch (err) {
      if (!mountedRef.current || registryGenerationRef.current !== generation) return
      if (!(err instanceof GatewayRegistryError && err.reason === "said-on-row"))
        setRowError({
          of: gatewayId,
          says: err instanceof Error ? err.message : fallbackError,
        })
    } finally {
      if (mountedRef.current && registryGenerationRef.current === generation) {
        pendingRef.current.delete(gatewayId)
        setPendingIds(new Set(pendingRef.current))
      }
    }
  }

  const servers = gateways.filter(
    (gateway) => isMachine(gateway) && !gateway.isLocal && !gateway.sshHost,
  )
  const drawnBoxes = new Set(
    servers.flatMap(({ cloudBox }) => (cloudBox ? [cloudBox.boxId] : [])),
  )
  const unconnected = cloudBoxes.items.filter((box) => !drawnBoxes.has(box.boxId))

  return (
    <>
      {servers.length + unconnected.length > 0 ? (
        <Group
          title="Servers and cloud boxes"
          leading
          note={
            cloudBoxes.items.some(mayCost) || servers.some(({ cloudBox }) => cloudBox)
              ? "Machines cost money while they run."
              : undefined
          }
        >
          {servers.map((gateway) => {
            const isPending = pendingIds.has(gateway.gatewayId)
            const cloudBox = gateway.cloudBox
            const wake = registry.wake
            const sleepCloudBox = registry.sleepCloudBox
            const deleteCloudBox = registry.deleteCloudBox
            const box = cloudBoxes.items.find((each) => each.boxId === cloudBox?.boxId)
            const again =
              gateway.status !== "connected" &&
              box !== undefined &&
              cloudBoxActions(box).includes("tryAgain")
            const failure =
              rowError?.of === gateway.gatewayId ? rowError.says : gateway.detail
            const said = connectedBoxDetail(failure, box ? notesOf(box) : [])
            return (
              <ItemRow
                key={gateway.gatewayId}
                data-gateway-row={gateway.gatewayId}
                data-gateway-status={gateway.status}
                data-cloud-box={cloudBox?.boxId}
                data-gateway-url={gateway.url}
                leading={<MachineGlyph icon={cloudBox ? "cloudDevice" : "server"} />}
                label={gateway.label}
                detail={
                  <span aria-live="polite" title={cloudBox ? undefined : gateway.url}>
                    {[
                      cloudBox && cloudProvider(cloudBox.cloud).name,
                      cloudBox && said && gateway.status === "connected"
                        ? undefined
                        : gatewayStatusLabel(gateway.status),
                      said,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                }
                control={
                  <RowActions
                    of={gateway.label}
                    disabled={isPending}
                    choices={[
                      ...(box && again
                        ? [
                            choice("tryAgain", "refresh", "Try again", () =>
                              runRowAction(
                                gateway.gatewayId,
                                () => cloudBoxes.tryAgain(box),
                                "Could not reach the Cloud Box.",
                              ),
                            ),
                          ]
                        : []),
                      ...(cloudBox &&
                      wake &&
                      !again &&
                      gateway.status !== "connected" &&
                      gateway.status !== "waking" &&
                      gateway.status !== "auth-refused"
                        ? [
                            choice("wake", "resume", "Wake", () =>
                              runRowAction(
                                gateway.gatewayId,
                                () => wake(gateway.gatewayId),
                                "Could not wake Cloud Box.",
                              ),
                            ),
                          ]
                        : []),
                      ...(cloudBox && sleepCloudBox && gateway.status === "connected"
                        ? [
                            choice("sleep", "pause", "Sleep", () =>
                              runRowAction(
                                gateway.gatewayId,
                                () => sleepCloudBox(gateway.gatewayId),
                                "Could not sleep Cloud Box.",
                              ),
                            ),
                          ]
                        : []),
                      ...(!cloudBox && canReconnect(gateway)
                        ? [
                            choice("reconnect", "refresh", "Reconnect", () =>
                              registry.reconnect(gateway.gatewayId),
                            ),
                          ]
                        : []),
                      ...lostMachineChoices(box),
                      choice("remove", "disconnect", "Remove", () =>
                        runRowAction(
                          gateway.gatewayId,
                          () => registry.remove(gateway.gatewayId),
                          "Could not remove the server.",
                        ),
                      ),
                      ...(cloudBox && deleteCloudBox
                        ? [
                            deleteChoice(
                              gateway.label,
                              box,
                              () =>
                                void runRowAction(
                                  gateway.gatewayId,
                                  () => deleteCloudBox(gateway.gatewayId),
                                  "Could not delete the box.",
                                ),
                            ),
                          ]
                        : []),
                    ]}
                  />
                }
              />
            )
          })}
          {unconnected.map((box) => (
            <CloudBoxRow key={box.boxId} box={box} act={cloudBoxes.act} />
          ))}
        </Group>
      ) : null}

      <OtherMachinesGroup
        machines={cloudBoxes.otherMachines}
        unread={cloudBoxes.unread}
        notRead={cloudBoxes.notRead}
      />
    </>
  )
}
