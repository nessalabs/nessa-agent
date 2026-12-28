import type { ReactNode } from "react"
import { VaultProvider } from "../../../../../vault"
import { PretendVault } from "../../../../../vault/testing/pretend-vault"
import { VaultDialog } from "../../../../../vault/ui/dialog"
import { CloudProvider, type CloudSources } from "../../../../cloud"
import { inMemoryAccountKey } from "../../../../cloud/adapters/in-memory/in-memory-account-key"
import { standInWorld } from "../../../../cloud/testing/stand-in-world"
import { LOCAL_GATEWAY_ID } from "../../../model/gateway-id"

export function keyless({ hasRecoveryCode }: { hasRecoveryCode: boolean }) {
  const vault = new PretendVault("7391", hasRecoveryCode ? 1 : undefined)
  vault.state = "unlocked"
  const accountKey = inMemoryAccountKey(
    { kind: "none" },
    standInWorld().ports,
    () => vault.codeSetAt !== undefined,
  )
  const here: CloudSources = { vaultHere: () => true, accountKey }
  const sources: CloudSources = {
    ...here,
    on: (gatewayId) => (gatewayId === LOCAL_GATEWAY_ID ? here : undefined),
  }
  let ids = 0
  const newId = () => `key-${++ids}`
  return {
    accountKey,
    around: (view: ReactNode) => (
      <VaultProvider dialog={VaultDialog} source={vault}>
        <CloudProvider sources={sources} newId={newId}>
          {view}
        </CloudProvider>
      </VaultProvider>
    ),
  }
}
