import { AwayKeyRows } from "./away-key-rows"
import { Agent37Row } from "./agent37-row"
import { BoatRow } from "./boat-row"
import { NessaCloudRow } from "./nessa-cloud-row"
import { DefaultCloudRow } from "../../clouds/ui/default-cloud-row"
import { useCallback, useContext, useState } from "react"
import { useActiveWorkspace } from "../../workspace"
import { Group } from "./settings-controls"
import { RentedMachinesRows } from "./rented-machines-rows"
import { GithubRow } from "./github-row"
import { ConnectNote } from "./connect-note"
import { GithubContext } from "./settings-wiring"
import { VoiceKeyRow } from "./voice-key-row"

export function AccountsTab() {
  const isLocal = useActiveWorkspace()?.isLocal ?? true
  const [clouds, setClouds] = useState(0)
  const changed = useCallback(() => setClouds((n) => n + 1), [])
  const { gateway } = useContext(GithubContext)
  return (
    <>
      {gateway ? null : <ConnectNote />}
      <Group even>
        <NessaCloudRow />
      </Group>
      <Group even>
        <GithubRow />
        {isLocal ? <VoiceKeyRow /> : null}
      </Group>
      <Group title="Cloud workspaces" even>
        <BoatRow onChange={changed} />
        <Agent37Row onChange={changed} />
        <DefaultCloudRow seen={clouds} />
        {isLocal ? <AwayKeyRows /> : null}
      </Group>
      <RentedMachinesRows />
    </>
  )
}
