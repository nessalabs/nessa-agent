import { productAreas, SHARED } from "./areas.mjs"

export const pairingDirectory =
  "crates/nessa-auth-pairing/src/domain/pairing/value_objects"

export const protocolOutputs = {
  typescript: {
    path: "packages/nessa-client/src/generated/protocol.ts",
    envKey: "NESSA_PROTOCOL_OUT",
  },
  rustTypes: {
    path: "crates/nessa-protocol/src/protocol/generated_types.rs",
    envKey: "NESSA_PROTOCOL_TYPES_RS_OUT",
  },
}

export const productOutputs = {
  nativeVault: "src-tauri/src/vault/application/contract.rs",
  pairingRust: `${pairingDirectory}/wire_values.rs`,
  pairingSchema: "protocol/product/pairing-values.generated.json",
  typescript: "packages/nessa-client/src/generated/product.ts",
  answerShapes: "packages/nessa-client/src/generated/product-shapes.ts",
  fieldShapes: "packages/nessa-client/src/generated/field-shapes.ts",
  methodMap: "packages/nessa-client/src/generated/product-methods.ts",
  methodRules: "packages/nessa-client/src/generated/product-method-rules.ts",
  methodGroups: "packages/nessa-client/src/generated/product-groups.ts",
  gatewayMethods: "crates/nessa-gateway/src/product/method_list.rs",
  rustValues: "crates/nessa-product-values/src/generated.rs",
  appRights: "crates/nessa-types/src/app_rights.rs",
  permissions: "crates/nessa-types/src/permissions.rs",
  screenLimits: "crates/nessa-workspace-windows/src/limits.rs",
  hostScreenLimits: "src-tauri/src/screen_limits.rs",
}

export const surfaceCatalogAreaOutput = (area) =>
  `protocol/product/areas/${area}/surface-catalog.generated.json`

export const surfaceCatalogOutputs = productAreas.map(surfaceCatalogAreaOutput)

export const productSchemaOutputs = [SHARED, ...productAreas].map(
  (area) => `protocol/product/areas/${area}/schema.json`,
)

export const clientAreaSource = (area) =>
  `packages/nessa-client/src/generated/areas/${area}`

export const clientAreaOutputs = [
  ...["types", "shapes", "methods", "method-rules"].map(
    (file) => `${clientAreaSource(SHARED)}/${file}.ts`,
  ),
  ...productAreas.flatMap((area) =>
    ["types", "shapes", "methods", "method-rules", "groups"].map(
      (file) => `${clientAreaSource(area)}/${file}.ts`,
    ),
  ),
]

export const contractSource = (area) => `crates/nessa-contract-${area}/src`

export const sharedContractSource = "crates/nessa-product-values/src"

const contractFile = /\/(shapes|methods|events|limits)\.rs$/

export const isGeneratedContract = (path) =>
  path === productOutputs.gatewayMethods ||
  (contractFile.test(path) &&
    [...productAreas.map(contractSource), sharedContractSource].some(
      (folder) => path === `${folder}/${path.split("/").at(-1)}`,
    ))
