export const DEFAULT_ENTITLEMENTS = "Entitlements.plist"
export const OFFICIAL_ENTITLEMENTS = "Entitlements.official.plist"
export const WEBAUTHN_ENTITLEMENT =
  "com.apple.developer.web-browser.public-key-credential"

export function appEntitlements({ official = false } = {}) {
  return official ? OFFICIAL_ENTITLEMENTS : DEFAULT_ENTITLEMENTS
}

export function plistKeys(plist) {
  return [...plist.matchAll(/<key>([^<]+)<\/key>/g)].map((match) => match[1])
}
