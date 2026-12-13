export function PasskeyFallback({ onOpen }: { onOpen: () => void }) {
  return (
    <p className="workspace-browser-passkey" role="status">
      Passkeys aren't available in this build.{" "}
      <button type="button" onClick={onOpen}>
        Open in your browser
      </button>
    </p>
  )
}
