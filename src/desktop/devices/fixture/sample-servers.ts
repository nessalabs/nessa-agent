import type { CloudBox, GatewayRegistryPort, GatewaySnapshot } from "../../workspace"

const pending = () => new Promise<never>(() => {})

export const sampleStudioBox: GatewaySnapshot = {
  gatewayId: "gw-studio",
  label: "Studio",
  url: "wss://studio.example.com",
  status: "connected",
  isLocal: false,
  cloudBox: { boxId: "box-Studio", cloud: "boat" },
  updatedAtMs: 1_700_000_000_000,
}

const boxOf = (
  name: string,
  state: CloudBox["state"],
  more: Partial<CloudBox> = {},
): CloudBox => ({
  boxId: `box-${name}`,
  name,
  cloud: "boat",
  machine: `vm-${name}`,
  state,
  mayRun: true,
  extraMachines: [],
  lostItsLabel: false,
  onAnotherAccount: false,
  ...more,
})

export const sampleBoxes: Pick<
  GatewayRegistryPort,
  "wake" | "sleepCloudBox" | "deleteCloudBox" | "cloudBoxes"
> = {
  wake: pending,
  sleepCloudBox: pending,
  deleteCloudBox: pending,
  cloudBoxes: {
    list: async () => ({
      items: [
        boxOf("Studio", "running", { extraMachines: ["vm-second"] }),
        boxOf("Notes", "asking"),
        boxOf("Archive", "refused", { refusedFor: "lost_its_label", lostItsLabel: true }),
        boxOf("Travel", "sleeping", { cloud: "agent37", onAnotherAccount: true }),
        boxOf("Garden", "failed", { machine: undefined, mayRun: false }),
      ],
      otherMachines: [{ cloud: "boat", id: "vm-from-an-older-nessa" }],
      unread: ["agent37"],
    }),
    tryAgain: pending,
    delete: pending,
    takeOffTheList: pending,
  },
}
