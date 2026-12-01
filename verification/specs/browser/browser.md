# Desktop browser pane

Part of [#1563](https://github.com/nessalabs/nessa-agent/issues/1563).

## Related Issue

- [Desktop right panel lifecycle](../../../docs/state/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.md)

## Requirements

- **PREVIEW-008**: The desktop capability manifests grant host privileges only to local app content.
- **PREVIEW-009**: For a local HTTP service, the native pane and the default browser render the same page at the current URL, including client-side navigation.
- **PREVIEW-010**: A browser tab lives in the right sidebar beside the conversation. Its page disappears when the sidebar is hidden, another tab is selected, or the tab is closed. Showing a still-live tab restores its page and history.
- **PREVIEW-011**: The selected browser tab shows the current page’s readable favicon and falls back to a globe when it has none.
- **PREVIEW-012**: A component outside the sidebar can host a browser view. Hidden views park after five minutes or sooner under pressure from more than ten live views. Visible views remain live, and revealing a parked view reloads its last URL.
- **PREVIEW-013**: Returning to a site can reuse its last favicon while the current icon loads. The window keeps at most 128 KiB of icon strings and keys across 64 origins, evicting the least recently used entries.
- **PREVIEW-014**: A failed browser tab shows a local failure screen. The workspace stays interactive, and retry can load a page in that tab.
