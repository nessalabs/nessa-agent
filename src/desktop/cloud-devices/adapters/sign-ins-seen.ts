import { storedPreference } from "../../adapters/stored-preference"
import { noSignIn, type SignIn } from "../model/new-sign-in"

export const signInsSeen = storedPreference<SignIn>({
  key: "nessa.cloud.last-sign-in-seen",
  serialize: ({ signedInAt, deviceId }) => `${signedInAt} ${deviceId}`,
  parse: (stored) => {
    const [, signedInAt, deviceId] =
      (typeof stored === "string" && /^(\d{1,15}) (.*)$/.exec(stored)) || []
    return signedInAt && deviceId
      ? { signedInAt: Number(signedInAt), deviceId }
      : noSignIn
  },
})
