/**
 * Settings › Connections › Gateways (ADR 1417, #1419, #1420).
 *
 * The machines this window reaches, as a list: this computer and any cloud
 * box, with wake, sleep, delete and remove. Nobody makes a box or types an
 * address here: picking Cloud box for a project signs in to Boat and makes
 * the box (project-place.md). Connecting a gateway by address stays as an
 * escape hatch, folded away under Advanced. The SSH hosts are their own
 * list under it (`SshHostsGroup`), shown in Advanced mode.
 */
import {
  createContext,
  useContext,
  useEffect,
  useState,
  type FormEvent,
  type ReactNode,
} from "react"
import {
  gatewayStatusLabel,
  type GatewayRegistryPort,
  type GatewaySnapshot,
  type SshHostsController,
} from "../../workspace"
import { DesktopIcon } from "../../ui/icons"
import { Group, ItemRow, RowAction } from "./settings-controls"
import { MachineGlyph, SshHostsGroup, SshHostsProvider } from "./ssh-hosts-group"

const GatewayRegistryContext = createContext<GatewayRegistryPort | undefined>(undefined)

export function GatewayRegistryProvider({
  registry,
  sshHosts,
  children,
}: {
  registry: GatewayRegistryPort | undefined
  sshHosts?: SshHostsController
  children: ReactNode
}) {
  return (
    <GatewayRegistryContext.Provider value={registry}>
      <SshHostsProvider hosts={sshHosts}>{children}</SshHostsProvider>
    </GatewayRegistryContext.Provider>
  )
}

export function useGatewayRegistry() {
  return useContext(GatewayRegistryContext)
}

export function GatewaysTab() {
  const registry = useContext(GatewayRegistryContext)
  const [gateways, setGateways] = useState<readonly GatewaySnapshot[]>(() =>
    registry ? registry.list() : [],
  )
  const [label, setLabel] = useState("")
  const [url, setUrl] = useState("")
  const [credential, setCredential] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [rowError, setRowError] = useState<string | null>(null)
  const [advanced, setAdvanced] = useState(false)
  const [pendingIds, setPendingIds] = useState<ReadonlySet<string>>(() => new Set())

  useEffect(() => {
    if (!registry) return
    return registry.subscribe(setGateways)
  }, [registry])

  if (!registry) {
    return (
      <div className="settings-empty">
        <DesktopIcon name="connections" />
        <p>Connect to a gateway to manage additional remote gateways.</p>
      </div>
    )
  }

  const runRowAction = async (
    gatewayId: string,
    action: () => Promise<void>,
    fallbackError: string,
  ) => {
    if (pendingIds.has(gatewayId)) return
    setRowError(null)
    setPendingIds((prev) => new Set(prev).add(gatewayId))
    try {
      await action()
    } catch (err) {
      // A cloud's refusal is said on the box's own row; anything else here.
      if (!(typeof err === "object" && err !== null && "refusal" in err))
        setRowError(err instanceof Error ? err.message : fallbackError)
    } finally {
      setPendingIds((prev) => {
        const next = new Set(prev)
        next.delete(gatewayId)
        return next
      })
    }
  }

  const submitAdd = async () => {
    if (busy) return
    if (label.trim() === "" || url.trim() === "" || credential.trim() === "") return
    setError(null)
    setBusy(true)
    try {
      await registry.add({ label, url, credential })
      setLabel("")
      setUrl("")
      setCredential("")
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not connect to gateway.")
    } finally {
      setBusy(false)
    }
  }

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault()
    void submitAdd()
  }

  return (
    <>
      <Group title="Gateways" note={rowError ?? undefined} leading>
        {gateways
          .filter((gateway) => !gateway.sshHost)
          .map((gateway) => {
            const isPending = pendingIds.has(gateway.gatewayId)
            const cloudBox = gateway.cloudBox
            const wake = registry.wake
            const sleepCloudBox = registry.sleepCloudBox
            const deleteCloudBox = registry.deleteCloudBox
            return (
              <ItemRow
                key={gateway.gatewayId}
                data-gateway-row={gateway.gatewayId}
                data-gateway-status={gateway.status}
                data-cloud-box={cloudBox?.boxId}
                data-gateway-url={gateway.isLocal ? undefined : gateway.url}
                leading={
                  <MachineGlyph
                    icon={
                      gateway.isLocal ? "device" : cloudBox ? "cloudDevice" : "server"
                    }
                  />
                }
                label={gateway.label}
                detail={
                  gateway.isLocal
                    ? `Local host · ${gatewayStatusLabel(gateway.status)}`
                    : `${cloudBox ? (cloudBox.cloud === "boat" ? "Boat" : "Agent37") : gateway.url} · ${gatewayStatusLabel(gateway.status)}${
                        gateway.detail ? ` — ${gateway.detail}` : ""
                      }`
                }
                control={
                  <div style={{ display: "flex", gap: "8px", alignItems: "center" }}>
                    {cloudBox &&
                      wake &&
                      gateway.status !== "connected" &&
                      gateway.status !== "waking" &&
                      gateway.status !== "auth-refused" && (
                        <RowAction
                          disabled={isPending}
                          onClick={() =>
                            void runRowAction(
                              gateway.gatewayId,
                              () => wake(gateway.gatewayId),
                              "Could not wake Cloud Box.",
                            )
                          }
                        >
                          Wake
                        </RowAction>
                      )}
                    {cloudBox && sleepCloudBox && gateway.status === "connected" && (
                      <RowAction
                        disabled={isPending}
                        onClick={() =>
                          void runRowAction(
                            gateway.gatewayId,
                            () => sleepCloudBox(gateway.gatewayId),
                            "Could not sleep Cloud Box.",
                          )
                        }
                      >
                        Sleep
                      </RowAction>
                    )}
                    {!gateway.isLocal &&
                      !cloudBox &&
                      gateway.status !== "connected" &&
                      gateway.status !== "auth-refused" && (
                        <RowAction onClick={() => registry.reconnect(gateway.gatewayId)}>
                          Reconnect
                        </RowAction>
                      )}
                    {cloudBox && deleteCloudBox && (
                      <RowAction
                        disabled={isPending}
                        onClick={() =>
                          void runRowAction(
                            gateway.gatewayId,
                            () => deleteCloudBox(gateway.gatewayId),
                            "Could not delete Cloud Box VM.",
                          )
                        }
                      >
                        Delete VM
                      </RowAction>
                    )}
                    {!gateway.isLocal && (
                      <RowAction
                        disabled={isPending}
                        onClick={() =>
                          void runRowAction(
                            gateway.gatewayId,
                            () => registry.remove(gateway.gatewayId),
                            "Could not remove gateway.",
                          )
                        }
                      >
                        Remove
                      </RowAction>
                    )}
                  </div>
                }
              />
            )
          })}
      </Group>

      <SshHostsGroup />

      {!advanced ? (
        <div className="settings-advanced">
          <RowAction onClick={() => setAdvanced(true)} data-gateway-advanced="">
            Connect a gateway by address…
          </RowAction>
        </div>
      ) : (
        <Group title="Connect by address" note={error ?? undefined}>
          <form onSubmit={handleSubmit} data-gateway-add="">
            <ItemRow
              label="Name"
              control={
                <input
                  type="text"
                  aria-label="Gateway name"
                  placeholder="Work Devbox"
                  value={label}
                  onChange={(event) => setLabel(event.target.value)}
                  disabled={busy}
                />
              }
            />
            <ItemRow
              label="Address"
              control={
                <input
                  type="url"
                  aria-label="Gateway address"
                  placeholder="wss://box.example.com"
                  value={url}
                  onChange={(event) => setUrl(event.target.value)}
                  disabled={busy}
                />
              }
            />
            <ItemRow
              label="Credential"
              control={
                <input
                  type="password"
                  aria-label="Gateway credential"
                  placeholder="Device or owner token"
                  value={credential}
                  onChange={(event) => setCredential(event.target.value)}
                  disabled={busy}
                />
              }
            />
            <ItemRow
              label=""
              control={
                <RowAction
                  disabled={
                    busy ||
                    label.trim() === "" ||
                    url.trim() === "" ||
                    credential.trim() === ""
                  }
                  onClick={() => void submitAdd()}
                >
                  {busy ? "Connecting…" : "Connect"}
                </RowAction>
              }
            />
          </form>
        </Group>
      )}
    </>
  )
}
