import { PretendCopiesService } from "./pretend-copies-service.ts"
import { PretendKeyService } from "./pretend-key-service.ts"
import { cloudUser, startStandInCloud } from "./stand-in-cloud.ts"

export async function startPersonalCloud() {
  const keys = new PretendKeyService(cloudUser)
  const copies = new PretendCopiesService(cloudUser)
  const cloud = await startStandInCloud({
    routes: (_, req, res) => {
      const token = cloud.accountToken()
      keys.accepts(token)
      copies.accepts(token)
      return keys.answers(req, res) || copies.answers(req, res)
    },
  })
  return { ...cloud, keys, copies }
}
