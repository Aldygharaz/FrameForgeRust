pub mod builtin;
pub mod dims;
pub mod model;
pub mod registry;

pub use dims::parse_dims;
pub use model::*;
pub use registry::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_profiles_parse() {
        let registry = ProfileRegistry::new();
        let summaries = registry.list_summaries();
        assert_eq!(summaries.len(), 8);

        // Verify key profiles exist
        assert!(registry.get_profile("youtube-standard").is_some());
        assert!(registry.get_profile("youtube-shorts").is_some());
        assert!(registry.get_profile("tiktok-vertical").is_some());
        assert!(registry.get_profile("instagram-reels").is_some());
        assert!(registry.get_profile("instagram-stories").is_some());
        assert!(registry.get_profile("instagram-feed-portrait").is_some());
        assert!(registry.get_profile("instagram-feed-square").is_some());
        assert!(registry.get_profile("custom").is_some());
    }

    #[test]
    fn loader_user_override_higher_version() {
        let mut registry = ProfileRegistry::new();
        let temp_dir = std::env::temp_dir().join(format!("ff_test_prof_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let yt_override = r#"{
            "schema": 1,
            "id": "youtube-standard",
            "version": 99,
            "enabled": true,
            "pinned": true,
            "platform": "YouTube Custom",
            "placement": "Standard",
            "name": "YouTube V99",
            "context_label": "Organic · 16:9",
            "context": "organic",
            "rules": {}
        }"#;

        std::fs::write(temp_dir.join("youtube-standard.json"), yt_override).unwrap();
        let errors = registry.load_user_profiles(&temp_dir);
        assert!(errors.is_empty());

        let p = registry.get_profile("youtube-standard").unwrap();
        assert_eq!(p.version, 99);
        assert_eq!(p.name, "YouTube V99");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn loader_invalid_file_collected() {
        let mut registry = ProfileRegistry::new();
        let temp_dir =
            std::env::temp_dir().join(format!("ff_test_prof_inv_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let invalid_json = "not json at all";
        std::fs::write(temp_dir.join("broken.json"), invalid_json).unwrap();

        let errors = registry.load_user_profiles(&temp_dir);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, "broken.json");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn loader_duplicate_ids() {
        let mut registry = ProfileRegistry::new();
        let yt1 = registry.get_profile("youtube-standard").unwrap().version;

        let temp_dir =
            std::env::temp_dir().join(format!("ff_test_prof_dup_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        // Lower or equal version should not override
        let yt_lower = format!(
            r#"{{
            "schema": 1,
            "id": "youtube-standard",
            "version": {},
            "enabled": true,
            "pinned": true,
            "platform": "YouTube Old",
            "placement": "Standard",
            "name": "YouTube Old",
            "context_label": "Organic · 16:9",
            "context": "organic",
            "rules": {{}}
        }}"#,
            yt1
        );

        std::fs::write(temp_dir.join("yt_dup.json"), yt_lower).unwrap();
        registry.load_user_profiles(&temp_dir);

        let p = registry.get_profile("youtube-standard").unwrap();
        assert_eq!(p.version, yt1);
        assert_ne!(p.name, "YouTube Old");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
