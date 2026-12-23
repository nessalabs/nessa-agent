import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

const THE_CLIENT = "crates/nessa-cloud-client/src/"
const THE_CONTRACT = "crates/nessa-cloud-contract/"
const THE_WEBHOOKS = "crates/nessa-gateway/src/nessa_cloud/webhooks/"

const TELL_THE_CLIENT = new Set([
  "crates/nessa-device-client/src/native_nessa_cloud.rs",
  "crates/nessa-server/src/composition/nessa_cloud.rs",
])
const READ_THE_SETTING = new Set([
  "crates/nessa-gateway/src/nessa_cloud/infrastructure/config.rs",
  "crates/nessa-protocol/src/nessa_cloud/defaults.rs",
])

const HOST_OR_PATH = /api\.nessalabs\.ai|_api\/v\d/
const ADDRESS = /\b(?:service_url|ServiceAddress\s*::\s*read)\b/
const SENDS = /\b(?:reqwest|tokio_tungstenite|tungstenite|hyper|ureq)\b/

const CALL_THROUGH_THE_CLIENT = [
  "crates/nessa-account-key/src/",
  "crates/nessa-builders/src/",
  "crates/nessa-copies/src/",
  "crates/nessa-gateway/src/nessa_cloud/",
  "crates/nessa-publish/src/",
  "crates/nessa-shared-docs/src/",
]

const RULE = "(design/features/gateway/cloud-client.md, CLOUDCALL-010)"

const namesTheHost = `names Nessa Cloud's address or its paths: ask through nessa-cloud-client, whose adapter is the only one that may ${RULE}`

export function cloudAddressViolations(path, source, test = false) {
  const file = normalizedPath(path)
  if (test || file.startsWith(THE_CLIENT) || file.startsWith(THE_CONTRACT)) return []
  const found = []
  if (HOST_OR_PATH.test(withoutTestItems(source))) found.push(namesTheHost)
  if (!file.startsWith("crates/")) return found
  const code = withoutTestItems(maskRustNonCode(source))
  if (ADDRESS.test(code) && !TELL_THE_CLIENT.has(file) && !READ_THE_SETTING.has(file))
    found.push(
      `reads where Nessa Cloud is: only the composition hands its address to nessa-cloud-client ${RULE}`,
    )
  const isBehindTheClient =
    CALL_THROUGH_THE_CLIENT.some((folder) => file.startsWith(folder)) &&
    !file.startsWith(THE_WEBHOOKS)
  if (isBehindTheClient && SENDS.test(code))
    found.push(`sends by itself: ask through nessa-cloud-client's SignedCalls ${RULE}`)
  return found
}
