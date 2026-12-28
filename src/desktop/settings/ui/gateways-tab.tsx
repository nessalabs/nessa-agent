import {
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { attempts } from "../../devices/ui/attempts"
import { cloudProvider } from "../../clouds/model/clouds"
import {
  GatewayRegistryError,
  cloudBoxActions,
  connectedBoxDetail,
  mayCost,
  gatewayStatusLabel,
  type GatewaySnapshot,
} from "../../workspace"
import { DialogAlert } from "../../ui/dialog-alert"
import { DesktopIcon } from "../../ui/icons"
import {
  CloudBoxRow,
  OtherMachinesGroup,
  deleteChoice,
  lostMachineChoices,
  notesOf,
  useCloudBoxes,
} from "./cloud-box-rows"
import { RowActions, type RowChoice } from "./row-actions"
import { Group, ItemRow, SettingsHeaderAction } from "./settings-controls"
import { MachineGlyph, SshHostsGroup } from "./ssh-hosts-group"
import { GatewayRegistryContext } from "./settings-wiring"

function keepEscape(event: KeyboardEvent) {
  if (event.key === "Escape") event.stopPropagation()
}

function choice(
  id: string,
  icon: RowChoice["icon"],
  label: string,
  run: () => unknown,
): RowChoice {
  return { id, icon, label, run: () => void run() }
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
  const [rowError, setRowError] = useState<{ of: string; says: string } | null>(null)
  const [connectOpen, setConnectOpen] = useState(false)
  const [pendingIds, setPendingIds] = useState<ReadonlySet<string>>(() => new Set())
  const [connectTracker] = useState(attempts)
  const submittingRef = useRef(false)
  const pendingRef = useRef(new Set<string>())
  const mountedRef = useRef(true)
  const registryGenerationRef = useRef(0)
  const connectButtonRef = useRef<HTMLButtonElement>(null)
  const nameRef = useRef<HTMLInputElement>(null)
  const ids = {
    form: useId(),
    name: useId(),
    url: useId(),
    credential: useId(),
  }

  const cloudBoxes = useCloudBoxes(registry?.cloudBoxes, gateways)
  const connectedBoxes = new Set(
    gateways.flatMap(({ cloudBox }) => (cloudBox ? [cloudBox.boxId] : [])),
  )

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
      connectTracker.end()
    }
  }, [connectTracker])

  useEffect(() => {
    registryGenerationRef.current += 1
    connectTracker.end()
    submittingRef.current = false
    pendingRef.current.clear()
    setBusy(false)
    setError(null)
    setRowError(null)
    setConnectOpen(false)
    setLabel("")
    setUrl("")
    setCredential("")
    setPendingIds(new Set())
    if (!registry) {
      setGateways([])
      return
    }
    setGateways(registry.list())
    return registry.subscribe(setGateways)
  }, [registry, connectTracker])

  if (!registry) {
    return (
      <div className="settings-empty">
        <DesktopIcon name="connections" />
        <p>Connect a gateway to manage remote gateways.</p>
      </div>
    )
  }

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

  const resetConnectDraft = () => {
    setLabel("")
    setUrl("")
    setCredential("")
    setError(null)
  }

  const openConnect = () => {
    resetConnectDraft()
    setConnectOpen(true)
  }

  const closeConnect = () => {
    if (submittingRef.current) return
    setConnectOpen(false)
    resetConnectDraft()
  }

  const canConnect =
    !busy && label.trim() !== "" && url.trim() !== "" && credential.trim() !== ""

  const submitAdd = async () => {
    if (submittingRef.current || !canConnect) return
    const attempt = connectTracker.begin()
    submittingRef.current = true
    setError(null)
    setBusy(true)
    try {
      await attempt.step(
        registry.add({
          label,
          url,
          credential,
          wanted: attempt.live,
        }),
      )
      setConnectOpen(false)
      resetConnectDraft()
    } catch (err) {
      if (!attempt.live()) return
      setError(err instanceof Error ? err.message : "Could not connect to gateway.")
    } finally {
      if (attempt.live()) {
        submittingRef.current = false
        setBusy(false)
      }
    }
  }

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault()
    void submitAdd()
  }

  return (
    <>
      <SettingsHeaderAction>
        <Button
          ref={connectButtonRef}
          type="button"
          variant="tinted"
          size="28"
          data-gateway-connect=""
          onClick={openConnect}
        >
          Connect
        </Button>
      </SettingsHeaderAction>

      <Group
        leading
        note={
          cloudBoxes.items.some(mayCost) || gateways.some(({ cloudBox }) => cloudBox)
            ? "Machines cost money while they run."
            : undefined
        }
      >
        {gateways
          .filter((gateway) => !gateway.sshHost)
          .map((gateway) => {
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
                  gateway.isLocal ? (
                    gatewayStatusLabel(gateway.status)
                  ) : (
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
                  )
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
                      ...(!gateway.isLocal &&
                      !cloudBox &&
                      gateway.status !== "connected" &&
                      gateway.status !== "auth-refused"
                        ? [
                            choice("reconnect", "refresh", "Reconnect", () =>
                              registry.reconnect(gateway.gatewayId),
                            ),
                          ]
                        : []),
                      ...lostMachineChoices(box),
                      ...(gateway.isLocal
                        ? []
                        : [
                            choice("remove", "disconnect", "Remove", () =>
                              runRowAction(
                                gateway.gatewayId,
                                () => registry.remove(gateway.gatewayId),
                                "Could not remove gateway.",
                              ),
                            ),
                          ]),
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
        {cloudBoxes.items
          .filter((box) => !connectedBoxes.has(box.boxId))
          .map((box) => (
            <CloudBoxRow key={box.boxId} box={box} act={cloudBoxes.act} />
          ))}
      </Group>

      <OtherMachinesGroup
        machines={cloudBoxes.otherMachines}
        unread={cloudBoxes.unread}
        notRead={cloudBoxes.notRead}
      />

      <SshHostsGroup />

      <Dialog
        open={connectOpen}
        size="md"
        title="Connect gateway"
        initialFocus={nameRef}
        onReturnFocus={() => connectButtonRef.current?.focus()}
        onKeyDown={keepEscape}
        onOpenChange={(open) => {
          if (!open) closeConnect()
        }}
        className="settings-mcp-dialog"
        data-gateway-dialog=""
        footer={
          <>
            <Button type="button" variant="tinted" disabled={busy} onClick={closeConnect}>
              Cancel
            </Button>
            <Button
              type="submit"
              form={ids.form}
              disabled={!canConnect}
              data-gateway-submit=""
            >
              {busy ? "Connecting…" : "Connect"}
            </Button>
          </>
        }
      >
        <form
          id={ids.form}
          noValidate
          className="settings-form"
          onSubmit={handleSubmit}
          data-gateway-add=""
        >
          {error ? <DialogAlert>{error}</DialogAlert> : null}
          <div className="settings-form-section">
            <div className="settings-field">
              <label htmlFor={ids.name}>Name</label>
              <input
                ref={nameRef}
                id={ids.name}
                type="text"
                className="settings-input"
                placeholder="Work Devbox"
                value={label}
                onChange={(event) => setLabel(event.target.value)}
                disabled={busy}
              />
            </div>
            <div className="settings-field">
              <label htmlFor={ids.url}>Address</label>
              <input
                id={ids.url}
                type="url"
                className="settings-input settings-input-mono"
                placeholder="wss://box.example.com"
                value={url}
                onChange={(event) => setUrl(event.target.value)}
                disabled={busy}
              />
            </div>
            <div className="settings-field">
              <label htmlFor={ids.credential}>Credential</label>
              <input
                id={ids.credential}
                type="password"
                className="settings-input"
                placeholder="Device or owner token"
                value={credential}
                onChange={(event) => setCredential(event.target.value)}
                disabled={busy}
              />
            </div>
          </div>
        </form>
      </Dialog>
    </>
  )
}
