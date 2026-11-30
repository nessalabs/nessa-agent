use super::*;

fn listed(count: u64) -> GithubRepositoriesResult {
    GithubRepositoriesResult {
        repositories: (0..count)
            .map(|id| GithubRepository {
                id: id + 1,
                full_name: format!("{}/{}-{id}", "o".repeat(39), "r".repeat(60)),
                private: true,
                archived: false,
            })
            .collect(),
        complete: true,
        install_url: "https://github.com/apps/nessa/installations/new".to_owned(),
    }
}

#[test]
fn a_long_repository_list_is_cut_to_one_frame_and_says_so() {
    // A thousand long names come to well over one frame.
    let answer = within_one_frame("r1", listed(1000));
    let text = success("r1", &answer).to_wire_text().unwrap();
    assert!(text.len() <= MAX_PAYLOAD_BYTES as usize, "{}", text.len());
    assert!(!answer.complete);
    assert!(answer.repositories.len() < 1000);
    assert_eq!(answer.repositories[0].id, 1, "the first by name are kept");
    // One that fits is answered whole.
    let small = within_one_frame("r2", listed(3));
    assert!(small.complete);
    assert_eq!(small.repositories.len(), 3);
}
