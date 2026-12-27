export interface LinkedDevice {
  readonly credentialId: string
  readonly issuedAt: number
  readonly access: "full" | "shared" | "outdated"
}
