import { ChannelCreationError, type CloudPlaces } from "../../application/ports"
import { cloudBoxMayBeLeft, cloudBoxRefusalWords } from "../../model/cloud-box"
import type { PlaceEffect, PlaceEvent, PlaceFailure } from "../../model/project-place"

const notConnected = {
  failed: "signIn",
  locked: "locked",
  "not-connected": "notConnected",
} as const satisfies Record<string, PlaceFailure>

const failsAs = {
  signIn: "cloud",
  box: "box",
  reach: "unreachable",
  twin: "twin",
} as const satisfies Record<Exclude<PlaceEffect["step"], "commit">, PlaceFailure>

export async function takeCloudStep({
  effect: { v, step, cloud },
  cloudPlaces,
  wanted,
  twin,
}: {
  readonly effect: PlaceEffect & { readonly step: Exclude<PlaceEffect["step"], "commit"> }
  readonly cloudPlaces: CloudPlaces | undefined
  readonly wanted: () => boolean
  readonly twin?: (gatewayId: string) => Promise<unknown>
}): Promise<PlaceEvent | null> {
  let asked = cloud
  try {
    if (!cloudPlaces) throw new ChannelCreationError("unavailable")
    if (step === "signIn") {
      const chosen = await cloudPlaces.chosen()
      asked = chosen
      if (!wanted()) return null
      const answer = await cloudPlaces.connect(chosen, wanted)
      return answer === "connected"
        ? { kind: "done", v, step, cloud: chosen }
        : { kind: "failed", v, step, cloud: chosen, cause: notConnected[answer] }
    }
    if (!cloud) throw new ChannelCreationError("unavailable")
    const box = await cloudPlaces.box(cloud)
    if (step === "reach") await cloudPlaces.reach(box.gatewayId)
    else if (step === "twin") await twin?.(box.gatewayId)
    return { kind: "done", v, step }
  } catch (error) {
    console.error(`Moving to the cloud failed at ${step}`, error)
    const isTooLarge =
      step === "twin" &&
      error instanceof ChannelCreationError &&
      error.reason === "folder-too-large"
    const isAboutBox = step === "box" || step === "reach"
    return {
      kind: "failed",
      v,
      step,
      cause: isTooLarge ? "tooLarge" : failsAs[step],
      cloud: asked,
      said: isAboutBox ? cloudBoxRefusalWords(error) : undefined,
      boxMayBeLeft: isAboutBox && cloudBoxMayBeLeft(error),
    }
  }
}
