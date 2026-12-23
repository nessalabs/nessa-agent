/**
 * Devices, the page Places opens for the hub's machines: the hub itself, then
 * one list of every other device — the clouds it is connected to, and the
 * phones and apps linked to it — each saying what it is underneath its name.
 * A cloud opens its own page; "Add device" asks which kind and adds it here.
 *
 * Every gateway runs only its own agents (ADR 1417): the hub runs every chat
 * it shows, and another computer runs a gateway of its own.
 *
 * Everything shown is what the gateway last answered, read again every
 * `pollMs` while the page is open; nothing is kept once it closes.
 */
import { useFeature } from "../../app-mode"
import { Button } from "@nessa-ui/react/button"
import { DeviceFigure, type DeviceFigureKind } from "@nessa-ui/react/device-figure"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { Meter } from "@nessa-ui/react/meter"
import { useContext, useEffect, useId, useRef, useState } from "react"
import { useNow, useVisibilityPoll } from "../../../clock"
import type { LinkedDevice } from "../../model/linked-device"
import { dayOf } from "../../model/when"
import { LinkedDevicesTab } from "../../settings/ui/linked-devices-tab"
import { PageHeader } from "@nessa-ui/react/page-header"
import { BoatConnectionFields, useBoatConnection } from "../../settings/ui/boat-row"
import { Agent37Row } from "../../settings/ui/agent37-row"
import { clouds, cloudProvider, type Cloud } from "../../clouds/model/clouds"
import { CloudFigure } from "../../clouds/ui/cloud-figure"
import { useCloudStates } from "../../clouds/ui/cloud-states"
import type { CloudState, DevicesGateway } from "../adapters/devices-gateway"
import { cloudListed, hubCard, type HubCard, type Usage } from "../model/devices"
import type { IntroducedPhone } from "../model/introduced-phones"
import { AllowPhoneDialog } from "./allow-phone-dialog"
import { Dot, Tile } from "./device-tile"
import { IntroducedPhoneTile } from "./introduced-phone-tile"
import { AddGateway, listeningPort } from "./add-gateway"
import { AddOrganization } from "./add-organization"
import type { AwsSetupView } from "@nessa/client/internal"
import { awsTile } from "../model/aws-setup"
import { AwsSetup } from "./aws-setup"
import { useMacLinkStatus } from "../../org-link"
import { MacOrganization } from "../../org-link/ui/mac-organization"
import { useGatewayRegistry } from "../../settings/ui/settings-wiring"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { hasNativeHost } from "../../../host"
import { browserHostedReturn, nativeHostedReturn } from "../adapters/hosted-return"

/** Where a hosted organization's sign-in returns, in this host. */
const hostedReturn = hasNativeHost()
  ? nativeHostedReturn()
  : browserHostedReturn(window.location.origin)
const openOrganizationSignIn = openInBrowser(hasNativeHost())
import "./devices.css"
import { BackButton } from "./back-button"
import { DevicesGatewayContext as Gateway } from "./devices-context"
import { AddSshHost, SshHostPage, sshHostStatus, useSshHosts } from "./ssh-hosts"
import { newestRead } from "../model/newest-read"
import {
  useActiveWorkspace,
  useActiveWorkspaceController,
  type SshHostRow,
} from "../../workspace"

/** What the page last read. `undefined`: not answered yet. */
interface Read {
  /** `undefined` until the first answer; `null` when the hub cannot be read. */
  readonly hub?: HubCard | null
  readonly cloud?: CloudState | null
  readonly linked?: readonly LinkedDevice[] | null
  readonly introduced?: readonly IntroducedPhone[]
  /** Where the hub last said it listens; a gateway invitation names its port. */
  readonly listening?: string
  readonly aws?: AwsSetupView
  /** The last read of the list failed. */
  readonly unreachable: boolean
}

/** Reads the devices now and every `pollMs` until unmounted. */
function useDevices(gateway: DevicesGateway | undefined): Read & { reload: () => void } {
  const [read, setRead] = useState<Read>({ unreachable: false })
  const [round, setRound] = useState(0)
  const loadRef = useRef<() => void>(() => undefined)
  useEffect(() => {
    if (!gateway) {
      loadRef.current = () => undefined
      return
    }
    let live = true
    const reads = newestRead()
    let heard = 0
    const load = async () => {
      const turn = reads.ask()
      const [list, cloud, linked, introduced, aws] = await Promise.all([
        gateway.list(),
        gateway.cloud(),
        gateway.linked(),
        gateway.introduced(),
        gateway.awsSetup?.read(),
      ])
      if (!live || !reads.take(turn)) return
      setRead((last) => ({
        // A list that could not read the hub this time keeps the last one.
        hub: list.ok && list.value.hub ? hubCard(list.value.hub) : (last.hub ?? null),
        cloud: cloud.ok ? cloud.value : null,
        linked: linked.ok ? linked.value : null,
        introduced: introduced.ok && turn > heard ? introduced.value : last.introduced,
        listening: list.ok ? list.value.listening : last.listening,
        aws: aws === undefined ? undefined : aws.ok ? aws.value : last.aws,
        unreachable: !list.ok,
      }))
    }
    const stopWaiting = gateway.onWaiting((introduced) => {
      if (!live) return
      heard = reads.ask()
      setRead((last) => ({ ...last, introduced }))
    })
    loadRef.current = () => void load()
    void load()
    return () => {
      live = false
      loadRef.current = () => undefined
      stopWaiting()
    }
  }, [gateway, round])
  useVisibilityPoll({
    enabled: Boolean(gateway),
    intervalMs: gateway?.pollMs ?? 0,
    onPoll: () => loadRef.current(),
  })
  return { ...read, reload: () => setRound((value) => value + 1) }
}

type Page =
  | { readonly kind: "list" }
  | { readonly kind: "cloud"; readonly cloud: Cloud }
  | { readonly kind: "add" }
  | { readonly kind: "add-cloud" }
  | { readonly kind: "add-phone" }
  | { readonly kind: "add-gateway" }
  | { readonly kind: "add-organization"; readonly address?: string }
  | { readonly kind: "add-aws" }
  | { readonly kind: "add-ssh" }
  | { readonly kind: "ssh-host"; readonly alias: string }

export default function DevicesView() {
  const gateway = useContext(Gateway)
  const devices = useDevices(gateway)
  const [page, setPage] = useState<Page>({ kind: "list" })
  const registry = useGatewayRegistry()
  const activeWorkspaceController = useActiveWorkspaceController()
  const addsSshHosts = useFeature("ssh-hosts")
  const ssh = useSshHosts(true, addsSshHosts)
  const list = () => setPage({ kind: "list" })
  const organization = (onBack: () => void) => (
    <AddOrganization
      registry={registry}
      hostedReturn={hostedReturn}
      openInBrowser={openOrganizationSignIn}
      address={page.kind === "add-organization" ? page.address : undefined}
      surface="page"
      onBack={onBack}
      onDone={(gatewayId) => {
        if (gatewayId) activeWorkspaceController?.joinSucceeded(gatewayId)
        list()
      }}
    />
  )
  if (!gateway)
    return page.kind === "add-organization" ? (
      organization(list)
    ) : (
      <div className="devices-page" data-devices-page="none">
        <PageHeader title="Devices" />
        <div className="devices-none">
          <p>Nessa isn’t connected on this Mac.</p>
          {registry ? (
            <Button
              variant="inverse"
              size="30"
              data-devices-action="connect"
              onClick={() => setPage({ kind: "add-organization" })}
            >
              Connect
            </Button>
          ) : null}
        </div>
      </div>
    )
  if (page.kind === "add-organization")
    return organization(() => setPage({ kind: "add" }))
  if (page.kind === "add-aws" && gateway.awsSetup)
    return (
      <AwsSetup
        gateway={gateway.awsSetup}
        onBack={() => {
          devices.reload()
          list()
        }}
        onConnect={(address) => setPage({ kind: "add-organization", address })}
      />
    )
  if (page.kind === "add-gateway" && gateway.gatewayPairing)
    return (
      <AddGateway
        gateway={gateway.gatewayPairing}
        onBack={list}
        port={listeningPort(devices.listening)}
      />
    )
  if (page.kind === "ssh-host") return <SshHostPage alias={page.alias} onBack={list} />
  if (page.kind === "add-ssh")
    return (
      <AddSshHost
        onBack={() => setPage({ kind: "add" })}
        onAdded={(alias) => setPage({ kind: "ssh-host", alias })}
      />
    )
  if (page.kind === "add")
    return (
      <AddDevice
        onBack={list}
        gateways={gateway.gatewayPairing !== undefined}
        organizations={registry !== undefined}
        sshHosts={ssh.hosts !== undefined && addsSshHosts}
        onPick={(kind) =>
          setPage({
            kind:
              kind === "gateway"
                ? "add-gateway"
                : kind === "organization"
                  ? "add-organization"
                  : kind === "phone"
                    ? "add-phone"
                    : kind === "ssh"
                      ? "add-ssh"
                      : "add-cloud",
          })
        }
      />
    )
  if (page.kind === "add-cloud")
    return (
      <AddCloud
        onBack={() => setPage({ kind: "add" })}
        onPick={(cloud) => setPage({ kind: "cloud", cloud })}
        onAws={
          gateway.awsSetup && registry ? () => setPage({ kind: "add-aws" }) : undefined
        }
      />
    )
  if (page.kind === "add-phone")
    return (
      <div className="devices-page devices-add-page" data-devices-page="add-phone">
        <BackButton onBack={list} />
        <div className="devices-heading">
          <PageHeader title="Add a phone" />
          <p className="devices-muted">
            Pair the Nessa app to talk to the hub from anywhere.
          </p>
        </div>
        <div className="devices-settings settings-surface">
          <LinkedDevicesTab />
        </div>
      </div>
    )
  if (page.kind === "cloud")
    return page.cloud === "boat" ? (
      <CloudPage cloud={devices.cloud} onBack={list} onChanged={devices.reload} />
    ) : (
      <Agent37Page onBack={list} />
    )
  return (
    <DevicesList
      read={devices}
      aws={devices.aws}
      gateway={gateway}
      onSettled={devices.reload}
      sshHosts={ssh.view?.rows.filter((row) => row.added) ?? []}
      onSshHost={(alias) => setPage({ kind: "ssh-host", alias })}
      onCloud={(cloud) => setPage({ kind: "cloud", cloud })}
      onAws={() => setPage({ kind: "add-aws" })}
      onAdd={() => setPage({ kind: "add" })}
    />
  )
}

const plus = (
  <svg
    viewBox="0 0 16 16"
    width="14"
    height="14"
    aria-hidden="true"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.8"
    strokeLinecap="round"
  >
    <path d="M8 3v10M3 8h10" />
  </svg>
)

function DevicesList({
  read,
  aws,
  gateway,
  onSettled,
  sshHosts,
  onSshHost,
  onCloud,
  onAws,
  onAdd,
}: {
  read: Read
  aws: AwsSetupView | undefined
  gateway: DevicesGateway
  onSettled: () => void
  sshHosts: readonly SshHostRow[]
  onSshHost: (alias: string) => void
  onCloud: (cloud: Cloud) => void
  onAws: () => void
  onAdd: () => void
}) {
  const [asked, setAsked] = useState<IntroducedPhone | null>(null)
  const { link } = useMacLinkStatus()
  const activeWorkspace = useActiveWorkspace()
  const hubWorkspace =
    link?.organizationName ??
    (activeWorkspace?.isLocal ? activeWorkspace.activeLabel : "This Mac")
  const loaded = read.hub !== undefined
  return (
    <div className="devices-page" data-devices-page="list">
      <PageHeader
        title="Devices"
        actions={
          <Button
            className="devices-primary"
            variant="inverse"
            size="30"
            onClick={onAdd}
            data-devices-action="add"
          >
            {plus}
            Add device
          </Button>
        }
      />
      {read.unreachable ? (
        <p className="devices-muted" role="status" data-devices-unreachable>
          The hub isn&apos;t answering. Showing what it last said.
        </p>
      ) : null}
      {!loaded ? (
        <DelayedLoading />
      ) : (
        <>
          <HubSection hub={read.hub ?? null} workspace={hubWorkspace} />
          <MacOrganization />
          <section className="devices-section" aria-label="Your devices">
            <div className="devices-grid" data-devices-list>
              {read.introduced?.map((phone) => (
                <IntroducedPhoneTile
                  key={phone.invitationId}
                  phone={phone}
                  onOpen={setAsked}
                />
              ))}
              <SshHostTiles rows={sshHosts} workspace={hubWorkspace} onOpen={onSshHost} />
              <CloudTiles boat={read.cloud} seen={read} onOpen={onCloud} />
              {aws && <AwsTile open={aws} onOpen={onAws} />}
              <LinkedTiles linked={read.linked} />
            </div>
          </section>
        </>
      )}
      <AllowPhoneDialog
        phone={asked}
        actions={gateway}
        onClose={() => setAsked(null)}
        onSettled={onSettled}
      />
    </div>
  )
}

/** Nothing for a moment, then the kit's loading text: most reads land first. */
function DelayedLoading() {
  const [long, setLong] = useState(false)
  useEffect(() => {
    const timer = window.setTimeout(() => setLong(true), 3000)
    return () => window.clearTimeout(timer)
  }, [])
  return long ? (
    <LoadingText className="devices-loading">Loading Devices</LoadingText>
  ) : null
}

function HubSection({ hub, workspace }: { hub: HubCard | null; workspace: string }) {
  return (
    <section className="devices-hub" aria-labelledby="devices-hub-name" data-devices-hub>
      <DeviceFigure kind="desktop" className="devices-hub-figure" />
      <div className="devices-hub-title">
        <h2 id="devices-hub-name">
          {hub?.name ?? "This Mac"}
          <Dot status="online" />
        </h2>
        <p className="devices-muted">{hub ? `${hub.system} · your hub` : "Your hub"}</p>
        <p className="devices-muted" data-devices-workspace={workspace}>
          Workspace: {workspace}
        </p>
      </div>
      {hub ? (
        <div className="devices-stats">
          <Stat label="CPU" usage={hub.cpu} />
          <Stat label="Memory" usage={hub.memory} />
          <Stat label="Disk" usage={hub.disk} />
        </div>
      ) : null}
    </section>
  )
}

function Stat({ label, usage }: { label: string; usage: Usage }) {
  const id = useId()
  return (
    <div className="devices-stat" data-devices-stat={label}>
      <span className="devices-stat-label" id={id} title={label}>
        {label}
      </span>
      <span className="devices-stat-value">
        {usage.value}
        {usage.of ? <span className="devices-muted"> {usage.of}</span> : null}
      </span>
      <Meter
        value={usage.fraction}
        aria-labelledby={id}
        valueText={`${usage.value} ${usage.of}`.trim()}
      />
    </div>
  )
}

/** Where the cloud stands, in a word or two: what to do about it is on its page. */
function cloudWord(cloud: CloudState | null): string {
  return cloud === "connected"
    ? "Connected"
    : cloud === "locked"
      ? "Locked"
      : cloud === null
        ? "Unavailable"
        : "Not connected"
}

function CloudTiles({
  boat,
  seen,
  onOpen,
}: {
  boat: CloudState | null | undefined
  seen: unknown
  onOpen: (cloud: Cloud) => void
}) {
  const states = useCloudStates(seen)
  return clouds.map(({ id, name, kind }) => {
    const state = id === "boat" ? boat : states[id]
    if (!cloudListed(state)) return null
    return (
      <Tile
        key={id}
        figure={<CloudFigure cloud={id} className="devices-tile-figure" />}
        name={name}
        kind={kind}
        status="ready"
        // One word: where the cloud stands, said once beside its name.
        said={cloudWord(state)}
        onClick={() => onOpen(id)}
        data-devices-cloud={state}
        data-devices-cloud-id={id}
      />
    )
  })
}

function AwsTile({ open, onOpen }: { open: AwsSetupView; onOpen: () => void }) {
  const tile = awsTile(open)
  return (
    <Tile
      figure={
        <CloudFigure
          cloud="aws"
          dimmed={tile.status === "offline"}
          className="devices-tile-figure"
        />
      }
      name="Nessa on AWS"
      kind={tile.kind}
      status={tile.status}
      said={tile.said}
      onClick={onOpen}
      data-devices-aws={open.step}
    />
  )
}

const linkedAccess: Record<LinkedDevice["access"], string> = {
  full: "Full access",
  shared: "Reads shared chats",
  outdated: "Set it up again",
}

function LinkedTiles({ linked }: { linked: readonly LinkedDevice[] | null | undefined }) {
  const now = useNow(60_000)
  if (!linked) return null
  return linked.map((device) => (
    <Tile
      key={device.credentialId}
      art="phone"
      name={device.access === "shared" ? "Linked device" : "Your phone"}
      kind={`${linkedAccess[device.access]} · since ${dayOf(device.issuedAt * 1000, now)}`}
      status="online"
      data-devices-linked={device.credentialId}
    />
  ))
}

function SshHostTiles({
  rows,
  workspace,
  onOpen,
}: {
  rows: readonly SshHostRow[]
  workspace: string
  onOpen: (alias: string) => void
}) {
  return rows.map((row) => (
    <Tile
      key={row.alias}
      art="server"
      name={row.alias}
      kind={row.version ? `SSH host · Nessa ${row.version}` : "SSH host"}
      status={sshHostStatus(row)}
      said={row.said}
      footer={<span data-devices-workspace={workspace}>Workspace: {workspace}</span>}
      onClick={() => onOpen(row.alias)}
      data-devices-ssh-host={row.alias}
      data-ssh-host-state={row.state}
    />
  ))
}

type AddKind = "gateway" | "organization" | "phone" | "cloud" | "ssh"

const addKinds: readonly {
  kind: AddKind
  art: DeviceFigureKind
  name: string
  detail: string
}[] = [
  {
    kind: "gateway",
    art: "laptop",
    name: "Gateway",
    detail: "Reads only chats you share",
  },
  {
    kind: "organization",
    art: "office",
    name: "Organization",
    detail: "Sign in to your team's gateway",
  },
  { kind: "phone", art: "phone", name: "Phone", detail: "Talk to the hub from anywhere" },
  {
    kind: "ssh",
    art: "server",
    name: "SSH host",
    detail: "A Linux machine you reach with ssh",
  },
  {
    kind: "cloud",
    art: "boat",
    name: "Cloud",
    detail: `${clouds.map((cloud) => cloud.name).join(" or ")} accounts for cloud boxes`,
  },
]

/** "Add device": which kind, then that kind's own way in. */
function AddDevice({
  gateways,
  organizations,
  sshHosts,
  onBack,
  onPick,
}: {
  onBack: () => void
  onPick: (kind: AddKind) => void
  gateways: boolean
  organizations: boolean
  sshHosts: boolean
}) {
  return (
    <div className="devices-page" data-devices-page="add-device">
      <BackButton onBack={onBack} />
      <div className="devices-heading">
        <PageHeader title="Add device" />
        <p className="devices-muted">What would you like to add?</p>
      </div>
      <div className="devices-grid">
        {addKinds
          .filter((each) => each.kind !== "gateway" || gateways)
          .filter((each) => each.kind !== "organization" || organizations)
          .filter((each) => each.kind !== "ssh" || sshHosts)
          .map((each) => (
            <button
              key={each.kind}
              type="button"
              className="devices-tile"
              onClick={() => onPick(each.kind)}
              data-devices-add={each.kind}
            >
              <div className="devices-stage">
                <DeviceFigure kind={each.art} className="devices-tile-figure" />
              </div>
              <div className="devices-tile-body">
                <span className="devices-tile-name">{each.name}</span>
                <span className="devices-muted">{each.detail}</span>
              </div>
            </button>
          ))}
      </div>
    </div>
  )
}

/** "Add device › Cloud": which cloud, then its own page to connect it. */
function AddCloud({
  onBack,
  onPick,
  onAws,
}: {
  onBack: () => void
  onPick: (cloud: Cloud) => void
  /** Set up a team gateway on AWS; absent where this window cannot. */
  onAws: (() => void) | undefined
}) {
  return (
    <div className="devices-page" data-devices-page="add-cloud">
      <BackButton onBack={onBack} />
      <div className="devices-heading">
        <PageHeader title="Add a cloud" />
        <p className="devices-muted">Which cloud should Nessa connect to?</p>
      </div>
      <div className="devices-grid">
        {clouds.map((cloud) => (
          <button
            key={cloud.id}
            type="button"
            className="devices-tile"
            onClick={() => onPick(cloud.id)}
            data-devices-add-cloud={cloud.id}
          >
            <div className="devices-stage">
              <CloudFigure cloud={cloud.id} className="devices-tile-figure" />
            </div>
            <div className="devices-tile-body">
              <span className="devices-tile-name">{cloud.name}</span>
              <span className="devices-muted">{cloud.detail}</span>
            </div>
          </button>
        ))}
        {onAws && (
          <button
            type="button"
            className="devices-tile"
            onClick={onAws}
            data-devices-add-cloud="aws"
          >
            <div className="devices-stage">
              <CloudFigure cloud="aws" className="devices-tile-figure" />
            </div>
            <div className="devices-tile-body">
              <span className="devices-tile-name">AWS</span>
              <span className="devices-muted">
                A gateway for your team, in your own AWS account.
              </span>
            </div>
          </button>
        )}
      </div>
    </div>
  )
}

/** Agent37's own page: its key. */
function Agent37Page({ onBack }: { onBack: () => void }) {
  // The row below reads, connects, unlocks and disconnects; the header
  // follows what it last read.
  const [read, setRead] = useState<CloudState | undefined>()
  const states = useCloudStates()
  const state = read ?? states.agent37
  const word = state === undefined ? "Reading…" : cloudWord(state)
  return (
    <div
      className="devices-page"
      data-devices-page="cloud"
      data-devices-cloud-page="agent37"
    >
      <BackButton onBack={onBack} />
      <header className="devices-detail-head">
        <CloudFigure
          cloud="agent37"
          dimmed={state !== "connected"}
          className="devices-detail-figure"
        />
        <div className="devices-heading">
          <PageHeader title={cloudProvider("agent37").name} />
          <p
            className="devices-status devices-detail-status"
            data-devices-cloud-state={word}
          >
            <Dot status={state === "connected" ? "ready" : "offline"} />
            {word}
            <span className="devices-muted">{" · "}Cloud VMs</span>
          </p>
        </div>
      </header>
      <div className="devices-settings settings-surface">
        <Agent37Row onChange={setRead} />
      </div>
    </div>
  )
}

/** Boat's own page: its connection and VM settings, managed here. */
function CloudPage({
  cloud,
  onBack,
  onChanged,
}: {
  cloud: CloudState | null | undefined
  onBack: () => void
  onChanged: () => void
}) {
  // The list's poll is what notices the vault opening elsewhere: a new
  // answer there reads Boat's status here again.
  const connection = useBoatConnection(onChanged, cloud)
  const state = connection.status?.state
  const word =
    state !== undefined
      ? cloudWord(state)
      : connection.unread
        ? cloudWord(null)
        : "Reading…"
  return (
    <div className="devices-page" data-devices-page="cloud">
      <BackButton onBack={onBack} />
      <header className="devices-detail-head">
        <CloudFigure
          cloud="boat"
          dimmed={state !== "connected"}
          className="devices-detail-figure"
        />
        <div className="devices-heading">
          <PageHeader title="Boat" />
          <p
            className="devices-status devices-detail-status"
            data-devices-cloud-state={word}
          >
            <Dot status={state === "connected" ? "ready" : "offline"} />
            {word}
            <span className="devices-muted">{" · "}Cloud VMs</span>
          </p>
        </div>
        {state === "connected" ? (
          <Button
            className="devices-detail-action"
            variant="danger"
            size="30"
            disabled={connection.busy}
            onClick={() => void connection.disconnect()}
            data-devices-action="disconnect"
          >
            Disconnect
          </Button>
        ) : null}
      </header>
      <div className="devices-settings settings-surface">
        <BoatConnectionFields connection={connection} />
      </div>
    </div>
  )
}
