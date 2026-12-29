import { PretendCopiesService } from "./pretend-copies-service.ts"
import { startStandInCloud } from "./stand-in-cloud.ts"

export async function startPersonalCloud() {
  const copies = new PretendCopiesService()
  const cloud = await startStandInCloud({
    routes: (_, req, res) => copies.answers(req, res),
  })
  return { ...cloud, copies }
}
