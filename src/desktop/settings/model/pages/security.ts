import type { SettingsPageShape } from "../settings-shape"

export const securityPage = {
  id: "security",
  label: "Security",
  scope: "general",
  kind: "device",
  group: "Account",
  tabs: [
    {
      id: "security",
      label: "Security",
      keywords: "vault passphrase password touch id biometric lock unlock",
      settings: [
        {
          id: "vault-passphrase",
          label: "Vault passphrase",
          keywords: "change password security encryption unlock credentials",
        },
        {
          id: "vault-touch-id",
          label: "Unlock with Touch ID",
          detail: "Enable on next unlock.",
          keywords: "fingerprint biometric touch id unlock password passphrase keychain",
        },
      ],
    },
  ],
} as const satisfies SettingsPageShape
