import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { after, before, describe, it } from "node:test"
import { realTimer } from "../../src/time.ts"
import { refusalCode } from "../group-turns.ts"
import {
  DEFAULT_SANDBOX_IMAGE,
  openAwsEmulator,
  type AwsEmulatorHandle,
} from "./harness.ts"
import { decodeEc2UserData, parseXmlTag } from "./protocol.ts"

const SMOKE_MODEL_TURN = {
  steps: [
    { do: "model", stream: true, save: "smoke" },
    { do: "credential", save: "token" },
    {
      do: "text",
      chunks: [
        "Egress smoke answered: ",
        "status=${smoke.status} provider=${smoke.responseId} token=${token}",
      ],
    },
    { do: "end" },
  ],
}

describe("AWS emulator end-to-end", () => {
  let aws: AwsEmulatorHandle
  const runTag = randomUUID().slice(0, 8)

  before(async () => {
    aws = await openAwsEmulator()
  })

  after(async () => {
    await aws?.close()
  })

  it("teams sharing, role permissions, and member removal on emulated RDS, KMS, and Cognito", async () => {
    await aws.withGateway(
      {
        mode: "rds",
        agents: ["claude"],
      },
      async (gw) => {
        const mockClaude = gw.agents.claude
        assert.ok(mockClaude, "mock claude agent configured")

        const admin = await gw.signInAdmin()
        const bob = await gw.inviteAndSignIn(admin, `bob-${runTag}@nessa.test`, {
          role: "member",
          displayName: "Bob",
        })
        const carol = await gw.inviteAndSignIn(admin, `carol-${runTag}@nessa.test`, {
          role: "member",
          displayName: "Carol",
        })

        const project = await gw.createTeamProject(admin, {
          name: "Platform Team",
          members: [admin, bob, carol],
          agent: mockClaude,
          projectName: "Launchpad",
          account: "platform-team",
        })

        const chat = await admin.client.conversation.create({
          requestId: `chat-${randomUUID()}`,
          agent: "claude",
          model: project.model,
        })
        const chatId = chat.conversationId
        const resource = { kind: "conversation" as const, id: chatId }
        const bobSubject = { kind: "person" as const, id: bob.principalId }
        const carolSubject = { kind: "person" as const, id: carol.principalId }

        await gw.reply(
          admin,
          mockClaude,
          chatId,
          "Draft the launch checklist",
          "Checklist drafted for team review.",
        )

        const bobBeforeShare = await bob.client.conversation.list()
        assert.ok(
          !bobBeforeShare.conversations.some((each) => each.conversationId === chatId),
          "unshared chat is hidden from bob",
        )
        assert.equal(
          await refusalCode(bob.client.conversation.read(chatId)),
          "conversation_not_found",
          "bob cannot read an unshared chat",
        )

        const readShare = await admin.client.shares.grant({
          requestId: `share-read-${randomUUID()}`,
          resource,
          subject: bobSubject,
          access: "read",
        })
        assert.ok(
          readShare.revision !== undefined && readShare.revision > 0,
          "read share created with positive revision",
        )
        assert.equal(
          (await bob.client.conversation.read(chatId)).conversationId,
          chatId,
          "bob can read chat after read grant",
        )
        assert.equal(
          await refusalCode(
            bob.client.conversation.message(
              chatId,
              "Viewers should not be able to comment",
              "record_only",
              { requestId: `comment-denied-${randomUUID()}` },
            ),
          ),
          "forbidden",
          "reader cannot comment",
        )
        assert.equal(
          await refusalCode(
            bob.client.conversation.submit(
              bob.client.conversation.prepare(chatId, "Readers cannot send turns"),
            ),
          ),
          "forbidden",
          "reader cannot submit turns",
        )

        const commentShare = await admin.client.shares.grant({
          requestId: `share-comment-${randomUUID()}`,
          resource,
          subject: bobSubject,
          access: "comment",
          expectedRevision: readShare.revision,
        })
        assert.ok(
          commentShare.revision !== undefined &&
            readShare.revision !== undefined &&
            commentShare.revision > readShare.revision,
          "comment share advances share revision",
        )
        await bob.client.conversation.message(
          chatId,
          "Looks good from Bob!",
          "record_only",
          { requestId: `comment-ok-${randomUUID()}` },
        )
        const afterComment = await admin.client.conversation.read(chatId)
        assert.ok(
          afterComment.notes.some((each) => each.text === "Looks good from Bob!"),
          "admin sees bob's comment note",
        )
        assert.equal(
          await refusalCode(
            bob.client.conversation.submit(
              bob.client.conversation.prepare(chatId, "Commenters cannot send turns"),
            ),
          ),
          "forbidden",
          "commenter cannot submit turns",
        )

        const useShare = await admin.client.shares.grant({
          requestId: `share-use-${randomUUID()}`,
          resource,
          subject: bobSubject,
          access: "use",
          expectedRevision: commentShare.revision,
        })
        assert.ok(
          useShare.revision !== undefined &&
            commentShare.revision !== undefined &&
            useShare.revision > commentShare.revision,
          "use share advances share revision",
        )
        await gw.reply(
          bob,
          mockClaude,
          chatId,
          "Bob follow-up question",
          "Answered Bob's follow-up in the shared chat.",
        )
        const transcript = await admin.client.conversation.read(chatId)
        assert.ok(
          transcript.messages.some((each) => each.userText === "Bob follow-up question"),
          "admin sees bob's shared turn",
        )

        await admin.client.shares.grant({
          requestId: `share-carol-${randomUUID()}`,
          resource,
          subject: carolSubject,
          access: "read",
        })
        assert.equal(
          (await carol.client.conversation.read(chatId)).conversationId,
          chatId,
          "carol can read chat with read grant",
        )
        await admin.client.shares.revoke({
          requestId: `revoke-carol-${randomUUID()}`,
          resource,
          subject: carolSubject,
        })
        assert.equal(
          await refusalCode(carol.client.conversation.read(chatId)),
          "conversation_not_found",
          "carol loses read access after share.revoke",
        )

        const bobClose = bob.waitClose(20_000)
        await admin.client.people.remove(bob.principalId)
        const closed = await bobClose
        assert.ok(
          closed.code !== undefined || closed.reason !== undefined,
          "bob's socket closed with close status after person.remove",
        )
        await assert.rejects(
          () => gw.connectWithToken(bob.token, "bob-reconnect-after-remove"),
          "removed member cannot reconnect with prior Cognito token",
        )
        await admin.close()
        await carol.close()
      },
    )
  })

  it("S3 snapshot bucket, EC2 sandbox launch template, and EC2-composed gateway run against the deployed stack", async () => {
    const bucket = aws.outputs.get("BlobBucketName") ?? ""
    const prefix = aws.outputs.get("BlobPrefix") ?? ""
    assert.ok(bucket, "BlobBucketName stack output is present")
    const probeKey = `${prefix}sandbox-snapshots/emulator-probe.txt`
    const payload = `snapshot-probe-${randomUUID()}`

    await aws.awsS3("PUT", `/${bucket}/${probeKey}`, payload)
    const fetched = await aws.awsS3("GET", `/${bucket}/${probeKey}`)
    assert.equal(fetched, payload, "S3 snapshot bucket round-trips payload")
    await aws.awsS3("DELETE", `/${bucket}/${probeKey}`)

    const gatewayInstanceId = aws.outputs.get("GatewayInstanceId") ?? ""
    assert.ok(gatewayInstanceId, "GatewayInstanceId stack output is present")
    const userDataXml = await aws.awsQuery("ec2", {
      Action: "DescribeInstanceAttribute",
      Version: "2016-11-15",
      InstanceId: gatewayInstanceId,
      Attribute: "userData",
    })
    const rawUserData = parseXmlTag(userDataXml, "value")
    assert.ok(rawUserData, "gateway EC2 instance returned userData")
    const decoded = decodeEc2UserData(rawUserData)
    assert.ok(
      decoded.includes("#!/bin/sh") || decoded.includes("#!/bin/bash"),
      "decoded gateway userData is a shell boot script",
    )
    assert.ok(
      decoded.includes("nessa deployment check"),
      "decoded gateway boot script runs nessa deployment check",
    )

    const ltId = aws.outputs.get("SandboxLaunchTemplateId") ?? ""
    const ltVersion = aws.outputs.get("SandboxLaunchTemplateVersion") ?? "1"
    const subnetId = (aws.outputs.get("PrivateSubnetIds") ?? "").split(",")[0] ?? ""
    assert.ok(subnetId, "PrivateSubnetIds stack output contains a subnet")
    const runXml = await aws.awsQuery("ec2", {
      Action: "RunInstances",
      Version: "2016-11-15",
      ImageId: "ami-12345678",
      InstanceType: "t4g.small",
      SubnetId: subnetId,
      "LaunchTemplate.LaunchTemplateId": ltId,
      "LaunchTemplate.Version": ltVersion,
      MinCount: "1",
      MaxCount: "1",
    })
    const instanceId = parseXmlTag(runXml, "instanceId")
    assert.ok(instanceId, "EC2 RunInstances returned an instanceId")
    await aws.awsQuery("ec2", {
      Action: "TerminateInstances",
      Version: "2016-11-15",
      "InstanceId.1": instanceId,
    })

    await aws.withGateway(
      {
        mode: "rds",
        sandboxImage: DEFAULT_SANDBOX_IMAGE,
      },
      async (gw) => {
        const admin = await gw.signInAdmin()
        const session = await admin.client.auth.session()
        assert.equal(session.principalId, admin.principalId)
        await admin.close()
      },
    )
  })

  it("team budgets, egress proxy attribution, and usage ledger with Floci Cognito", async () => {
    await aws.withGateway(
      {
        mode: "local-ledger",
        agents: ["codex"],
      },
      async (gw) => {
        const mockCodex = gw.agents.codex
        assert.ok(mockCodex, "mock codex agent configured")

        const admin = await gw.signInAdmin()
        const dave = await gw.inviteAndSignIn(admin, `dave-${runTag}@nessa.test`, {
          role: "member",
          displayName: "Dave",
        })
        const project = await gw.createTeamProject(admin, {
          name: "Budget Team",
          members: [admin, dave],
          agent: mockCodex,
          projectName: "Budget Lab",
          account: "platform-team-egress",
        })

        const chat = await admin.client.conversation.create({
          requestId: `budget-chat-${randomUUID()}`,
          channelId: project.channelId,
          agent: "codex",
          model: project.model,
        })
        const chatId = chat.conversationId
        await admin.client.team.setProfile(chatId, project.profileId)
        const teamScope = { kind: "team" as const, id: project.groupId }

        const initialBudgets = await admin.client.budgets.list()
        const tightBudget = await admin.client.budgets.set(
          `budget-tight-${randomUUID()}`,
          initialBudgets.revision,
          teamScope,
          "day",
          1,
        )
        assert.equal(
          await refusalCode(
            dave.client.budgets.set(
              `budget-denied-${randomUUID()}`,
              tightBudget.revision,
              teamScope,
              "month",
              1,
            ),
          ),
          "forbidden",
          "non-admin member cannot mutate budgets",
        )

        const callsBeforeBlock = aws.modelProvider.seen().length
        const blockedPrompt = "Turn blocked by tight team day budget"
        await mockCodex.queueTurn(SMOKE_MODEL_TURN)
        await admin.client.conversation.submit(
          admin.client.conversation.prepare(chatId, blockedPrompt),
        )
        const blockedStatus = await gw.settle(admin, chatId, blockedPrompt)
        assert.ok(
          blockedStatus === "failed" || blockedStatus === "cancelled",
          `expected budget-exhausted turn to fail or cancel, got ${String(blockedStatus)}`,
        )
        const blockedView = await admin.client.conversation.read(chatId)
        const blockedTurn = blockedView.messages.find(
          (each) => each.userText === blockedPrompt,
        ) as
          | {
              readonly budgetExhausted?: {
                readonly scope: string
                readonly period: string
              }
            }
          | undefined
        assert.equal(blockedTurn?.budgetExhausted?.scope, "team")
        assert.equal(blockedTurn?.budgetExhausted?.period, "day")
        assert.equal(
          aws.modelProvider.seen().length,
          callsBeforeBlock,
          "budget-exhausted turn never reached the model provider",
        )

        await admin.client.budgets.set(
          `budget-raised-${randomUUID()}`,
          tightBudget.revision,
          teamScope,
          "day",
          100_000_000,
        )

        const allowedPrompt = "Turn allowed after raising team day budget"
        await mockCodex.queueTurn(SMOKE_MODEL_TURN)
        await admin.client.conversation.submit(
          admin.client.conversation.prepare(chatId, allowedPrompt),
        )
        assert.equal(await gw.settle(admin, chatId, allowedPrompt), "completed")
        const allowedView = await admin.client.conversation.read(chatId)
        const allowedTurn = allowedView.messages.find(
          (each) => each.userText === allowedPrompt,
        )
        assert.ok(
          JSON.stringify(allowedTurn?.parts ?? []).includes("status=200"),
          "turn received HTTP 200 through gateway egress proxy",
        )
        assert.ok(
          aws.modelProvider
            .seen()
            .some(
              (record) =>
                record.credential === "known" &&
                record.account === "platform-team-egress",
            ),
          "egress proxy authenticated upstream call with team OpenAI key",
        )

        const nowMs = realTimer().wallNow?.() ?? 0
        const now = new Date(nowMs)
        const from = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 1))
          .toISOString()
          .slice(0, 10)
        const to = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() + 1, 1))
          .toISOString()
          .slice(0, 10)
        const summary = await admin.client.usage.summary({
          from,
          to,
          by: "organization",
        })
        assert.equal(typeof summary.total.costMicros, "number")
        const ledger = await admin.client.budgets.usage()
        assert.ok(
          ledger.rows.length > 0,
          "modelUsage.list recorded the completed egress call",
        )
        await admin.close()
        await dave.close()
      },
    )
  })
})
