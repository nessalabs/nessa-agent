import { useState } from "react"
import type { ComputeConnectParams } from "@nessa/client/internal"
import {
  overrunWarning,
  refusedWords,
  type Refused,
  type RentingCloud,
} from "../model/rented-machines"
import { setting } from "../model/settings-catalogue"
import { ConnectDialog, type Fact } from "./connect-dialog"

export function ConnectCloudDialog({
  cloud,
  warns,
  connect,
  busy,
  refused,
  onClose,
}: {
  cloud: RentingCloud
  warns: boolean
  connect: (params: ComputeConnectParams) => Promise<void>
  busy: boolean
  refused: Refused | undefined
  onClose: () => void
}) {
  const [keyId, setKeyId] = useState("")
  const [key, setKey] = useState("")
  const facts: readonly Fact[] = [
    { icon: "privacy", says: "Your key is kept in your vault." },
    { icon: "tag", says: `${cloud.name} bills you for the machines.` },
    ...(warns
      ? [{ icon: "timer", says: overrunWarning, "data-compute-warning": "" } as const]
      : []),
  ]
  return (
    <ConnectDialog
      service={cloud.id}
      title={`Connect ${cloud.name}`}
      description={setting(cloud.id).detail}
      facts={facts}
      data-compute-dialog={cloud.id}
      keysPage={cloud.keysPage}
      keysFrom={cloud.name}
      fields={[
        ...(cloud.keyId === undefined
          ? []
          : [
              {
                label: cloud.keyId,
                hint: cloud.keyIdHint,
                value: keyId,
                onChange: setKeyId,
                shown: true,
              },
            ]),
        { label: cloud.key, hint: cloud.keyHint, value: key, onChange: setKey },
      ]}
      confirm={`Connect ${cloud.name}`}
      busy={busy}
      problem={refused && refusedWords(cloud, refused)}
      onConnect={() =>
        void connect({
          cloud: cloud.id,
          ...(cloud.keyId === undefined ? {} : { keyId: keyId.trim() }),
          key: key.trim(),
        })
      }
      onClose={onClose}
    />
  )
}
