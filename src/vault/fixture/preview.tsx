import { createRoot } from "react-dom/client"
import { VaultChangeDialog } from "../ui/change-dialog"
import { VaultDialog } from "../ui/dialog"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../desktop/styles.css"

const idle = { busy: false } as const
const done = () => {}
const submitted = async () => {}

const views = {
  setup: { kind: "setup", ...idle },
  unlock: { kind: "unlock", ...idle },
  waiting: { kind: "unlock", busy: false, failure: "vault_cooldown" },
  "key-missing": { kind: "unlock", busy: false, failure: "vault_device_key_missing" },
  unavailable: { kind: "unavailable", failure: "vault_unavailable" },
} as const

const changes = {
  change: { kind: "form", busy: false, failure: "vault_passphrase_policy" },
  "change-finished": { kind: "finished", failure: "vault_change_not_confirmed" },
} as const

const search = new URLSearchParams(location.search)
const name = search.get("view") ?? "unlock"
document.documentElement.classList.toggle("dark", search.get("theme") !== "light")

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  Object.hasOwn(changes, name) ? (
    <VaultChangeDialog
      view={changes[name as keyof typeof changes]}
      container={null}
      onSubmit={submitted}
      onClose={done}
      onUnlock={done}
    />
  ) : (
    <VaultDialog
      view={views[Object.hasOwn(views, name) ? (name as keyof typeof views) : "unlock"]}
      container={null}
      onSubmit={submitted}
      onBiometric={submitted}
      onCancel={done}
      onRetry={done}
    />
  ),
)
