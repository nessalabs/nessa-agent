import assert from "node:assert/strict"
import test from "node:test"
import { cloudAddressViolations } from "./cloud-address.mjs"

const found = (path, source, isTest) =>
  cloudAddressViolations(path, source, isTest).length
const publish = "crates/nessa-publish/src/infrastructure/wire.rs"
const composition = "crates/nessa-server/src/composition/nessa_cloud.rs"
const asked = 'let page = "/_api/v1/pages";'

test("only the client and its contract name the host or its paths", () => {
  for (const source of [asked, 'const HOST: &str = "https://api.nessalabs.ai";']) {
    assert.equal(found(publish, source), 1, source)
    assert.equal(found("src/desktop/publish/adapters/wire.ts", source), 1, source)
    assert.equal(found("crates/nessa-cloud-client/src/domain/request.rs", source), 0)
    assert.equal(found("crates/nessa-cloud-contract/generated/types.rs", source), 0)
  }
})

test("only the composition tells the client where the service is", () => {
  const reads = "let to = ServiceAddress::read(config.service_url.as_str());"
  assert.equal(found(publish, reads), 1)
  assert.equal(found(composition, reads), 0)
  assert.equal(found(publish, "use nessa_cloud_client::ServiceAddress as To;"), 1)
  assert.equal(found(publish, "let other_service_url = 1;"), 0)
})

test("what calls the service through the client never sends by itself", () => {
  const sends = "let answer = reqwest::Client::new();"
  assert.equal(found(publish, sends), 1)
  const cloud = "crates/nessa-gateway-cloud/src/nessa_cloud"
  assert.equal(found("crates/nessa-client-core/src/nessa_cloud/calls.rs", sends), 1)
  assert.equal(found(publish, "TcpStream::connect(to)"), 1)
  const page = "crates/nessa-gateway-cloud/src/methods/somewhere.rs"
  const route = "use nessa_cloud_contract::{Account, READ_ACCOUNT};"
  assert.equal(found(page, `${route} ${sends}`), 1)
  assert.equal(found(page, route), 0)
  assert.equal(found(page, `use nessa_cloud_contract::Account; ${sends}`), 0)
  assert.equal(found(`${cloud}/usage/infrastructure.rs`, sends), 1)
  assert.equal(found(`${cloud}/webhooks/infrastructure/cloud_inbox.rs`, sends), 1)
  assert.equal(found("crates/nessa-gateway/src/github_relay/transport.rs", sends), 0)
})

test("test code, sample data and words in comments may say it", () => {
  assert.equal(found(publish, asked, true), 0)
  assert.equal(found(publish, `#[cfg(test)]\nmod tests { fn a() { ${asked} } }`), 0)
  assert.equal(found("src/desktop/settings/fixture/preview.tsx", asked), 0)
  assert.equal(found("src/desktop/settings/ui/webhooks-tab.tsx", asked), 1)
  for (const shown of [
    "<code>https://api.nessalabs.ai/x</code>",
    'const A: &str = r#"{"url":"https://api.nessalabs.ai/x"}"#;',
    'const q = /"/; const u = "https://api.nessalabs.ai/x"',
  ])
    assert.equal(found("src/desktop/settings/ui/a.tsx", shown), 1, shown)
  assert.equal(found(publish, "// asks /_api/v1/pages"), 0)
  assert.equal(found(publish, "/* reqwest::Client */"), 0)
})
