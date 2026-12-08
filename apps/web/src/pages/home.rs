use dioxus::prelude::*;
use portfolio_data::{CONFIG, document_title};
use serde_json::json;

use crate::embedded::repos::ReposState;
use crate::i18n::{use_i18n, use_t};
use crate::ui::about::About;
use crate::ui::canonical::Canonical;
use crate::ui::chapter_rail::ChapterRail;
use crate::ui::contact::Contact;
use crate::ui::experience::Experience;
use crate::ui::hero::Hero;
use crate::ui::projects::Projects;
use crate::ui::skills::Skills;

/// Renders the `/` route: the chapter rail beside the six stacked sections.
///
/// It reads the repository listing from context, so it renders only under [`crate::app::App`].
#[component]
pub fn Home() -> Element {
    let repos = use_context::<ReposState>();
    let t = use_t();
    let job_title = t("common.jobTitle");
    let title = document_title(&job_title);
    let lang = use_i18n().i18n.read().get_current_language().to_string();
    let structured_data = profile_json_ld(&lang, &job_title, &t("meta.description"));

    rsx! {
        document::Title { "{title}" }
        Canonical { path: "/" }
        // Data, not script: browsers never execute this type. The CSP scanner still hashes it,
        // which admits nothing that could run.
        script { r#type: "application/ld+json", dangerous_inner_html: structured_data }
        ChapterRail {}
        div { class: "main-container",
            Hero {}
            About {}
            Skills {}
            Projects { state: repos.clone() }
            Experience {}
            Contact {}
        }
    }
}

/// Returns the schema.org `ProfilePage` describing the person the site is about, as JSON-LD for
/// an inline `<script>`.
///
/// Search engines read it to tie the page to one person and to their other profiles (`sameAs`).
/// `job_title` and `description` are in `lang`, the page's language; everything else is
/// [`CONFIG`].
fn profile_json_ld(lang: &str, job_title: &str, description: &str) -> String {
    let person = json!({
        "@type": "Person",
        "name": CONFIG.full_name,
        "jobTitle": job_title,
        "description": description,
        "url": CONFIG.url,
        "sameAs": [CONFIG.github, CONFIG.linkedin],
        "knowsAbout": CONFIG.headline_tech,
        "address": { "@type": "PostalAddress", "addressCountry": CONFIG.location },
    });
    let page = json!({
        "@context": "https://schema.org",
        "@type": "ProfilePage",
        "url": format!("{}/", CONFIG.url),
        "inLanguage": lang,
        "mainEntity": person,
    });
    // Inside a `<script>`, `</script>` ends the element and `<!--` can change where it ends. No
    // `<` is left for either: in a JSON string `\u003c` is the same character.
    page.to_string().replace('<', "\\u003c")
}

#[cfg(test)]
mod tests {
    use super::profile_json_ld;
    use portfolio_data::CONFIG;
    use serde_json::Value;

    #[test]
    fn the_profile_names_the_person_and_their_other_profiles() {
        let json: Value =
            serde_json::from_str(&profile_json_ld("de", "Role", "About")).expect("JSON");
        assert_eq!(json["@type"], "ProfilePage");
        assert_eq!(json["inLanguage"], "de");
        let person = &json["mainEntity"];
        assert_eq!(person["@type"], "Person");
        assert_eq!(person["name"], CONFIG.full_name);
        assert_eq!(person["jobTitle"], "Role");
        assert_eq!(person["description"], "About");
        assert_eq!(person["sameAs"][0], CONFIG.github);
        assert_eq!(person["sameAs"][1], CONFIG.linkedin);
    }

    /// A value can never close the `<script>` element it is embedded in.
    #[test]
    fn a_value_cannot_end_the_script_element() {
        let embedded = profile_json_ld("en", "</script><!--<script>", "About");
        assert!(!embedded.contains('<'), "{embedded}");
        let json: Value = serde_json::from_str(&embedded).expect("still JSON");
        assert_eq!(json["mainEntity"]["jobTitle"], "</script><!--<script>");
    }
}
