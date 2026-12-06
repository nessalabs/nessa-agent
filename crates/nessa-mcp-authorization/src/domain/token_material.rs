/// The private token. `Debug` does not print it.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenMaterial {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub generation: u64,
}

impl std::fmt::Debug for TokenMaterial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenMaterial")
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}
