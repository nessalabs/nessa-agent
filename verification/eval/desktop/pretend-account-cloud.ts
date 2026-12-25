import { PretendKeyService } from "./pretend-key-service.ts"
import { startStandInCloud } from "./stand-in-cloud.ts"

const ACCOUNT = "user_eval_account_key"

export async function pretendAccountCloud(directory: string) {
  const keys = new PretendKeyService(ACCOUNT)
  const cloud = await startStandInCloud({
    person: { account: ACCOUNT, name: "eval-keys", email: "eval-keys@example.com" },
    routes: (_, req, res) => keys.answers(req, res),
  })
  return {
    config: cloud.writeConfig(directory),
    bodies: keys.bodies,
    devices: cloud.devices,
    token: () => cloud.devices.newestToken,
    close: cloud.close,
  }
}
