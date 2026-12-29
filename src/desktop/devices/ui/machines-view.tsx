import { Button } from "@nessa-ui/react/button"
import { DeviceFigure } from "@nessa-ui/react/device-figure"
import { Meter } from "@nessa-ui/react/meter"
import { PageHeader } from "@nessa-ui/react/page-header"
import { useContext, useEffect, useId, useMemo, useRef, useState } from "react"
import { useVisibilityPoll } from "../../../clock"
import { CloudFigure } from "../../clouds/ui/cloud-figure"
import { openSettings } from "../../settings"
import { useGatewayRegistry } from "../../settings/ui/settings-wiring"
import type { GatewaySnapshot } from "../../workspace"
import type { DevicesGateway } from "../adapters/devices-gateway"
import type { Usage } from "../model/devices"
import type { IntroducedPhone } from "../model/introduced-phones"
import {
  isMachine,
  machinesOf,
  readAgain,
  type Machine,
  type MachineReads,
} from "../model/machines"
import { Dot } from "./device-tile"
import { DevicesGatewayContext } from "./devices-context"
import { IntroducedPhones } from "./introduced-phones"
import "./devices.css"
import "./machines.css"

const noReads: MachineReads = new Map()

function useGateways(): readonly GatewaySnapshot[] {
  const registry = useGatewayRegistry()
  const [gateways, setGateways] = useState(() => registry?.list() ?? [])
  useEffect(() => {
    setGateways(registry?.list() ?? [])
    return registry?.subscribe(setGateways)
  }, [registry])
  return gateways
}

interface Asking {
  readonly gateway: DevicesGateway | undefined
  readonly out: Map<string, object>
}

function useMachines(gateway: DevicesGateway | undefined): readonly Machine[] {
  const gateways = useGateways()
  const [reads, setReads] = useState(noReads)
  const askingRef = useRef<Asking>({ gateway, out: new Map() })
  const connected = gateways
    .filter((each) => isMachine(each) && each.status === "connected")
    .map((each) => each.gatewayId)
    .join("\n")
  const load = () => {
    if (!gateway) return
    const { out } = askingRef.current
    for (const gatewayId of connected.split("\n").filter(Boolean)) {
      if (out.has(gatewayId)) continue
      const turn = {}
      out.set(gatewayId, turn)
      void gateway.load(gatewayId).then((answer) => {
        if (out.get(gatewayId) !== turn) return
        out.delete(gatewayId)
        setReads((last) =>
          new Map(last).set(gatewayId, readAgain(last.get(gatewayId), answer)),
        )
      })
    }
  }
  const loadRef = useRef(load)
  loadRef.current = load
  useEffect(() => {
    if (askingRef.current.gateway !== gateway) {
      askingRef.current.out.clear()
      askingRef.current = { gateway, out: new Map() }
      setReads(noReads)
    }
    const here = new Set(connected.split("\n"))
    for (const gatewayId of askingRef.current.out.keys())
      if (!here.has(gatewayId)) askingRef.current.out.delete(gatewayId)
    setReads((last) =>
      [...last.keys()].every((each) => here.has(each))
        ? last
        : new Map([...last].filter(([each]) => here.has(each))),
    )
    loadRef.current()
  }, [gateway, connected])
  useEffect(() => () => askingRef.current.out.clear(), [])
  useVisibilityPoll({
    enabled: gateway !== undefined,
    intervalMs: gateway?.pollMs ?? 0,
    onPoll: () => loadRef.current(),
  })
  return useMemo(() => machinesOf(gateways, reads), [gateways, reads])
}

export default function MachinesView() {
  const gateway = useContext(DevicesGatewayContext)
  const machines = useMachines(gateway)
  const [introduced, setIntroduced] = useState<readonly IntroducedPhone[]>([])
  useEffect(() => gateway?.onWaiting(setIntroduced), [gateway])
  return (
    <div className="devices-page" data-devices-page={gateway ? "machines" : "none"}>
      <PageHeader
        title="Devices"
        actions={
          <Button
            variant="tinted"
            size="30"
            onClick={() => openSettings("devices")}
            data-devices-action="manage"
          >
            Manage…
          </Button>
        }
      />
      {gateway ? (
        <>
          <div
            className={introduced.length > 0 ? "devices-grid" : undefined}
            hidden={introduced.length === 0}
          >
            <IntroducedPhones phones={introduced} gateway={gateway} />
          </div>
          <div className="machines" data-machines>
            {machines.map((machine) => (
              <MachineCard key={machine.gatewayId} machine={machine} />
            ))}
          </div>
        </>
      ) : (
        <div className="devices-none">
          <p>Nessa isn’t connected on this Mac.</p>
        </div>
      )}
    </div>
  )
}

function MachineCard({ machine }: { machine: Machine }) {
  const { art, name, kind, status, said, load } = machine
  const dimmed = status === "offline"
  const id = useId()
  return (
    <section
      className="machine"
      aria-labelledby={id}
      data-machine={machine.gatewayId}
      data-machine-status={status}
    >
      {typeof art === "string" ? (
        <DeviceFigure kind={art} dimmed={dimmed} className="machine-figure" />
      ) : (
        <CloudFigure cloud={art.cloud} dimmed={dimmed} className="machine-figure" />
      )}
      <div className="machine-about">
        <h2 id={id}>
          <span className="machine-name">{name}</span>
          <Dot status={status} />
        </h2>
        <p className="devices-muted">{[kind, said].filter(Boolean).join(" · ")}</p>
      </div>
      {load ? (
        <div className="machine-load">
          <Stat label="CPU" usage={load.cpu} />
          <Stat label="Memory" usage={load.memory} />
          <Stat label="Disk" usage={load.disk} />
        </div>
      ) : null}
    </section>
  )
}

function Stat({ label, usage }: { label: string; usage: Usage }) {
  const id = useId()
  return (
    <div className="machine-stat" data-machine-stat={label}>
      <span className="devices-muted" id={id}>
        {label}
      </span>
      <span className="machine-value">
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
