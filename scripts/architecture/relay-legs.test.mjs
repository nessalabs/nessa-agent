import assert from "node:assert/strict"
import test from "node:test"
import { relayLegViolations } from "./relay-legs.mjs"

const writes =
  "async fn leg(s: &mut S) { write_frame(s, RelayFrame::Connect { key }).await?; }"
const matches =
  "fn serve(f: RelayFrame) { match f { RelayFrame::Connect { key } => connect(key), _ => {} } }"

test("a relay Connect written outside the shared join is refused", () => {
  assert.equal(
    relayLegViolations("crates/nessa-gateway/src/guest_bridge/infrastructure.rs", writes)
      .length,
    1,
  )
})

test("the shared join and test code may write it", () => {
  assert.deepEqual(
    relayLegViolations("crates/nessa-protocol/src/relay/wire.rs", writes),
    [],
  )
  assert.deepEqual(
    relayLegViolations("crates/nessa-gateway/src/relay/fake.rs", writes, true),
    [],
  )
})

test("a test module inside a product file may write it", () => {
  const source = `fn product() {}\n#[cfg(test)]\nmod tests {\n  ${writes}\n}\n`
  assert.deepEqual(
    relayLegViolations("crates/nessa-client-core/src/retained/joined_status.rs", source),
    [],
  )
})

test("the relay serving a Connect it read is no reader leg", () => {
  assert.deepEqual(
    relayLegViolations("crates/nessa-gateway/src/relay/application.rs", matches),
    [],
  )
})
