import { browserProfile, type ProfileAnswer } from "../../../host/window"

export interface CookieHelpersSource {
  readonly read: () => Promise<ProfileAnswer>
}

export const nativeCookieHelpers: CookieHelpersSource = {
  read: () => browserProfile({ kind: "helpers" }),
}
