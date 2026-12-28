import { Provider } from "react-redux"
import { hasNativeHost } from "../host"
import { SetupGate } from "../onboarding"
import { nativeAgentApiKeys } from "../onboarding/adapters/agent-api-key"
import { SessionLifecycle } from "../session"
import type { makeStore } from "../store"
import { nativeVault, VaultProvider } from "../vault"
import { VaultDialog } from "../vault/ui/dialog"
import type { AppDependencies } from "./dependencies"

export function SetupWindow({
  dependencies,
  store,
}: {
  dependencies: AppDependencies
  store: ReturnType<typeof makeStore>
}) {
  return (
    <Provider store={store}>
      <VaultProvider
        source={hasNativeHost() ? nativeVault : undefined}
        dialog={VaultDialog}
      >
        <SetupGate agents={dependencies.agents} apiKeys={nativeAgentApiKeys} />
      </VaultProvider>
      <SessionLifecycle dependencies={dependencies} />
    </Provider>
  )
}
