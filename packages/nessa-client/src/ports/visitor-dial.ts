export type VisitorSubjectWire =
  | { readonly kind: "person"; readonly person: string }
  | { readonly kind: "team"; readonly organization: string; readonly group: string }

export type VisitorProof = {
  readonly windowKey: string
  readonly subject: VisitorSubjectWire
  readonly offerRevision: number
  readonly signature: string
}

export type VisitorDial = {
  prove(nonce: string): Promise<VisitorProof>
}

export interface WindowKey {
  readonly publicKey: string
  sign(bytes: Uint8Array): Promise<string>
}
