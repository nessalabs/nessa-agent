---
id: "gateway-attachments"
title: "Attachments and content"
kind: "feature"
status: "mixed"
summary: "Files, images and pasted text enter through different paths."
parent: "gateway"
sources:
  - "src/conversation/model/attachments.ts"
  - "src/panel/adapters/attachment-resources.ts"
  - "crates/nessa-attachments/src/application/service.rs"
  - "crates/nessa-gateway/src/attachments/mod.rs"
  - "crates/nessa-sdk/src/infrastructure/acp/executions/prompt_content.rs"
  - "src/panel/ui/use-file-attachments-races.test.ts"
diagramLinks:
  F0: "gateway-attachments-paste-text-or-code-and-inspect-the-full-pasted-payload"
  F1: "gateway-attachments-attach-files-with-the-picker-or-clipboard"
  F2: "gateway-attachments-drop-files-folders-text-or-a-web-image"
  F3: "gateway-attachments-wait-for-a-cloud-file-without-attaching-it-to-another-tab"
  F4: "gateway-attachments-upload-an-image-and-retry-a-failed-upload"
  F5: "gateway-attachments-have-a-large-or-unfamiliar-image-normalized-and-kept-once"
  F6: "gateway-attachments-send-uploaded-images-to-the-agent"
  F7: "gateway-attachments-send-a-non-image-file-by-path-and-approve-its-read"
  F8: "gateway-attachments-send-an-uploaded-file-from-the-phone"
  F9: "gateway-attachments-publish-a-file-to-outputs"
  F10: "gateway-attachments-publish-a-file-keeps-its-bytes"
  F11: "gateway-attachments-publish-the-same-file-again"
---

# Attachments and content

Files, images and pasted text enter through different paths. Desktop non-image files can name a local path. Phone files upload bytes and retain their original references. Images upload bytes. Pasted text becomes part of the message.

Each gesture stays tied to its original conversation. Preview, upload, send and cleanup are separate steps. Reopened history may show references instead of the original local previews.

## Feature overview

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Feature["Browse this feature"]
    F0["Paste text or code and inspect the full pasted payload"]
    Feature --> F0
    F1["Attach files with the + picker or clipboard"]
    Feature --> F1
    F2["Drop files, folders, text, or a web image"]
    Feature --> F2
    F3["Wait for a cloud file without attaching it to another tab"]
    Feature --> F3
    F4["Upload an image and retry a failed upload"]
    Feature --> F4
    F5["Have a large or unfamiliar image normalized and kept once"]
    Feature --> F5
    F6["Send uploaded images to the agent"]
    Feature --> F6
    F7["Send a non-image file by path and approve its read"]
    Feature --> F7
    F8["Send an uploaded file from the phone"]
    Feature --> F8
    F9["Publish a file to Outputs"]
    Feature --> F9
    F10["What publishing a file keeps"]
    Feature --> F10
    F11["Publish the same file again"]
    Feature --> F11
```

## Browse flows

- [Attach files with the + picker or clipboard](attach-files-with-the-picker-or-clipboard.md)
- [Drop files, folders, text, or a web image](drop-files-folders-text-or-a-web-image.md)
- [Have a large or unfamiliar image normalized and kept once](have-a-large-or-unfamiliar-image-normalized-and-kept-once.md)
- [Open a link without replacing the app](open-a-link-without-replacing-the-app.md)
- [Paste text or code and inspect the full pasted payload](paste-text-or-code-and-inspect-the-full-pasted-payload.md)
- [Publish a file to Outputs](publish-a-file-to-outputs.md)
- [What publishing a file keeps](publish-a-file-keeps-its-bytes.md)
- [Publish the same file again](publish-the-same-file-again.md)
- [Preview or remove a draft attachment](preview-or-remove-a-draft-attachment.md)
- [Read rich text, code, math, and diagrams in a message](read-rich-text-code-math-and-diagrams-in-a-message.md)
- [Reopen a message and understand its reference-only attachments](reopen-a-message-and-understand-its-reference-only-attachments.md)
- [Send a non-image file by path and approve its read](send-a-non-image-file-by-path-and-approve-its-read.md)
- [Send uploaded images to the agent](send-uploaded-images-to-the-agent.md)
- [Close or delete a conversation and release its uploaded images](stop-or-delete-a-conversation-and-release-its-uploaded-images.md)
- [Understand an attachment refusal and choose a useful recovery](understand-an-attachment-refusal-and-choose-a-useful-recovery.md)
- [Upload an image and retry a failed upload](upload-an-image-and-retry-a-failed-upload.md)
- [Wait for a cloud file without attaching it to another tab](wait-for-a-cloud-file-without-attaching-it-to-another-tab.md)

## R2/R4 regression execution

Historical controlled regressions reproduced a silent second URL drop and a send during a pending native image read. The fixes retain the first read, refuse the second gesture and block the affected draft until its read settles. See [the risk register](../../../risks.md) for the executed cases, negative controls and environment limits.

## Model coverage

This component index routes to the feature owners. Their finite models check only the safety slices stated on each owner page; no single aggregate application lifecycle is claimed. Source checkpoints do not inherit to child pages.
