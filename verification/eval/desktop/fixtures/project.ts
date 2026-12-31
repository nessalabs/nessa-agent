import type { Project } from "@nessa/client/internal"

export function projectAnswer(
  project: Pick<Project, "projectId" | "name"> & Partial<Project>,
): Project {
  return {
    owner: { kind: "person", id: "owner" },
    folder: `/tmp/${project.projectId}`,
    folderMade: true,
    agent: "claude",
    model: "claude-sonnet-5",
    approvalMode: "ask",
    notes: "",
    createdAtMs: 1_000,
    coordinatorSessionId: null,
    coordinatorOn: false,
    ownBranches: true,
    place: { revision: 0, homeBox: null, twins: [] },
    twinOf: null,
    ...project,
  }
}
