use async_trait::async_trait;
use nessa_changes::application::{Branches, FolderRefusal};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;

use crate::stand_ins::SmallFolder;
use crate::{FilesOfProjects, FilesRefused};

#[async_trait]
pub trait ProjectFilesHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn files(&self) -> &dyn FilesOfProjects;

    fn folder(&self) -> &SmallFolder;

    async fn project(&self, owner: &ConversationCaller) -> ChannelId;
}

async fn everything(
    files: &dyn FilesOfProjects,
    by: &ConversationCaller,
    project: &ChannelId,
) -> [Option<FilesRefused>; 5] {
    [
        files.list(by, project, "", None).await.err(),
        files.search(by, project, "word").await.err(),
        files.read(by, project, "a.txt", 0, 10).await.err(),
        files.branch(by, project).await.err(),
        files.branches(by, project).await.err(),
    ]
}

pub async fn project_files_contract(harness: &dyn ProjectFilesHarness) {
    let owner = harness.person("person", "read");
    let stranger = harness.person("stranger", "read");
    let files = harness.files();
    let folder = harness.folder();
    let project = harness.project(&owner).await;
    folder.put("a.txt", b"a word\n");
    folder.put("src/b.txt", b"b");

    let no_project = [Some(FilesRefused::NoProject); 5];
    assert_eq!(everything(files, &stranger, &project).await, no_project);
    let unknown = ChannelId::from_random([7; 10]);
    assert_eq!(everything(files, &owner, &unknown).await, no_project);
    assert!(folder.read_in().is_empty());

    let not_kept = Some(FilesRefused::Folder(FolderRefusal::NotARepository));
    let told = everything(files, &owner, &project).await;
    assert_eq!(told, [None, None, None, None, not_kept]);
    folder.put_branches(
        Branches {
            names: vec!["other".to_owned(), "main".to_owned()],
            current: Some("main".to_owned()),
            more: false,
        },
        &["https://github.com/acme/app.git"],
    );
    let listed = files.list(&owner, &project, "", None).await.unwrap();
    let paths: Vec<_> = listed.iter().map(|entry| entry.path.as_str()).collect();
    assert_eq!(paths, ["src", "a.txt"]);
    let found = files.search(&owner, &project, "word").await.unwrap();
    assert_eq!((found.items[0].line, found.items.len()), (Some(1), 1));
    let read = files.read(&owner, &project, "a.txt", 2, 4).await.unwrap();
    assert_eq!(read.unwrap().data.as_deref(), Some(&b"word"[..]));
    let branch = files.branch(&owner, &project).await.unwrap();
    assert_eq!(branch.repositories, ["acme/app"]);
    let branches = files.branches(&owner, &project).await.unwrap();
    assert_eq!(branches.names, ["main", "other"]);

    folder.fail(FolderRefusal::Unavailable);
    let broken = [Some(FilesRefused::Folder(FolderRefusal::Unavailable)); 5];
    assert_eq!(everything(files, &owner, &project).await, broken);
}
