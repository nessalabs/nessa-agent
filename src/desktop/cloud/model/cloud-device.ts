export interface CloudDevice {
  readonly deviceId: string
  readonly name: string
  readonly kind: "computer" | "phone" | "browser"
  readonly here: boolean
  readonly signedInAt: number
}

export interface DeviceSignOut {
  readonly kind: "sign_out"
  readonly deviceId: string
}
