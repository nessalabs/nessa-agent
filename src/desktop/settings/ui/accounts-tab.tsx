import { Agent37Row } from "./agent37-row"
import { BoatRow } from "./boat-row"
import { NessaCloudRow } from "./nessa-cloud-row"
import { DefaultCloudRow } from "../../clouds/ui/default-cloud-row"
import { useCallback, useState } from "react"
import { useActiveWorkspace } from "../../workspace"
import { Group } from "./settings-controls"
import { GithubRow } from "./github-row"
import { VoiceKeyRow } from "./voice-key-row"

export function AccountsTab() {
  const isLocal = useActiveWorkspace()?.isLocal ?? true
  const [clouds, setClouds] = useState(0)
  const changed = useCallback(() => setClouds((n) => n + 1), [])
  return (
    <>
      <Group title="Nessa">
        <NessaCloudRow />
      </Group>
      <Group title="Code">
        <GithubRow />
      </Group>
      {isLocal ? (
        <Group title="Voice">
          <VoiceKeyRow />
        </Group>
      ) : null}
      <Group title="Cloud workspaces">
        <BoatRow onChange={changed} />
        <Agent37Row onChange={changed} />
        <DefaultCloudRow seen={clouds} />
      </Group>
    </>
  )
}
