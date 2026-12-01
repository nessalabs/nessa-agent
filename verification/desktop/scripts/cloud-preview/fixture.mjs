// Imported by the scripted ACP process, so the HTTP server belongs to the
// real conversation process group. Record observations only on the remote VM.
import { createServer } from "node:http"
import { appendFileSync, readFileSync, existsSync } from "node:fs"
import { createHash, randomUUID } from "node:crypto"

const marker = randomUUID()
const server = createServer((request, response) => {
  if (request.url === "/reports") {
    const file = "/tmp/nessa-preview-visits.jsonl"
    return response.end(
      JSON.stringify(
        existsSync(file)
          ? readFileSync(file, "utf8")
              .trim()
              .split("\n")
              .filter(Boolean)
              .map((line) => JSON.parse(line))
              .filter((v) => v.marker === marker)
          : [],
      ),
    )
  }
  if (request.url === "/events") {
    response.writeHead(200, { "content-type": "text/event-stream" })
    response.write("data: " + marker + "\n\n")
    return
  }
  if (request.method === "POST" && request.url === "/seen") {
    let body = ""
    request.on("data", (chunk) => {
      if (body.length < 4096) body += chunk
    })
    request.on("end", () => {
      const report = JSON.parse(body)
      if (report.marker === marker)
        appendFileSync("/tmp/nessa-preview-visits.jsonl", JSON.stringify(report) + "\n")
      response.end()
    })
    return
  }
  response.setHeader("Content-Type", "text/html")
  response.end(`<title>Boat preview</title><style>html{background:#e8f5d1;color:#213820;font:18px system-ui;padding:2rem}</style><h1>Boat preview</h1><p>${marker}</p><script>
  sessionStorage.client ||= crypto.randomUUID()
  addEventListener("pageshow",()=>fetch("/seen",{method:"POST",body:JSON.stringify({
    marker:document.querySelector("p").textContent,url:location.href,client:sessionStorage.client,
    agent:navigator.userAgent,bridge:typeof window.__TAURI_INTERNALS__,standalone:window.top===window
  })}))
  </script>`)
})
server.on("upgrade", (request, socket) => {
  const key = request.headers["sec-websocket-key"]
  const accept = createHash("sha1")
    .update(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11")
    .digest("base64")
  socket.write(
    "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " +
      accept +
      "\r\n\r\n",
  )
  socket.write(Buffer.concat([Buffer.from([0x81, marker.length]), Buffer.from(marker)]))
})
server.listen(38163, "127.0.0.1")

createServer((_request, response) => response.end(marker)).listen(38164, "::1")
