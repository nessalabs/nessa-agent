export const pairingDirectory = "crates/nessa-auth/src/domain/pairing/value_objects"

export const protocolOutputs = {
  typescript: {
    path: "packages/nessa-client/src/generated/protocol.ts",
    envKey: "NESSA_PROTOCOL_OUT",
  },
  typescriptCatalog: {
    path: "packages/nessa-client/src/generated/catalog.ts",
    envKey: "NESSA_PROTOCOL_CATALOG_TS_OUT",
  },
  rustCatalog: {
    path: "crates/nessa-protocol/src/protocol/generated_catalog.rs",
    envKey: "NESSA_PROTOCOL_CATALOG_RS_OUT",
  },
  rustTypes: {
    path: "crates/nessa-protocol/src/protocol/generated_types.rs",
    envKey: "NESSA_PROTOCOL_TYPES_RS_OUT",
  },
}

export const productOutputs = {
  surfaceCatalog: "protocol/product/surface-catalog.generated.json",
  nativeVault: "src-tauri/src/vault/application/contract.rs",
  pairingRust: `${pairingDirectory}/wire_values.rs`,
  pairingSchema: "protocol/product/pairing-values.generated.json",
  schema: "protocol/product/v1.json",
  typescript: "packages/nessa-client/src/generated/product.ts",
  answerShapes: "packages/nessa-client/src/generated/product-shapes.ts",
  rust: "crates/nessa-protocol/src/product/generated.rs",
  rustContract: "crates/nessa-protocol/src/product_contract/generated.rs",
}

export const sourceInputs = {
  pairingValues: `${pairingDirectory}/wire-values.json`,
  mcpLaunch: "crates/nessa-sdk/src/infrastructure/acp/sessions/config.rs",
  mcpServers: "crates/nessa-sdk/src/infrastructure/mcp/servers.rs",
  channel: "crates/nessa-conversation/src/domain/value_objects/channel.rs",
  relay: "crates/nessa-protocol/src/relay.rs",
  vmLifetime: "crates/nessa-conversation/src/domain/value_objects/vm_lifetime.rs",
  streamFact: "crates/nessa-sdk/src/infrastructure/session_storage/stream_fact.rs",
  recordSource: "crates/nessa-sdk/src/infrastructure/session_storage/record_source.rs",
  reviewLimits:
    "crates/nessa-sdk/src/domain/agent_execution/permissions/value_objects/review_limits.rs",
  questionLimits:
    "crates/nessa-sdk/src/domain/agent_execution/questions/value_objects/question.rs",
  planEvents: "crates/nessa-sdk/src/application/agent_execution/executions/events.rs",
  artifactAsk:
    "crates/nessa-sdk/src/domain/agent_execution/prompts/value_objects/artifact_ask.rs",
  artifactComments: "crates/nessa-conversation/src/domain/artifact_comments.rs",
}
