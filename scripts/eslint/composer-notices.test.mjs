import test from "node:test"
import { RuleTester } from "eslint"
import tseslint from "typescript-eslint"

import { composerNotices } from "./composer-notices.mjs"

const tester = new RuleTester({
  languageOptions: {
    parser: tseslint.parser,
    ecmaVersion: "latest",
    sourceType: "module",
    parserOptions: { ecmaFeatures: { jsx: true } },
  },
})

const composer = (children) => `
export function App() {
  return (
    <div className="nessa-composer" hidden={update.viewing || undefined}>
      ${children}
    </div>
  )
}
`

const shipped = composer(`
  <ComposerNotices
    link={link.notice ? <AgentNotification title={link.notice.title} /> : null}
    attachments={<AttachmentNotices refusal={attachments.refusal} />}
    conversation={<ConversationNotification conversation={chat.active} />}
  />
  <ConversationQueue conversation={chat.active} />
  {generating && <ComposerDeliveryMode value={chat.deliveryMode} />}
  <PillComposer key={chat.active.id} />
`)

const run = (cases) => tester.run("composer-notices", composerNotices, cases)

test("the shape that ships is allowed", () => {
  run({ valid: [shipped], invalid: [] })
})

test("valid code that used to disarm a bracket count is still valid", () => {
  run({
    valid: [
      composer(`
        <ComposerNotices
          link={
            <>
              <AgentNotification title="One" />
              <AgentNotification title="Two" />
            </>
          }
        />
        <ConversationQueue count={waiting.length} />
        {generating && files.length < 3 && <ComposerDeliveryMode />}
        <PillComposer onDone={useMemo<Ref<Item>>(() => done, [])} />
      `),
      composer(`
        {/* A notice would go in <ComposerNotices>, never <AgentNotification> here. */}
        <ComposerNotices link={null} />
        <ConversationQueue />
        {generating && <ComposerDeliveryMode />}
        <PillComposer placeholder="a < b, </div>" />
      `),
    ],
    invalid: [],
  })
})

test("a notice pasted in beside the box is caught twice", () => {
  run({
    valid: [],
    invalid: [
      {
        code: composer(`
          <ComposerNotices link={null} />
          <AgentNotification title="Something else" />
          <ConversationQueue />
          {generating && <ComposerDeliveryMode />}
          <PillComposer />
        `),
        errors: [{ messageId: "layout" }, { messageId: "outside" }],
      },
    ],
  })
})

test("a fragment in the pill cannot end the scan and let a notice through", () => {
  run({
    valid: [],
    invalid: [
      {
        code: composer(`
          <ComposerNotices link={null} />
          <ConversationQueue />
          {generating && <ComposerDeliveryMode />}
          <PillComposer>
            <>
              <AttachmentTile />
              <AttachmentTile />
            </>
          </PillComposer>
          <AgentNotification title="Slipped past" />
        `),
        errors: [{ messageId: "layout" }, { messageId: "outside" }],
      },
    ],
  })
})

test("a notice handed to another child that renders it is still outside the box", () => {
  run({
    valid: [],
    invalid: [
      {
        code: composer(`
          <ComposerNotices link={null} />
          <ConversationQueue banner={<AgentNotification title="Hidden here" />} />
          {generating && <ComposerDeliveryMode />}
          <PillComposer />
        `),
        errors: [{ messageId: "outside" }],
      },
    ],
  })
})

test("reordering the composer's children is a change to the budget", () => {
  run({
    valid: [],
    invalid: [
      {
        code: composer(`
          <ConversationQueue />
          <ComposerNotices link={null} />
          {generating && <ComposerDeliveryMode />}
          <PillComposer />
        `),
        errors: [{ messageId: "layout" }],
      },
      {
        code: composer(`
          <ComposerNotices link={null} />
          <div className="extra-row" />
          <ConversationQueue />
          {generating && <ComposerDeliveryMode />}
          <PillComposer />
        `),
        errors: [{ messageId: "layout" }],
      },
    ],
  })
})

test("a renamed composer element fails loudly rather than passing empty", () => {
  run({
    valid: [],
    invalid: [
      {
        code: `export const App = () => <div className="nessa-composer-pane"><PillComposer /></div>`,
        errors: [{ messageId: "missing" }],
      },
    ],
  })
})
