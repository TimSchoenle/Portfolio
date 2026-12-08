//! Values the unit tests of `crate::ui` build their inputs from.
//!
//! Kept apart from `test_render`, which needs the server feature, so a test that only needs data
//! builds without it.

use portfolio_data::Repo;

/// A repository `owner/{name}` with nothing set beyond its name and address, for a test to override
/// the fields it is about.
pub fn repo(name: &str) -> Repo {
    Repo {
        name: name.to_owned(),
        full_name: format!("owner/{name}"),
        description: None,
        html_url: format!("https://github.com/owner/{name}"),
        language: None,
        stargazers_count: 0,
        forks_count: 0,
        updated_at: String::new(),
        topics: Vec::new(),
        fork: false,
        archived: false,
        homepage: None,
    }
}
