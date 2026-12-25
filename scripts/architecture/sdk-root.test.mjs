import assert from "node:assert/strict"
import test from "node:test"
import { SDK_AGENTS, SDK_ROOT, sdkRootFailures } from "./sdk-root.mjs"

const ROOT = `
use nessa_agent_domain::runner;
pub(crate) use nessa_agent_domain::runner as made;
pub use nessa_agent_engine::agent_execution::agents::Agent;
/// nessa_agent_domain::runner is not here.
pub mod sessions {
    pub use nessa_agent_domain::agent_execution::sessions::SessionId;
    pub use nessa_agent_engine::agent_execution::sessions::{SessionStorage, StorageError};
}
pub mod executions {
    pub use nessa_agent_domain::agent_execution::{executions::ExecutionId, ExecutionError};
}
#[cfg(feature = "acp")]
pub mod acp {
    pub use nessa_acp::{binding, vendors};
}
`
const ENGINE = [
  "crates/nessa-agent-engine/src/agent_execution/sessions/mod.rs",
  "use nessa_agent_ports::agent_execution::sessions::notes;\npub use nessa_agent_ports::agent_execution::sessions::{SessionStorage, StorageError};",
]
const CALLER = "crates/nessa-conversation/src/application/service.rs"
const failures = (source, path = CALLER) =>
  sdkRootFailures([[SDK_ROOT, ROOT], ENGINE, [path, source]])

test("[EMBED-020|test|offered] what our own crates use and the root offers is left alone", () => {
  for (const source of [
    "use nessa_agent_domain::agent_execution::sessions::SessionId;",
    "use nessa_agent_ports::agent_execution::sessions::{SessionStorage, StorageError as E};",
    "use nessa_agent_engine::agent_execution::sessions::StorageError;",
    "use nessa_agent_domain::agent_execution::ExecutionError;",
    "fn f(agent: &nessa_agent_engine::agent_execution::agents::Agent) {}",
    "use nessa_acp::vendors::claude::Claude;",
    "// nessa_agent_domain::runner::settle",
    'const LEVELS: &str = "nessa_agent_ports=warn";',
  ])
    assert.deepEqual(failures(source), [], source)
})

test("[EMBED-020|test|not-offered] a name the root doesn't offer is refused", () => {
  for (const source of [
    "use nessa_agent_domain::agent_execution::prompts::PromptText;",
    "use nessa_agent_ports::agent_execution::{sessions::StorageError, providers::AgentProvider};",
    "use nessa_agent_engine::agent_execution::agents::AttachmentWait;",
    "use nessa_agent_ports::agent_execution::sessions::notes::admit;",
    "use nessa_agent_ports::agent_execution::sessions::*;",
    "use nessa_agent_engine::agent_execution::sessions::*;",
    "use nessa_agent_domain::agent_execution::sessions::SessionName;",
    "use nessa_agent_ports::agent_execution;",
    "use nessa_agent_domain as domain;",
    "use nessa_agent_domain::agent_execution::sessions_of::Other;",
    "fn f() { nessa_acp::executions::run() }",
  ])
    assert.equal(failures(source).length, 1, source)
  assert.match(
    failures("use nessa_agent_domain::runner;")[0],
    /service\.rs: uses nessa_agent_domain::runner, which nessa-sdk's root doesn't offer/,
  )
})

test("[EMBED-020|test|not-offered] the crates behind the front, tests and a missing root", () => {
  const hidden = "use nessa_agent_domain::runner;"
  assert.deepEqual(failures(hidden, "crates/nessa-agent-engine/src/lib.rs"), [])
  assert.deepEqual(failures(hidden, "crates/nessa-gateway/tests/agents.rs"), [])
  assert.equal(sdkRootFailures([[CALLER, hidden]]).length, 1)
})

test("[EMBED-012|test|server-names] nessa-server names nessa-sdk and none of the crates behind it", () => {
  const server = "crates/nessa-server/src/composition/conversation.rs"
  assert.deepEqual(failures("use nessa_sdk::sessions::SessionId;", server), [])
  assert.match(
    failures("use nessa_agent_domain::agent_execution::sessions::SessionId;", server)[0],
    /conversation\.rs: uses nessa_agent_domain::\S+; nessa-server names it through nessa_sdk/,
  )
  assert.deepEqual(
    failures("use nessa_agent_domain::runner;", "crates/nessa-server/tests/runner.rs"),
    [],
  )
})

test("[EMBED-011|test|written-out] the root writes out every name it offers", () => {
  for (const use of [
    "pub use nessa_agent_domain::agent_execution::prompts::*;",
    "pub use nessa_agent_domain::agent_execution::{\n    prompts::*, ExecutionError,\n};",
    "pub use adapters::*;",
  ])
    assert.match(sdkRootFailures([[SDK_ROOT, use]])[0], /write each name out/, use)
  assert.deepEqual(sdkRootFailures([[SDK_ROOT, `${ROOT}use adapters::*;`]]), [])
})

test("[EMBED-011|test|agent-programs] the agent programs are written out in their own folder", () => {
  const root = [SDK_ROOT, "pub use adapters::vendors::*;"]
  assert.deepEqual(sdkRootFailures([root, [SDK_AGENTS, "pub use claude::Claude;"]]), [])
  assert.match(
    sdkRootFailures([root, [SDK_AGENTS, "pub use claude::*;"]])[0] ?? "",
    /vendors\/mod\.rs.*write each name out/,
  )
})

test("[EMBED-011|test|no-whole-module] the root offers no module of another crate whole", () => {
  const files = [["crates/nessa-agent-domain/src/agent_execution/prompts/mod.rs", ""]]
  for (const use of [
    "pub use nessa_agent_domain::agent_execution::prompts;",
    "pub use nessa_agent_domain::agent_execution::prompts as words;",
    "pub use nessa_agent_domain::agent_execution::{self};",
    "pub use nessa_agent_domain;",
  ])
    assert.match(
      sdkRootFailures([[SDK_ROOT, use], ...files])[0] ?? "",
      /write each name out/,
      use,
    )
  assert.deepEqual(
    sdkRootFailures([
      [SDK_ROOT, "pub use nessa_acp::{binding, vendors};"],
      ["crates/nessa-acp/src/vendors/mod.rs", ""],
    ]),
    [],
  )
})
