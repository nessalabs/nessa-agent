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
  /**
   * `full` is the owner's phone, which reads and writes every chat as the
   * owner. It needs no share, so the share dialog does not offer it. `shared`
   * reads the chats shared with it. `outdated` is an owner's phone paired
   * before its permissions were split: it can open no chat until it is
   * paired again, and is listed so that it can be removed.
   */
  readonly access: "full" | "shared" | "outdated"
}
