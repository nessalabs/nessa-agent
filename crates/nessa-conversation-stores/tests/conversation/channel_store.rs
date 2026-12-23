//! Channels and their conversations survive a reopen; a retried creation
//! answers the kept channel; a conversation is in one channel for its life;
//! and a folder is checked, resolved, before agents may work in it.
use super::*;
use crate::application::PinnedStart;
use crate::conversation_test_support::absolute;
use crate::domain::{ReplyStyle, RoleStyles, StyleRole};

fn store(directory: &Path) -> LocalChannelStore {
    let private = directory.join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap()
}

fn conversation() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}

fn path(text: &str) -> ChannelPath {
    ChannelPath::new(PathBuf::from(text)).unwrap()
}

fn made(request_id: &str, name: &str, at: u64) -> Channel {
    let mut id = [0; 10];
    id[..request_id.len().min(10)]
        .copy_from_slice(&request_id.as_bytes()[..request_id.len().min(10)]);
    Channel::new(
        ChannelId::from_random(id),
        nessa_auth::domain::Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("owner").unwrap(),
        ),
        ChannelParts {
            name: ChannelName::new(name).unwrap(),
            folder: ChannelFolder {
                path: path(&absolute("/work/repo")),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CODEX,
                model: ConversationModelId::new("gpt-5.6-terra").unwrap(),
                mode: ConversationApprovalMode::Full,
            },
            notes: ChannelNotes::new("line one\nline two").unwrap(),
            resources: ChannelResources::new(vec![
                path(&absolute("/work/kit")),
                path(&absolute("/work/a.json")),
            ])
            .unwrap(),
        },
        request_id.into(),
        at,
    )
    .unwrap()
}

#[tokio::test]
async fn channels_read_back_in_the_order_they_were_made_after_a_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let (org, owner) = (
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("owner").unwrap(),
    );
    let (first, second) = (made("request-1", "design", 2), made("request-2", "ops", 1));
    {
        let store = store(directory.path());
        assert_eq!(store.create(first.clone()).await.unwrap(), first);
        assert_eq!(store.create(second.clone()).await.unwrap(), second);
    }
    let store =
        LocalChannelStore::open(&directory.path().join("conversations/channels.sqlite3")).unwrap();
    assert_eq!(
        store
            .list(&nessa_auth::domain::Owner::person(
                org.clone(),
                owner.clone()
            ))
            .await
            .unwrap(),
        vec![first.clone(), second]
    );
    assert_eq!(store.get(first.id()).await.unwrap(), Some(first.clone()));
    assert_eq!(
        store
            .by_request(
                &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                "request-1"
            )
            .await
            .unwrap(),
        Some(first)
    );
    let stranger = PrincipalId::new("stranger").unwrap();
    assert!(store
        .list(&nessa_auth::domain::Owner::person(
            org.clone(),
            stranger.clone()
        ))
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        store
            .by_request(
                &nessa_auth::domain::Owner::person(org.clone(), stranger.clone()),
                "request-1"
            )
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn a_retried_creation_answers_the_channel_already_kept() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(directory.path());
    let kept = made("request-1", "design", 1);
    store.create(kept.clone()).await.unwrap();
    // Same request id, so the same id, but asked later with another name:
    // the kept one is answered, for the service to compare.
    assert_eq!(
        store.create(made("request-1", "other", 9)).await.unwrap(),
        kept
    );
}

#[tokio::test]
async fn a_conversation_stays_in_the_channel_it_was_placed_in() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(directory.path());
    let (design, ops) = (made("request-1", "design", 1), made("request-2", "ops", 2));
    store.create(design.clone()).await.unwrap();
    store.create(ops.clone()).await.unwrap();
    let (placed, unplaced) = (conversation(), conversation());
    store.place(&placed, design.id()).await.unwrap();
    store.place(&placed, design.id()).await.unwrap();
    assert!(matches!(
        store.place(&placed, ops.id()).await,
        Err(ConversationError::RequestConflict)
    ));
    assert_eq!(
        store.channel_of(&placed).await.unwrap(),
        Some(design.id().clone())
    );
    assert_eq!(store.channel_of(&unplaced).await.unwrap(), None);
    let listed = store
        .channels_of(vec![placed.clone(), unplaced.clone()])
        .await
        .unwrap();
    assert_eq!(
        listed,
        HashMap::from([(placed.clone(), design.id().clone())])
    );
    store.forget(&placed).await.unwrap();
    assert_eq!(store.channel_of(&placed).await.unwrap(), None);
}

fn folders(directory: &Path) -> (LocalChannelFolders, PathBuf, PathBuf) {
    let data = directory.join("data");
    let home = directory.join("home");
    nessa_local_storage::create_directory(&data).unwrap();
    std::fs::create_dir_all(home.join("repo")).unwrap();
    std::fs::create_dir_all(directory.join("outer").join("system").join("tools")).unwrap();
    std::fs::create_dir_all(directory.join("elsewhere")).unwrap();
    std::fs::write(home.join("notes.md"), "notes").unwrap();
    let folders = LocalChannelFolders::with_system(
        &data,
        Some(home.clone()),
        vec![dunce::canonicalize(directory.join("outer").join("system")).unwrap()],
    )
    .unwrap();
    (
        folders,
        dunce::canonicalize(data).unwrap(),
        dunce::canonicalize(home).unwrap(),
    )
}

fn chosen(path: &Path) -> ChannelPath {
    ChannelPath::new(path.to_path_buf()).unwrap()
}

#[test]
fn a_chosen_folder_must_exist_be_a_directory_and_not_be_refused() {
    let directory = tempfile::tempdir().unwrap();
    let (folders, data, home) = folders(directory.path());
    assert_eq!(
        folders.accept_folder(&chosen(&home.join("repo"))).unwrap(),
        chosen(&home.join("repo"))
    );
    assert_eq!(
        folders.accept_folder(&chosen(&home.join("missing"))),
        Err(FolderRefusal::NotFound)
    );
    assert_eq!(
        folders.accept_folder(&chosen(&home.join("notes.md"))),
        Err(FolderRefusal::NotADirectory)
    );
    // A folder beside the home folder is a place to work; one that holds it
    // or Nessa's data is not, nor is the root.
    let parent = dunce::canonicalize(directory.path()).unwrap();
    assert_eq!(
        folders
            .accept_folder(&chosen(&parent.join("elsewhere")))
            .unwrap(),
        chosen(&parent.join("elsewhere"))
    );
    let root = parent.ancestors().last().unwrap().to_path_buf();
    // `outer` holds a system folder, as `/private` holds `/etc`.
    let outer = parent.join("outer");
    let system = outer.join("system");
    for refused in [
        &root,
        &parent,
        &home,
        &data,
        &outer,
        &system,
        &system.join("tools"),
    ] {
        assert_eq!(
            folders.accept_folder(&chosen(refused)),
            Err(FolderRefusal::Refused),
            "{}",
            refused.display()
        );
    }
}

#[cfg(unix)]
#[test]
fn a_folder_reached_through_a_link_is_kept_as_where_it_leads() {
    let directory = tempfile::tempdir().unwrap();
    let (folders, data, home) = folders(directory.path());
    std::os::unix::fs::symlink(home.join("repo"), home.join("link")).unwrap();
    assert_eq!(
        folders.accept_folder(&chosen(&home.join("link"))).unwrap(),
        chosen(&home.join("repo"))
    );
    // A link into Nessa's own data is refused as the data itself is.
    std::os::unix::fs::symlink(&data, home.join("into-data")).unwrap();
    assert_eq!(
        folders.accept_folder(&chosen(&home.join("into-data"))),
        Err(FolderRefusal::Refused)
    );
}

#[test]
fn a_made_folder_is_under_the_channels_folder_and_may_be_chosen_again() {
    let directory = tempfile::tempdir().unwrap();
    let (folders, data, home) = folders(directory.path());
    let id = ChannelId::from_random([3; 10]);
    let made = folders.make(&id).unwrap();
    assert_eq!(made, chosen(&data.join("channels").join(id.as_str())));
    assert!(made.as_path().is_dir());
    assert_eq!(
        folders.make(&id).unwrap(),
        made,
        "making it again is no error"
    );
    // Another channel may share a made folder, but not the channels folder.
    assert_eq!(folders.accept_folder(&made).unwrap(), made);
    assert_eq!(
        folders.accept_folder(&chosen(&data.join("channels"))),
        Err(FolderRefusal::Refused)
    );
    assert_eq!(
        folders
            .accept_resource(&chosen(&home.join("notes.md")))
            .unwrap(),
        chosen(&home.join("notes.md"))
    );
    assert_eq!(
        folders.accept_resource(&chosen(&home.join("gone.md"))),
        Err(FolderRefusal::NotFound)
    );
}

#[cfg(unix)]
#[test]
fn this_systems_folders_are_refused() {
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let folders = LocalChannelFolders::new(&data, None).unwrap();
    for refused in ["/etc", "/usr/bin"] {
        assert_eq!(
            folders.accept_folder(&chosen(Path::new(refused))),
            Err(FolderRefusal::Refused),
            "{refused}"
        );
    }
}

#[tokio::test]
async fn erasing_a_coordinator_rotates_once_and_survives_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(directory.path());
    let original = made("main-life", "design", 1);
    let first = original.coordinator_id();
    let worker = conversation();
    store.create(original.clone()).await.unwrap();
    store.place(&first, original.id()).await.unwrap();
    store.place(&worker, original.id()).await.unwrap();
    store.forget(&worker).await.unwrap();
    assert_eq!(
        store
            .get(original.id())
            .await
            .unwrap()
            .unwrap()
            .coordinator_id(),
        first
    );
    let (one, two) = tokio::join!(store.forget(&first), store.forget(&first));
    one.unwrap();
    two.unwrap();
    let next = store
        .get(original.id())
        .await
        .unwrap()
        .unwrap()
        .coordinator_id();
    assert_ne!(next, first);
    assert_eq!(store.channel_of(&first).await.unwrap(), None);
    // A retry of creation must answer the current generation, too.
    assert_eq!(
        store
            .create(original.clone())
            .await
            .unwrap()
            .coordinator_id(),
        next
    );
    drop(store);
    let reopened =
        LocalChannelStore::open(&directory.path().join("conversations/channels.sqlite3")).unwrap();
    let channel = reopened.get(original.id()).await.unwrap().unwrap();
    assert_eq!(channel.coordinator_id(), next);
    reopened.place(&next, channel.id()).await.unwrap();
    reopened.forget(&next).await.unwrap();
    let third = reopened
        .get(channel.id())
        .await
        .unwrap()
        .unwrap()
        .coordinator_id();
    assert_ne!(third, first);
    assert_ne!(third, next);
}

#[tokio::test]
async fn a_coordinator_switched_off_keeps_its_chat_and_reads_back_after_a_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(directory.path());
    let original = made("switch", "design", 1);
    assert!(original.coordinator_on());
    store.create(original.clone()).await.unwrap();
    let off = store
        .set_coordinator_on(original.id(), false)
        .await
        .unwrap()
        .unwrap();
    assert!(!off.coordinator_on());
    assert_eq!(off.coordinator_id(), original.coordinator_id());
    drop(store);
    let reopened =
        LocalChannelStore::open(&directory.path().join("conversations/channels.sqlite3")).unwrap();
    let kept = reopened.get(original.id()).await.unwrap().unwrap();
    assert!(!kept.coordinator_on());
    let on = reopened
        .set_coordinator_on(original.id(), true)
        .await
        .unwrap()
        .unwrap();
    assert!(on.coordinator_on());
    assert_eq!(on.coordinator_id(), original.coordinator_id());
    let missing = made("absent", "none", 1);
    assert!(reopened
        .set_coordinator_on(missing.id(), false)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn a_default_coordinator_is_made_once_per_owner_and_its_switch_survives_a_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(directory.path());
    let (organization, owner) = (
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("owner").unwrap(),
    );
    let first = store
        .default_coordinator(&organization, &owner)
        .await
        .unwrap();
    assert!(first.coordinator_on());
    assert_eq!(
        store
            .default_coordinator(&organization, &owner)
            .await
            .unwrap(),
        first
    );
    let other = store
        .default_coordinator(&organization, &PrincipalId::new("other").unwrap())
        .await
        .unwrap();
    assert_ne!(other.coordinator_id(), first.coordinator_id());
    let off = store
        .set_default_coordinator_on(&organization, &owner, false)
        .await
        .unwrap();
    assert_eq!(off.coordinator_id(), first.coordinator_id());
    drop(store);
    let reopened =
        LocalChannelStore::open(&directory.path().join("conversations/channels.sqlite3")).unwrap();
    let kept = reopened
        .default_coordinator(&organization, &owner)
        .await
        .unwrap();
    assert!(!kept.coordinator_on());
    assert_eq!(kept.coordinator_id(), first.coordinator_id());
    // Erased, it is replaced; the switch stays as it was.
    reopened.forget(&first.coordinator_id()).await.unwrap();
    let next = reopened
        .default_coordinator(&organization, &owner)
        .await
        .unwrap();
    assert_ne!(next.coordinator_id(), first.coordinator_id());
    assert!(!next.coordinator_on());
    assert_eq!(
        reopened
            .default_coordinator_of(&first.coordinator_id())
            .await
            .unwrap(),
        None
    );
    // The replacement is kept: which one retired, which took its place, for
    // whom, and why, readable after a reopen.
    drop(reopened);
    let check = Connection::open(directory.path().join("conversations/channels.sqlite3")).unwrap();
    let kept: (String, String, String, String, String) = check
        .query_row(
            "SELECT retired, organization_id, owner_id, coordinator, cause FROM default_coordinator_replacements",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .unwrap();
    assert_eq!(
        kept,
        (
            first.coordinator_id().to_string(),
            "org".to_owned(),
            "owner".to_owned(),
            next.coordinator_id().to_string(),
            "coordinator_conversation_erased".to_owned(),
        )
    );
}

#[tokio::test]
async fn reply_styles_are_kept_per_level_and_role_and_a_pin_is_fixed_once() {
    let directory = tempfile::tempdir().unwrap();
    let store = store(directory.path());
    let channel = made("styles", "design", 1);
    store.create(channel.clone()).await.unwrap();
    let organization = OrganizationId::new("org").unwrap();
    let owner = PrincipalId::new("owner").unwrap();
    let custom = ReplyStyle::custom("Answer in one line.").unwrap();
    store
        .set_style(
            &organization,
            &owner,
            None,
            StyleRole::Thread,
            Some(custom.clone()),
        )
        .await
        .unwrap();
    store
        .set_style(
            &organization,
            &owner,
            Some(channel.id()),
            StyleRole::Coordinator,
            Some(ReplyStyle::Off),
        )
        .await
        .unwrap();
    // A second save of the same role replaces the first.
    store
        .set_style(
            &organization,
            &owner,
            None,
            StyleRole::Thread,
            Some(ReplyStyle::Plain),
        )
        .await
        .unwrap();
    let reopened = LocalChannelStore::open(
        &directory
            .path()
            .join("conversations")
            .join("channels.sqlite3"),
    )
    .unwrap();
    assert_eq!(
        reopened.styles(&organization, &owner, None).await.unwrap(),
        RoleStyles::default().with(StyleRole::Thread, Some(ReplyStyle::Plain))
    );
    assert_eq!(
        reopened
            .styles(&organization, &owner, Some(channel.id()))
            .await
            .unwrap(),
        RoleStyles::default().with(StyleRole::Coordinator, Some(ReplyStyle::Off))
    );
    // Another owner sees none of it.
    let other = PrincipalId::new("someone-else").unwrap();
    assert_eq!(
        reopened.styles(&organization, &other, None).await.unwrap(),
        RoleStyles::default()
    );
    // Clearing inherits again.
    reopened
        .set_style(
            &organization,
            &owner,
            Some(channel.id()),
            StyleRole::Coordinator,
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        reopened
            .styles(&organization, &owner, Some(channel.id()))
            .await
            .unwrap(),
        RoleStyles::default()
    );
    // The first pin stays; a deleted conversation's pin goes.
    let started = conversation();
    let first = PinnedStart {
        role: StyleRole::Coordinator,
        style: custom.clone(),
        job: Some("Run the work.".to_owned()),
    };
    reopened.pin(&started, first.clone()).await.unwrap();
    reopened
        .pin(
            &started,
            PinnedStart {
                role: StyleRole::Thread,
                style: ReplyStyle::Off,
                job: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(reopened.pinned(&started).await.unwrap(), Some(first));
    reopened.forget(&started).await.unwrap();
    assert_eq!(reopened.pinned(&started).await.unwrap(), None);
}

#[tokio::test]
async fn a_place_is_written_only_from_its_version_and_survives_a_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let (org, owner) = (
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("owner").unwrap(),
    );
    let first = PlaceBox::new("0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40").unwrap();
    let second = PlaceBox::new("7a1e4c2d-9b3f-4e8a-b6c5-1d2f3a4b5c60").unwrap();
    let twin = |box_id: &PlaceBox, seed| {
        ChannelTwin::new(box_id.clone(), ChannelId::from_random([seed; 10])).unwrap()
    };
    let channel = ChannelId::default_channel();
    {
        let store = store(directory.path());
        assert_eq!(
            store
                .set_channel_place(
                    &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                    &channel,
                    1,
                    Some(twin(&first, 1))
                )
                .await
                .unwrap(),
            PlaceWrite::Changed(ChannelPlace::here())
        );
        let PlaceWrite::Written(one) = store
            .set_channel_place(
                &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                &channel,
                0,
                Some(twin(&second, 2)),
            )
            .await
            .unwrap()
        else {
            panic!("version 0 is the place read")
        };
        assert_eq!(one.version(), 1);
        store
            .set_channel_place(
                &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                &channel,
                1,
                Some(twin(&first, 1)),
            )
            .await
            .unwrap();
        assert!(store.is_home_box(&first).await.unwrap());
        assert!(!store.is_home_box(&second).await.unwrap());
    }
    let store = store(directory.path());
    let read = store
        .channel_place(
            &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
            &channel,
        )
        .await
        .unwrap();
    assert_eq!(read.version(), 2);
    assert_eq!(read.home(), Some(&first));
    assert_eq!(read.twins(), [twin(&first, 1), twin(&second, 2)]);
    let all = store
        .channel_places(&nessa_auth::domain::Owner::person(
            org.clone(),
            owner.clone(),
        ))
        .await
        .unwrap();
    assert_eq!(all.get(&channel), Some(&read));
    assert!(store
        .channel_places(&nessa_auth::domain::Owner::person(
            org.clone(),
            PrincipalId::new("other").unwrap().clone()
        ))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn a_twin_names_its_root_after_a_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let root = TwinOf::new("gw_mac", ChannelId::default_channel()).unwrap();
    let twin = made("twin", "twin channel", 1).with_twin_of(Some(root.clone()));
    store(directory.path()).create(twin.clone()).await.unwrap();
    let read = store(directory.path())
        .get(twin.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.twin_of(), Some(&root));
    assert_eq!(read, twin);
}

#[test]
fn a_project_file_is_read_only_beneath_its_folder_and_only_to_the_bound() {
    let directory = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(directory.path()).unwrap();
    let data = root.join("data");
    let work = root.join("work");
    std::fs::create_dir_all(work.join("inner")).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(work.join("MEMORY.md"), "0123456789").unwrap();
    std::fs::write(root.join("secret.md"), "outside").unwrap();
    let folders = LocalChannelFolders::with_system(&data, None, vec![]).unwrap();
    let folder = ChannelPath::new(work.clone()).unwrap();
    let read = |name: &str| folders.read_beneath(&folder, name, 4);
    assert_eq!(read("MEMORY.md"), Ok(b"0123".to_vec()));
    assert_eq!(read("missing.md"), Err(FolderRefusal::NotFound));
    assert_eq!(read("inner"), Err(FolderRefusal::Refused));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("secret.md"), work.join("link.md")).unwrap();
        assert_eq!(read("link.md"), Err(FolderRefusal::Refused));
    }
}
