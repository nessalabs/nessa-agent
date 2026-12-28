import meta from "../../../protocol/product/meta.json" with { type: "json" }

const { names } = meta

const heldBy = (holder: string): readonly string[] =>
  Object.entries(names.permissions)
    .filter(([, permission]) => permission.holder === holder)
    .map(([name]) => name)

export const workPermissions = heldBy("work")
export const readPermissions = heldBy("read")
export const managePermissions = heldBy("manage")
export { ownerPhonePermissions } from "../../../packages/nessa-client/src/generated/areas/shared/types.ts"
export const pairedReaderPermissions: readonly string[] = names.pairedReader
