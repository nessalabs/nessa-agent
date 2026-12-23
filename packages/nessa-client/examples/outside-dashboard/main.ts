import {
  ClientPlatform,
  ClientRole,
  ConnectionProfile,
  NessaClient,
  NessaClientConfig,
  Stage,
  SurfaceKind,
} from "@nessa/client/node"
import { Dashboard } from "./dashboard.js"

const tasks = ["write the report", "review the build", "plan the week"]

const dashboard = new Dashboard(
  (credential) =>
    NessaClient.connect({
      profile: ConnectionProfile.Product,
      stage: process.env.NESSA_STAGE === "prod" ? Stage.Prod : Stage.Dev,
      role: ClientRole.Surface,
      surface: { kind: SurfaceKind.Cli, instance: "outside-dashboard" },
      client: {
        id: "outside-dashboard",
        version: "1.0.0",
        platform: ClientPlatform.Node,
      },
      auth: { credential },
      config: new NessaClientConfig(),
    }),
  () => tasks.length,
)

const key = process.env.NESSA_KEY
if (key) await dashboard.connect(key)
for (;;) {
  const summary = await dashboard.summary()
  console.log(JSON.stringify(summary))
  if (summary.link !== "connected") break
  await new Promise((resume) => setTimeout(resume, 5_000))
}
dashboard.disconnect()
