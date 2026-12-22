import { createRoot } from "react-dom/client"
import { PretendVault } from "../testing/pretend-vault"
import { standingAt } from "../testing/standing"
import { VaultChangeDialog } from "../ui/change-dialog"
import { VaultDialog } from "../ui/dialog"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../desktop/styles.css"

const done = () => {}
const submitted = async () => {}
const idle = { busy: false, standing: standingAt("locked", { recoveryCodeSetAt: 1 }) }
const fresh = {
  kind: "setup",
  busy: false,
  standing: standingAt("unconfigured"),
} as const
const unlock = { kind: "unlock", way: "password", ...idle } as const

const views = {
  setup: fresh,
  "setup-long": {
    ...fresh,
    standing: standingAt("unconfigured", { shortPassword: false }),
  },
  "setup-code": { ...fresh, needsCode: true },
  unlock,
  "unlock-code": { ...unlock, way: "code" },
  waiting: {
    ...unlock,
    standing: { ...unlock.standing, retryAfterSeconds: 1800 },
    failure: "vault_cooldown",
  },
  "key-missing": { ...unlock, way: "code", failure: "vault_device_key_missing" },
  "new-password": { ...idle, kind: "new-password" },
  unavailable: { kind: "unavailable", failure: "vault_unavailable" },
} as const

const changes = {
  change: { kind: "form", busy: false, failure: "vault_passphrase_policy" },
  "change-code": { kind: "form", busy: false, needsCode: true },
  "change-finished": { kind: "finished", failure: "vault_change_not_confirmed" },
} as const

const vault = new PretendVault()
const search = new URLSearchParams(location.search)
const name = search.get("view") ?? "unlock"
document.documentElement.classList.toggle("dark", search.get("theme") !== "light")

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  Object.hasOwn(changes, name) ? (
    <VaultChangeDialog
      view={changes[name as keyof typeof changes]}
      source={vault}
      container={null}
      onSubmit={submitted}
      onClose={done}
      onUnlock={done}
    />
  ) : (
    <VaultDialog
      view={views[Object.hasOwn(views, name) ? (name as keyof typeof views) : "unlock"]}
      source={vault}
      container={null}
      actions={{
        submit: submitted,
        submitCode: submitted,
        submitNew: submitted,
        useBiometric: submitted,
        use: done,
        cancel: done,
        retry: done,
      }}
    />
  ),
)
