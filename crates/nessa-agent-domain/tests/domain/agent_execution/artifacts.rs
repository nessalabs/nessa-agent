use nessa_agent_domain::agent_execution::artifacts::{
    ArtifactName, ArtifactReplacement, ArtifactValueError, EnvironmentPath, PublishedFile,
};
use nessa_agent_domain::agent_execution::prompts::ArtifactId;

#[test]
fn every_refused_artifact_value_names_the_bound_it_broke() {
    for (error, bound) in [
        (ArtifactValueError::Name, ArtifactName::MAX_BYTES as u64),
        (ArtifactValueError::Size, PublishedFile::MAX_BYTES),
        (ArtifactValueError::Path, EnvironmentPath::MAX_BYTES as u64),
        (ArtifactValueError::Id, ArtifactId::TEXT_BYTES as u64),
        (
            ArtifactValueError::Replacement,
            ArtifactReplacement::MAX_BLOCKS as u64,
        ),
    ] {
        assert!(error.to_string().contains(&bound.to_string()), "{error}");
    }
}
