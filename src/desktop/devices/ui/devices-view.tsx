import { useFeature } from "../../app-mode"
import { Button } from "@nessa-ui/react/button"
import { DeviceFigure, type DeviceFigureKind } from "@nessa-ui/react/device-figure"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { useContext, useEffect, useRef, useState } from "react"
import { useNow, useVisibilityPoll } from "../../../clock"
import type { LinkedDevice } from "../../model/linked-device"
import { dayOf } from "../../model/when"
import { LinkedDevicesTab } from "../../settings/ui/linked-devices-tab"
import { PageHeader } from "@nessa-ui/react/page-header"
import {
  SettingsHeaderAction,
  SettingsPageChosen,
  settingsHeadingId,
  useOwnHeader,
} from "../../settings/ui/settings-controls"
import { usePageFocus } from "../../settings/ui/use-page-focus"
import type { DevicesGateway } from "../adapters/devices-gateway"
import { hubCard, type HubCard } from "../model/devices"
import type { IntroducedPhone } from "../model/introduced-phones"
import { Dot, Tile } from "./device-tile"
import { IntroducedPhones } from "./introduced-phones"
import { AddGateway, listeningPort } from "./add-gateway"
import "./devices.css"
import { BackButton } from "./back-button"
import { DevicesGatewayContext as Gateway } from "./devices-context"
import { AddSshHost, SshHostPage, sshHostStatus, useSshHosts } from "./ssh-hosts"
import { newestRead } from "../model/newest-read"
import type { SshHostRow } from "../../workspace"

interface Read {
  readonly hub?: HubCard | null
  readonly linked?: readonly LinkedDevice[] | null
  readonly introduced?: readonly IntroducedPhone[]
  readonly listening?: string | null
  readonly unreachable: boolean
}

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
    const load = async () => {
      const turn = reads.ask()
      const [list, linked] = await Promise.all([gateway.list(), gateway.linked()])
      if (!live || !reads.take(turn)) return
      setRead((last) => ({
        introduced: last.introduced,
        hub: list.ok && list.value.hub ? hubCard(list.value.hub) : (last.hub ?? null),
        linked: linked.ok ? linked.value : null,
        listening: list.ok ? (list.value.listening ?? null) : last.listening,
        unreachable: !list.ok,
      }))
    }
    const stopWaiting = gateway.onWaiting((introduced) => {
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
  | { readonly kind: "add" }
  | { readonly kind: "phones" }
  | { readonly kind: "add-gateway" }
  | { readonly kind: "add-ssh" }
  | { readonly kind: "ssh-host"; readonly alias: string }

const listPage: Page = { kind: "list" }

function useSettingsPage(phonesAsked: number): [Page, (page: Page) => void] {
  const chosen = useContext(SettingsPageChosen)
  const [page, setPage] = useState<Page>(phonesAsked > 0 ? { kind: "phones" } : listPage)
  const [seen, setSeen] = useState({ phonesAsked, chosen })
  if (seen.phonesAsked !== phonesAsked || seen.chosen !== chosen) {
    setSeen({ phonesAsked, chosen })
    if (phonesAsked > seen.phonesAsked) setPage({ kind: "phones" })
    else if (seen.chosen !== chosen) setPage(listPage)
  }
  return [page, setPage]
}

function pageKey(page: Page): string {
  return page.kind === "ssh-host" ? `ssh-host ${page.alias}` : page.kind
}

function openerOf(shown: Page["kind"], left: string): string | undefined {
  if (shown === "add") return left === "add-ssh" ? '[data-devices-add="ssh"]' : undefined
  if (shown !== "list") return undefined
  return left.startsWith("ssh-host ")
    ? `[data-devices-ssh-host=${JSON.stringify(left.slice("ssh-host ".length))}]`
    : '[data-devices-action="add"]'
}

export default function DevicesView({ phonesAsked = 0 }: { phonesAsked?: number }) {
  const gateway = useContext(Gateway)
  const devices = useDevices(gateway)
  const [page, setPage] = useSettingsPage(phonesAsked)
  const addsSshHosts = useFeature("ssh-hosts")
  const ssh = useSshHosts(true, false)
  const list = () => setPage(listPage)
  usePageFocus(pageKey(page), (left) => openerOf(page.kind, left))
  useOwnHeader(gateway !== undefined && page.kind !== "list")
  if (!gateway)
    return (
      <div className="devices-none" data-devices-page="none">
        <p>Nessa isn’t connected on this Mac.</p>
      </div>
    )
  if (page.kind === "add-gateway" && gateway.gatewayPairing)
    return (
      <AddGateway
        gateway={gateway.gatewayPairing}
        onBack={list}
        onTurnOnLinking={() => setPage({ kind: "phones" })}
        port={listeningPort(devices.listening ?? undefined)}
        linking={devices.listening !== null}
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
        sshHosts={ssh.hosts !== undefined && addsSshHosts}
        onPick={(kind) => setPage({ kind: addPages[kind] })}
      />
    )
  if (page.kind === "phones")
    return (
      <div className="devices-page" data-devices-page="phones">
        <BackButton onBack={list} />
        <div className="devices-heading">
          <PageHeader title="Phones" titleProps={{ id: settingsHeadingId }} />
          <p className="devices-muted">
            Pair the Nessa app to talk to the hub from anywhere.
          </p>
        </div>
        <LinkedDevicesTab />
      </div>
    )
  return (
    <DevicesList
      read={devices}
      gateway={gateway}
      onSettled={devices.reload}
      sshHosts={ssh.view?.rows.filter((row) => row.added) ?? []}
      onSshHost={(alias) => setPage({ kind: "ssh-host", alias })}
      onPhone={() => setPage({ kind: "phones" })}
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
  gateway,
  onSettled,
  sshHosts,
  onSshHost,
  onPhone,
  onAdd,
}: {
  read: Read
  gateway: DevicesGateway
  onSettled: () => void
  sshHosts: readonly SshHostRow[]
  onSshHost: (alias: string) => void
  onPhone: () => void
  onAdd: () => void
}) {
  const loaded = read.hub !== undefined
  return (
    <div className="devices-page" data-devices-page="list">
      <SettingsHeaderAction>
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
      </SettingsHeaderAction>
      {read.unreachable ? (
        <p className="devices-muted" role="status" data-devices-unreachable>
          The hub isn&apos;t answering. Showing what it last said.
        </p>
      ) : null}
      {!loaded ? (
        <DelayedLoading />
      ) : (
        <>
          <HubSection hub={read.hub ?? null} />
          <section className="devices-section" aria-label="Your devices">
            <div className="devices-grid" data-devices-list>
              <IntroducedPhones
                phones={read.introduced ?? []}
                gateway={gateway}
                onSettled={onSettled}
              />
              <SshHostTiles rows={sshHosts} onOpen={onSshHost} />
              <LinkedTiles linked={read.linked} onOpen={onPhone} />
            </div>
          </section>
        </>
      )}
    </div>
  )
}

function DelayedLoading() {
  const [long, setLong] = useState(false)
  useEffect(() => {
    const timer = window.setTimeout(() => setLong(true), 3000)
    return () => window.clearTimeout(timer)
  }, [])
  return long ? (
    <LoadingText className="devices-loading">Loading devices</LoadingText>
  ) : null
}

function HubSection({ hub }: { hub: HubCard | null }) {
  return (
    <section className="devices-hub" aria-labelledby="devices-hub-name" data-devices-hub>
      <DeviceFigure kind="laptop" className="devices-hub-figure" />
      <div className="devices-hub-title">
        <h2 id="devices-hub-name">
          {hub?.name ?? "This Mac"}
          <Dot status="online" />
        </h2>
        <p className="devices-muted">{hub ? `${hub.system} · your hub` : "Your hub"}</p>
      </div>
    </section>
  )
}

const linkedAccess: Record<LinkedDevice["access"], string> = {
  full: "Full access",
  shared: "Reads shared chats",
  outdated: "Set it up again",
}

function LinkedTiles({
  linked,
  onOpen,
}: {
  linked: readonly LinkedDevice[] | null | undefined
  onOpen: () => void
}) {
  const now = useNow(60_000)
  if (!linked) return null
  return linked.map((device) => (
    <Tile
      key={device.credentialId}
      art="phone"
      name={device.access === "shared" ? "Linked device" : "Your phone"}
      kind={`${linkedAccess[device.access]} · since ${dayOf(device.issuedAt * 1000, now)}`}
      status="online"
      onClick={onOpen}
      data-devices-linked={device.credentialId}
    />
  ))
}

function SshHostTiles({
  rows,
  onOpen,
}: {
  rows: readonly SshHostRow[]
  onOpen: (alias: string) => void
}) {
  return rows.map((row) => (
    <Tile
      key={row.alias}
      art="server"
      name={row.alias}
      kind={row.version ? `Over SSH · Nessa ${row.version}` : "Over SSH"}
      status={sshHostStatus(row)}
      said={row.said}
      onClick={() => onOpen(row.alias)}
      data-devices-ssh-host={row.alias}
      data-ssh-host-state={row.state}
    />
  ))
}

type AddKind = "gateway" | "phone" | "ssh"

const addPages = {
  gateway: "add-gateway",
  phone: "phones",
  ssh: "add-ssh",
} as const satisfies Record<AddKind, Page["kind"]>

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
  { kind: "phone", art: "phone", name: "Phone", detail: "Talk to the hub from anywhere" },
  {
    kind: "ssh",
    art: "server",
    name: "Computer over SSH",
    detail: "A server or Linux machine you reach with ssh",
  },
]

function AddDevice({
  gateways,
  sshHosts,
  onBack,
  onPick,
}: {
  onBack: () => void
  onPick: (kind: AddKind) => void
  gateways: boolean
  sshHosts: boolean
}) {
  return (
    <div className="devices-page" data-devices-page="add-device">
      <BackButton onBack={onBack} />
      <div className="devices-heading">
        <PageHeader title="Add device" titleProps={{ id: settingsHeadingId }} />
        <p className="devices-muted">What would you like to add?</p>
      </div>
      <div className="devices-grid">
        {addKinds
          .filter((each) => each.kind !== "gateway" || gateways)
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
