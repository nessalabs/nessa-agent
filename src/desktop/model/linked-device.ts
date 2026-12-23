/**
 * A linked device, as far as the gateway's credential list can say: its
 * credential and when it was issued. Which credentials are linked devices is
 * one rule (`../adapters/linked-device.ts`); Settings › Linked devices and the
 * share dialog both read devices in this shape.
 */
export interface LinkedDevice {
  readonly credentialId: string
  /** When it was linked, Unix seconds. */
  readonly issuedAt: number
  readonly access: "full" | "shared" | "outdated"
}
