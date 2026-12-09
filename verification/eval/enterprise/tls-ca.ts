import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { systemProcesses } from "../src/index.ts"

const SYSTEM_BUNDLES = [
  "/etc/ssl/certs/ca-certificates.crt",
  "/etc/pki/tls/certs/ca-bundle.crt",
  "/etc/ssl/cert.pem",
]

export type TlsAuthority = {
  readonly ca: Buffer
  readonly key: Buffer
  readonly cert: Buffer
  readonly bundlePath: string
}

export function createTlsAuthority(
  directory: string,
  options: { readonly name: string; readonly alt: string },
): TlsAuthority {
  const processes = systemProcesses()
  const openssl = (args: readonly string[]) => {
    const result = processes.run("openssl", args, {}, "eval-tls-ca")
    if (result.status !== 0) {
      throw new Error(`openssl ${args[0] ?? ""} failed: ${result.stderr}`)
    }
  }
  const caKey = join(directory, "ca.key")
  const caPem = join(directory, "ca.pem")
  const caSerial = join(directory, "ca.srl")
  const keyPem = join(directory, "key.pem")
  const leafCsr = join(directory, "leaf.csr")
  const leafExt = join(directory, "leaf.ext")
  const certPem = join(directory, "cert.pem")
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]

  openssl([
    "req",
    "-x509",
    ...ec,
    "-keyout",
    caKey,
    "-out",
    caPem,
    "-days",
    "1",
    "-subj",
    `/CN=${options.name} run CA`,
  ])
  openssl([
    "req",
    ...ec,
    "-keyout",
    keyPem,
    "-out",
    leafCsr,
    "-subj",
    `/CN=${options.name}`,
  ])
  writeFileSync(
    leafExt,
    `subjectAltName=${options.alt}\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n`,
  )
  openssl([
    "x509",
    "-req",
    "-in",
    leafCsr,
    "-CA",
    caPem,
    "-CAkey",
    caKey,
    "-CAcreateserial",
    "-CAserial",
    caSerial,
    "-out",
    certPem,
    "-days",
    "1",
    "-extfile",
    leafExt,
  ])

  const ca = readFileSync(caPem)
  const key = readFileSync(keyPem)
  const cert = readFileSync(certPem)
  const systemBundle = SYSTEM_BUNDLES.find((path) => existsSync(path))
  const bundlePath = join(directory, "bundle.pem")
  writeFileSync(
    bundlePath,
    systemBundle
      ? Buffer.concat([readFileSync(systemBundle), Buffer.from("\n"), ca])
      : ca,
  )
  return { ca, key, cert, bundlePath }
}
