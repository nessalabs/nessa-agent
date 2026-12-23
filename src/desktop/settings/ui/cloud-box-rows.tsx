import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { cloudProvider, type Cloud } from "../../clouds/model/clouds"
import {
  cloudBoxActions,
  cloudBoxNote,
  cloudBoxRefusalWords,
  hasNoCloudBoxes,
  type CloudBox,
  type CloudBoxAction,
  type CloudBoxesPort,
  type CloudBoxListing,
  type CloudMachine,
  type GatewaySnapshot,
} from "../../workspace"
import { MachineGlyph } from "./ssh-hosts-group"
import { RowActions, type RowChoice } from "./row-actions"
import { Group, ItemRow } from "./settings-controls"
import { useNewestRead } from "./use-rented-machines"

const nothing: CloudBoxListing = { boxes: [], otherMachines: [], unread: [] }

type Act = (box: CloudBox, action: CloudBoxAction) => Promise<void>

function wordsOf(error: unknown): string {
  return (
    cloudBoxRefusalWords(error) ??
    "Nessa didn’t get an answer. Something may have changed. Try again."
  )
}

export function noteOf(box: CloudBox): string | undefined {
  return cloudBoxNote(box, cloudProvider(box.cloud).name)
}

export function useCloudBoxes(
  port: CloudBoxesPort | undefined,
  gateways: readonly GatewaySnapshot[],
): CloudBoxListing & {
  readonly notRead: boolean
  readonly act: Act
  readonly tryAgain: (box: CloudBox) => Promise<void>
} {
  const ask = useMemo(
    () =>
      port &&
      (() =>
        port.list().then(
          (value) => ({ ok: true, value }) as const,
          (error: unknown) =>
            hasNoCloudBoxes(error)
              ? ({ ok: true, value: nothing } as const)
              : ({ ok: false, refused: {} } as const),
        )),
    [port],
  )
  const { value, refused, look } = useNewestRead(ask)
  const connected = gateways
    .flatMap(({ cloudBox, status }) => (cloudBox ? [`${cloudBox.boxId} ${status}`] : []))
    .join()
  const seen = useRef("")
  useEffect(() => {
    if (connected === seen.current) return
    seen.current = connected
    void look()
  }, [connected, look])
  const act = useCallback<Act>(
    async (box, action) => {
      try {
        if (action === "delete") await port?.delete(box.boxId)
        else if (action === "takeOff") await port?.takeOffTheList(box.boxId)
        else await port?.tryAgain(box)
      } finally {
        await look()
      }
    },
    [port, look],
  )
  const tryAgain = (box: CloudBox) =>
    act(box, "tryAgain").catch((error: unknown) => {
      throw new Error(wordsOf(error))
    })
  return { ...(value ?? nothing), notRead: refused !== undefined, act, tryAgain }
}

const actionFaces: Record<
  Exclude<CloudBoxAction, "delete">,
  Pick<RowChoice, "label" | "icon">
> = {
  tryAgain: { label: "Try again", icon: "refresh" },
  connect: { label: "Connect", icon: "connections" },
  takeOff: { label: "Remove from list", icon: "disconnect" },
}

function deleteWords(box: CloudBox | undefined): string {
  if (box?.state === "failed") return "It has no machine. Only its entry goes."
  const more = box?.extraMachines.length ? ` So is ${box.extraMachines.join(", ")}.` : ""
  const what =
    box?.state === "asking"
      ? "Any machine it got, and everything on it, is deleted."
      : "Its machine and everything on it is deleted."
  return `${what}${more} This can’t be undone.`
}

export function deleteChoice(
  name: string,
  box: CloudBox | undefined,
  run: () => void,
): RowChoice {
  const empty = box?.state === "failed"
  return {
    id: "delete",
    label: empty ? "Delete box" : "Delete VM",
    icon: "delete",
    run,
    ask: {
      title: `Delete ${name}?`,
      says: deleteWords(box),
      confirm: "Delete",
    },
  }
}

export function lostMachineChoices(box: CloudBox | undefined): readonly RowChoice[] {
  if (!box?.lostItsLabel) return []
  const { name, site } = cloudProvider(box.cloud)
  return [{ id: "site", label: `Open ${name}`, icon: "openInBrowser", href: site }]
}

export function CloudBoxRow({ box, act }: { box: CloudBox; act: Act }) {
  const [busy, setBusy] = useState(false)
  const [refused, setRefused] = useState<string>()
  const press = async (action: CloudBoxAction) => {
    if (busy) return
    setBusy(true)
    setRefused(undefined)
    try {
      await act(box, action)
    } catch (error) {
      setRefused(wordsOf(error))
    } finally {
      setBusy(false)
    }
  }
  const said = refused ?? noteOf(box) ?? "Not connected to this window."
  return (
    <ItemRow
      data-cloud-box={box.boxId}
      data-cloud-box-state={box.state}
      leading={<MachineGlyph icon="cloudDevice" />}
      label={box.name}
      detail={
        <span aria-live="polite">{`${cloudProvider(box.cloud).name} · ${said}`}</span>
      }
      control={
        <RowActions
          of={box.name}
          disabled={busy}
          choices={[
            ...cloudBoxActions(box).map((action) =>
              action === "delete"
                ? deleteChoice(box.name, box, () => void press(action))
                : {
                    id: action,
                    ...actionFaces[action],
                    run: () => void press(action),
                  },
            ),
            ...lostMachineChoices(box),
          ]}
        />
      }
    />
  )
}

function CloudSites({ clouds }: { clouds: readonly Cloud[] }) {
  return clouds.map((id, at) => {
    const { name, site } = cloudProvider(id)
    return (
      <span key={id}>
        {at > 0 ? " or " : ""}
        <a href={site} target="_blank" rel="noreferrer">
          {name}
        </a>
      </span>
    )
  })
}

export function OtherMachinesGroup({
  machines,
  unread,
  notRead,
}: {
  machines: readonly CloudMachine[]
  unread: readonly Cloud[]
  notRead: boolean
}) {
  if (machines.length === 0 && unread.length === 0 && !notRead) return null
  const clouds = [...new Set(machines.map(({ cloud }) => cloud))]
  return (
    <Group
      title={machines.length > 0 ? "Other machines on your cloud accounts" : undefined}
      leading
      note={
        <span className="settings-machines-note">
          {machines.length > 0 ? (
            <>
              Nessa can’t tell whose these are. One may be a Cloud Box from an older
              Nessa. They may cost money. Delete the ones you don’t need on{" "}
              <CloudSites clouds={clouds} />.{" "}
            </>
          ) : null}
          {notRead ? (
            <span role="status">
              Nessa couldn’t read your Cloud Boxes. Some may be missing here, and may cost
              money.{" "}
            </span>
          ) : null}
          {unread.length > 0
            ? `Nessa couldn’t list your machines on ${unread
                .map((id) => cloudProvider(id).name)
                .join(" and ")} yet, so some may be missing here.`
            : null}
        </span>
      }
    >
      {machines.map(({ cloud, id }) => (
        <ItemRow
          key={`${cloud} ${id}`}
          data-other-machine={id}
          leading={<MachineGlyph icon="cloudDevice" quiet />}
          label={id}
          detail={cloudProvider(cloud).name}
        />
      ))}
    </Group>
  )
}
