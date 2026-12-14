import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import test from "node:test"
import { repoRoot } from "../src/capabilities.ts"
import {
  buildDatabaseUrl,
  buildGatewayEnvironment,
  canonicalizeLoopbackEndpoint,
  decodeEc2UserData,
  decodeXmlEntities,
  extractHtmlForm,
  parseStackOutputs,
  parseStackStatus,
  parseXmlTag,
  REQUIRED_STACK_OUTPUTS,
  signAwsRequest,
} from "./aws-emulator/protocol.ts"

test("signAwsRequest matches exact SigV4 test vector and collapses header whitespace", () => {
  const headers = signAwsRequest({
    method: "POST",
    url: "http://127.0.0.1:4566/",
    region: "us-east-1",
    service: "cloudformation",
    accessKey: "AKIAIOSFODNN7EXAMPLE",
    secretKey: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
    headers: { "content-type": "  application/x-www-form-urlencoded  " },
    body: "Action=DescribeStacks&Version=2010-05-15",
    now: new Date("2026-12-13T00:00:00.000Z"),
  })
  assert.equal(Object.getPrototypeOf(headers), null)
  assert.equal(headers["x-amz-date"], "20261213T000000Z")
  assert.equal(
    headers.authorization,
    "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20261213/us-east-1/cloudformation/aws4_request, SignedHeaders=content-type;host;x-amz-content-sha256;x-amz-date, Signature=09a847aef460facebcea04d76b63d658c00b896cb2237dd96eacbb823ee07bce",
  )

  const withToken = signAwsRequest({
    method: "GET",
    url: "http://127.0.0.1:4566/bucket/key",
    region: "us-east-1",
    service: "s3",
    accessKey: "AKIAIOSFODNN7EXAMPLE",
    secretKey: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
    sessionToken: "tok   val",
    now: new Date("2026-12-13T00:00:00.000Z"),
  })
  assert.equal(withToken["x-amz-security-token"], "tok val")
  assert.ok(withToken.authorization.includes("x-amz-security-token"))
})

test("XML helpers handle entities, attributes, namespaces, and reject duplicate outputs", () => {
  assert.equal(decodeXmlEntities("a&amp;b&#39;c&#x2F;d&lt;e&gt;"), "a&b'c/d<e>")
  assert.equal(decodeXmlEntities("&#99999999; &#x110000;"), "&#99999999; &#x110000;")
  assert.equal(
    parseXmlTag('<ns:value encoding="base64">hello&#39;world</ns:value>', "value"),
    "hello'world",
  )
  const xml = `
    <DescribeStacksResponse>
      <DescribeStacksResult>
        <Stacks>
          <member>
            <StackStatus>CREATE_COMPLETE</StackStatus>
            <Outputs>
              <member>
                <OutputKey>UserPoolId</OutputKey>
                <OutputValue>us-east-1_Pool123</OutputValue>
              </member>
              <member>
                <OutputKey>BlobPrefix</OutputKey>
                <OutputValue>d_nessa/</OutputValue>
              </member>
              <member>
                <OutputKey>LiteralEntity</OutputKey>
                <OutputValue>a&amp;lt;b</OutputValue>
              </member>
              <member>
                <OutputKey>EscapedTag</OutputKey>
                <OutputValue>foo&lt;/OutputValue&gt;bar</OutputValue>
              </member>
            </Outputs>
          </member>
        </Stacks>
      </DescribeStacksResult>
    </DescribeStacksResponse>
  `
  assert.equal(parseStackStatus(xml), "CREATE_COMPLETE")
  const outputs = parseStackOutputs(xml)
  assert.equal(outputs.get("UserPoolId"), "us-east-1_Pool123")
  assert.equal(outputs.get("BlobPrefix"), "d_nessa/")
  assert.equal(outputs.get("LiteralEntity"), "a&lt;b")
  assert.equal(outputs.get("EscapedTag"), "foo</OutputValue>bar")

  const duplicate = `
    <Outputs>
      <member><OutputKey>Region</OutputKey><OutputValue>us-east-1</OutputValue></member>
      <member><OutputKey>Region</OutputKey><OutputValue>us-west-2</OutputValue></member>
    </Outputs>
  `
  assert.throws(
    () => parseStackOutputs(duplicate),
    /duplicate CloudFormation output key: Region/,
  )
})

test("decodeEc2UserData unwraps plain, single/double base64, sh scripts, and MIME base64 parts", () => {
  const plain = "#!/bin/sh\necho ok\n"
  const encoded = Buffer.from(plain, "utf8").toString("base64")
  const doubleEncoded = Buffer.from(encoded, "utf8").toString("base64")
  assert.equal(decodeEc2UserData(plain), plain)
  assert.equal(decodeEc2UserData(encoded), plain)
  assert.equal(decodeEc2UserData(doubleEncoded), plain)

  const script = "#!/bin/bash\nNESSA_IDENTITY_PROVIDER=cognito\n"
  const multipart = [
    'Content-Type: multipart/mixed; boundary="sep"',
    "",
    "--sep",
    'Content-Type: text/x-shellscript; charset="utf-8"',
    "Content-Transfer-Encoding: base64",
    'Content-Disposition: attachment; filename="boot.sh"',
    "",
    Buffer.from(script, "utf8").toString("base64"),
    "--sep--",
  ].join("\n")
  const decoded = decodeEc2UserData(Buffer.from(multipart, "utf8").toString("base64"))
  assert.ok(decoded.includes("NESSA_IDENTITY_PROVIDER=cognito"))
})

test("extractHtmlForm decodes quoted attributes and HTML entities", () => {
  const html = `<form action='/cognito-idp/login?a=1&amp;b=2'><input name='client_id' value="c&amp;1"><input name="state" value='s&#39;2'></form>`
  const parsed = extractHtmlForm(html)
  assert.equal(parsed.action, "/cognito-idp/login?a=1&b=2")
  assert.equal(parsed.fields.get("client_id"), "c&1")
  assert.equal(parsed.fields.get("state"), "s'2")
})

test("buildDatabaseUrl handles IPv4, default port, and IPv6 hosts", () => {
  assert.equal(
    buildDatabaseUrl({
      username: "nessa",
      password: "p@ss/word",
      endpoint: "127.0.0.1:5432",
    }),
    "postgres://nessa:p%40ss%2Fword@127.0.0.1:5432/nessa?sslmode=prefer",
  )
  assert.equal(
    buildDatabaseUrl({ username: "nessa", password: "pw", endpoint: "db.internal" }),
    "postgres://nessa:pw@db.internal:5432/nessa?sslmode=prefer",
  )
  assert.equal(
    buildDatabaseUrl({ username: "nessa", password: "pw", endpoint: "::1" }),
    "postgres://nessa:pw@[::1]:5432/nessa?sslmode=prefer",
  )
  assert.equal(
    buildDatabaseUrl({ username: "nessa", password: "pw", endpoint: "[::1]:7001" }),
    "postgres://nessa:pw@[::1]:7001/nessa?sslmode=prefer",
  )
})

test("buildGatewayEnvironment canonicalizes AWS_ENDPOINT_URL and matches CDK template outputs", () => {
  const template = JSON.parse(
    readFileSync(join(repoRoot, "deploy/aws/cdk/template/nessa.template.json"), "utf8"),
  ) as { readonly Outputs: Record<string, unknown> }
  for (const key of REQUIRED_STACK_OUTPUTS) {
    assert.ok(
      Object.hasOwn(template.Outputs, key),
      `committed CDK template declares required output ${key}`,
    )
  }

  const outputs = new Map<string, string>([
    ["GatewayDeployment", "nessa"],
    ["GatewayInstanceId", "i-0123456789abcdef0"],
    ["Region", "us-east-1"],
    ["UserPoolId", "us-east-1_TestPool0"],
    ["UserPoolClientId", "client123"],
    ["BlobBucketName", "nessa-blobs"],
    ["BlobPrefix", "d_nessa/"],
    ["CellKeyArn", "arn:aws:kms:us-east-1:000000000000:key/cell"],
    ["OrganizationKeyArn", "arn:aws:kms:us-east-1:000000000000:key/org"],
    ["DatabaseEndpoint", "127.0.0.1:5432"],
    ["DatabaseSecretArn", "arn:aws:secretsmanager:us-east-1:000000000000:secret:db"],
    ["SandboxLaunchTemplateId", "lt-012345"],
    ["SandboxLaunchTemplateVersion", "1"],
    ["PrivateSubnetIds", "subnet-1,subnet-2"],
  ])
  const env = buildGatewayEnvironment({
    endpoint: "http://LOCALHOST:4566/",
    outputs,
    databaseUrl: buildDatabaseUrl({
      username: "nessa",
      password: "pw",
      endpoint: "127.0.0.1:5432",
    }),
    dataDir: "/tmp/data",
    workloadDir: "/tmp/workload",
    port: 7420,
    accessKey: "test",
    secretKey: "test",
    sandboxImage: `nessa/sandbox@sha256:${"a".repeat(64)}`,
  })
  assert.equal(env.AWS_ENDPOINT_URL, "http://localhost:4566")
  assert.equal(env.NESSA_IDENTITY_ISSUER, "http://localhost:4566/us-east-1_TestPool0")
  assert.equal(Object.hasOwn(env, "NESSA_PUBLIC_ORIGIN"), false)
  assert.equal(Object.hasOwn(env, "NESSA_KMS_ENDPOINT"), false)
  assert.equal(Object.hasOwn(env, "NESSA_EC2_ENDPOINT"), false)
  assert.equal(Object.hasOwn(env, "NESSA_BLOB_ENDPOINT"), false)
  assert.equal(Object.hasOwn(env, "NESSA_IDENTITY_API_URL"), false)

  assert.throws(
    () =>
      buildGatewayEnvironment({
        endpoint: "http://127.0.0.1:4566",
        outputs,
        dataDir: "/tmp/local",
        port: 7421,
        accessKey: "test",
        secretKey: "test",
        identityProvider: "oidc",
      }),
    /firstAdmin/,
  )

  const oidcEnv = buildGatewayEnvironment({
    endpoint: "http://127.0.0.1:4566",
    outputs,
    dataDir: "/tmp/local",
    port: 7421,
    accessKey: "test",
    secretKey: "test",
    identityProvider: "oidc",
    firstAdmin: "admin@nessa.test",
  })
  assert.equal(oidcEnv.NESSA_IDENTITY_PROVIDER, "oidc")
  assert.equal(oidcEnv.NESSA_IDENTITY_SCOPES, "openid profile email")
  assert.equal(oidcEnv.NESSA_IDENTITY_MEMBERS, "roster")
  assert.equal(oidcEnv.NESSA_IDENTITY_FIRST_ADMIN, "admin@nessa.test")
  assert.equal(Object.hasOwn(oidcEnv, "NESSA_IDENTITY_USER_POOL_ID"), false)
  assert.equal(Object.hasOwn(oidcEnv, "NESSA_IDENTITY_ADMIN_ROLE"), false)
  assert.equal(Object.hasOwn(oidcEnv, "NESSA_DEPLOYMENT_DATABASE_URL"), false)
  assert.equal(Object.hasOwn(oidcEnv, "NESSA_SANDBOX_PROVIDER"), false)

  assert.throws(
    () =>
      buildGatewayEnvironment({
        endpoint: "http://127.0.0.1:4566",
        outputs,
        databaseUrl: "postgres://nessa:pw@127.0.0.1:5432/nessa?sslmode=disable",
        dataDir: "/tmp/no-workload",
        port: 7423,
        accessKey: "test",
        secretKey: "test",
      }),
    /workloadDir/,
  )

  const sandboxWithoutDb = buildGatewayEnvironment({
    endpoint: "http://127.0.0.1:4566",
    outputs,
    dataDir: "/tmp/sandbox-only",
    port: 7422,
    accessKey: "test",
    secretKey: "test",
    sandboxImage: `nessa/sandbox@sha256:${"b".repeat(64)}`,
  })
  assert.equal(sandboxWithoutDb.NESSA_SANDBOX_PROVIDER, "ec2")
  assert.equal(sandboxWithoutDb.NESSA_BLOB_REGION, "us-east-1")
  assert.equal(sandboxWithoutDb.NESSA_BLOB_BUCKET, "nessa-blobs")
  assert.equal(sandboxWithoutDb.NESSA_BLOB_PREFIX, "d_nessa/")
})

test("canonicalizeLoopbackEndpoint accepts loopback http/https origins and refuses everything else", () => {
  assert.equal(
    canonicalizeLoopbackEndpoint("http://127.0.0.1:4566/"),
    "http://127.0.0.1:4566",
  )
  assert.equal(
    canonicalizeLoopbackEndpoint("HTTPS://LOCALHOST:8443"),
    "https://localhost:8443",
  )
  assert.equal(canonicalizeLoopbackEndpoint("http://[::1]:4566"), "http://[::1]:4566")
  for (const bad of [
    "",
    "https://cloudformation.us-east-1.amazonaws.com",
    "http://10.0.0.5:4566",
    "http://127.0.0.2:4566",
    "http://127.0.0.1:0",
    "http://localhost:",
    "http://@127.0.0.1:4566",
    "http://user@127.0.0.1:4566",
    "http://127.0.0.1:4566/path",
    "http://127.0.0.1:4566?q=1",
    "http://127.0.0.1:4566?",
    "http://127.0.0.1:4566#frag",
    "http://127.0.0.1:4566#",
    "http://127.0.0.1:?",
    "ws://127.0.0.1:4566",
  ]) {
    assert.throws(() => canonicalizeLoopbackEndpoint(bad), /AWS_ENDPOINT_URL/, bad)
  }
})
