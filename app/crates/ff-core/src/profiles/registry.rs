use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

use crate::{
    error::{AppError, ErrorCode},
    profiles::{builtin::BUILTIN, model::ProfileFile},
    types::ProfileSummary,
};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserFlags {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub pinned: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ProfileEntry {
    pub file: ProfileFile,
    pub is_builtin: bool,
}

#[derive(Debug, Clone)]
pub struct ProfileRegistry {
    entries: HashMap<String, ProfileEntry>,
    order: Vec<String>,
    user_flags: HashMap<String, UserFlags>,
}

impl Default for ProfileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileRegistry {
    pub fn new() -> Self {
        let mut reg = Self {
            entries: HashMap::new(),
            order: Vec::new(),
            user_flags: HashMap::new(),
        };
        reg.load_builtins().expect("builtin profiles must be valid");
        reg
    }

    pub fn load_builtins(&mut self) -> Result<(), AppError> {
        for (id, content) in BUILTIN {
            let profile: ProfileFile = serde_json::from_str(content).map_err(|e| {
                AppError::new(
                    ErrorCode::ProfileInvalid,
                    "Failed to parse built-in profile.",
                    Some(format!("Profile {id} error: {e}")),
                )
            })?;
            Self::validate(&profile)?;
            if !self.entries.contains_key(&profile.id) {
                self.order.push(profile.id.clone());
            }
            self.entries.insert(
                profile.id.clone(),
                ProfileEntry {
                    file: profile,
                    is_builtin: true,
                },
            );
        }
        Ok(())
    }

    pub fn load_user_profiles(&mut self, user_dir: &Path) -> Vec<(String, String)> {
        let mut errors = Vec::new();
        if !user_dir.is_dir() {
            return errors;
        }

        let Ok(read_dir) = std::fs::read_dir(user_dir) else {
            return errors;
        };

        for entry_res in read_dir {
            let Ok(entry) = entry_res else { continue };
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let filename = path.file_name().unwrap().to_string_lossy().to_string();
            let content = match std::fs::read_to_string(&path) {
                Ok(c) => c,
                Err(e) => {
                    errors.push((filename, e.to_string()));
                    continue;
                }
            };
            let profile: ProfileFile = match serde_json::from_str(&content) {
                Ok(p) => p,
                Err(e) => {
                    errors.push((filename, e.to_string()));
                    continue;
                }
            };
            if let Err(e) = Self::validate(&profile) {
                errors.push((filename, e.message));
                continue;
            }

            if let Some(existing) = self.entries.get(&profile.id) {
                if profile.version > existing.file.version {
                    self.entries.insert(
                        profile.id.clone(),
                        ProfileEntry {
                            file: profile,
                            is_builtin: false,
                        },
                    );
                }
            } else {
                self.order.push(profile.id.clone());
                self.entries.insert(
                    profile.id.clone(),
                    ProfileEntry {
                        file: profile,
                        is_builtin: false,
                    },
                );
            }
        }

        self.apply_flags();
        errors
    }

    pub fn validate(p: &ProfileFile) -> Result<(), AppError> {
        if p.schema != 1 {
            return Err(AppError::new(
                ErrorCode::ProfileInvalid,
                "Profile schema version must be 1.",
                Some(format!("Found schema: {}", p.schema)),
            ));
        }

        if p.id.trim().is_empty()
            || !p
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(AppError::new(
                ErrorCode::ProfileInvalid,
                "Profile id must be non-empty kebab-case.",
                Some(format!("Invalid id: '{}'", p.id)),
            ));
        }

        if p.context != "organic" && p.context != "ads" && p.context != "api" {
            return Err(AppError::new(
                ErrorCode::ProfileInvalid,
                "Profile context must be 'organic', 'ads', or 'api'.",
                Some(format!("Invalid context: '{}'", p.context)),
            ));
        }

        // Validate rules structure
        for (r_id, rule) in &p.rules {
            if r_id.is_empty() {
                return Err(AppError::new(
                    ErrorCode::ProfileInvalid,
                    "Rule id cannot be empty.",
                    None,
                ));
            }
            if r_id == "min_dimensions" || r_id == "max_dimensions" {
                if let Some(obj) = rule.value.as_object() {
                    if let Some(ss) = obj.get("short_side") {
                        if !ss.is_number() {
                            return Err(AppError::new(
                                ErrorCode::ProfileInvalid,
                                "short_side must be a number.",
                                None,
                            ));
                        }
                    }
                }
            }
        }

        Ok(())
    }

    pub fn set_user_flags(&mut self, flags: HashMap<String, UserFlags>) {
        self.user_flags = flags;
        self.apply_flags();
    }

    pub fn apply_flags(&mut self) {
        for (id, flags) in &self.user_flags {
            if let Some(entry) = self.entries.get_mut(id) {
                if let Some(en) = flags.enabled {
                    entry.file.enabled = en;
                }
                if let Some(pi) = flags.pinned {
                    entry.file.pinned = pi;
                }
            }
        }
    }

    pub fn set_profile_flags(
        &mut self,
        id: &str,
        enabled: bool,
        pinned: bool,
    ) -> Result<ProfileSummary, AppError> {
        let entry = self.entries.get_mut(id).ok_or_else(|| {
            AppError::new(
                ErrorCode::ProfileInvalid,
                "Profile not found.",
                Some(format!("No profile with id '{id}'")),
            )
        })?;

        entry.file.enabled = enabled;
        entry.file.pinned = pinned;

        let flags = self.user_flags.entry(id.to_string()).or_default();
        flags.enabled = Some(enabled);
        flags.pinned = Some(pinned);

        Ok(Self::entry_to_summary(entry))
    }

    pub fn get_profile(&self, id: &str) -> Option<&ProfileFile> {
        self.entries.get(id).map(|e| &e.file)
    }

    pub fn get_profile_detail(&self, id: &str) -> Option<crate::types::ProfileDetail> {
        let entry = self.entries.get(id)?;
        let summary = Self::entry_to_summary(entry);
        let mut rules = Vec::new();
        for (r_id, rule) in &entry.file.rules {
            let label = crate::compat::explain::rule_label(r_id).to_string();
            let value_formatted = format_rule_value(r_id, &rule.value);
            rules.push(crate::types::RuleInfo {
                id: r_id.clone(),
                label,
                value_formatted,
                status: rule.status,
                source_type: rule.source_type,
                verified: rule.verified,
                note: rule.note.clone(),
            });
        }
        Some(crate::types::ProfileDetail { summary, rules })
    }

    pub fn list_summaries(&self) -> Vec<ProfileSummary> {
        self.order
            .iter()
            .filter_map(|id| self.entries.get(id))
            .map(Self::entry_to_summary)
            .collect()
    }

    pub fn list_pinned(&self) -> Vec<ProfileSummary> {
        self.order
            .iter()
            .filter_map(|id| self.entries.get(id))
            .filter(|e| e.file.enabled && e.file.pinned)
            .take(5)
            .map(Self::entry_to_summary)
            .collect()
    }

    fn entry_to_summary(entry: &ProfileEntry) -> ProfileSummary {
        let p = &entry.file;
        ProfileSummary {
            id: p.id.clone(),
            version: p.version,
            name: p.name.clone(),
            platform: p.platform.clone(),
            placement: p.placement.clone(),
            context: p.context.clone(),
            context_label: p.context_label.clone(),
            enabled: p.enabled,
            pinned: p.pinned,
            last_verified: p.last_verified.clone(),
            sources: p.sources.clone(),
            verification_notes: p.verification_notes.clone(),
            verification_notes_short: p.verification_notes_short.clone(),
            verdict_hint: p.verdict_hint.clone(),
            is_builtin: entry.is_builtin,
        }
    }

    pub fn import_profile(
        &mut self,
        json_str: &str,
        user_dir: Option<&Path>,
    ) -> Result<ProfileSummary, AppError> {
        let profile: ProfileFile = serde_json::from_str(json_str).map_err(|e| {
            AppError::new(
                ErrorCode::ProfileInvalid,
                "Invalid profile JSON.",
                Some(e.to_string()),
            )
        })?;
        Self::validate(&profile)?;

        if let Some(dir) = user_dir {
            std::fs::create_dir_all(dir)?;
            let file_path = dir.join(format!("{}.json", profile.id));
            std::fs::write(&file_path, json_str)?;
        }

        if !self.entries.contains_key(&profile.id) {
            self.order.push(profile.id.clone());
        }
        let summary = ProfileSummary {
            id: profile.id.clone(),
            version: profile.version,
            name: profile.name.clone(),
            platform: profile.platform.clone(),
            placement: profile.placement.clone(),
            context: profile.context.clone(),
            context_label: profile.context_label.clone(),
            enabled: profile.enabled,
            pinned: profile.pinned,
            last_verified: profile.last_verified.clone(),
            sources: profile.sources.clone(),
            verification_notes: profile.verification_notes.clone(),
            verification_notes_short: profile.verification_notes_short.clone(),
            verdict_hint: profile.verdict_hint.clone(),
            is_builtin: false,
        };

        self.entries.insert(
            profile.id.clone(),
            ProfileEntry {
                file: profile,
                is_builtin: false,
            },
        );

        Ok(summary)
    }

    pub fn reset_profiles(
        &mut self,
        user_dir: Option<&Path>,
    ) -> Result<Vec<ProfileSummary>, AppError> {
        if let Some(dir) = user_dir {
            if dir.is_dir() {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().and_then(|s| s.to_str()) == Some("json") {
                            let _ = std::fs::remove_file(path);
                        }
                    }
                }
            }
        }
        self.user_flags.clear();
        self.entries.clear();
        self.order.clear();
        self.load_builtins()?;
        Ok(self.list_summaries())
    }
}

fn format_object_token(raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "h264" => "H.264".to_string(),
        "hevc" | "h265" => "HEVC".to_string(),
        "av1" => "AV1".to_string(),
        "vp9" => "VP9".to_string(),
        "aac" => "AAC".to_string(),
        "bt709" => "BT.709".to_string(),
        "bt2020" => "BT.2020".to_string(),
        "tv" => "Limited".to_string(),
        "pc" => "Full".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

pub fn format_rule_value(_rule_id: &str, val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => {
            if *b {
                "Yes".to_string()
            } else {
                "No".to_string()
            }
        }
        serde_json::Value::Array(arr) => {
            let items: Vec<String> = arr
                .iter()
                .map(|v| match v {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Object(_) => format_rule_value(_rule_id, v),
                    _ => v.to_string(),
                })
                .collect();
            items.join(", ")
        }
        serde_json::Value::Object(obj) => {
            if let Some((w, h)) = crate::profiles::parse_dims(val) {
                format!("{w} × {h}")
            } else if let Some(ss) = obj.get("short_side") {
                format!("Short side ≥ {}", ss)
            } else if obj.contains_key("min") || obj.contains_key("max") {
                match (obj.get("min"), obj.get("max")) {
                    (Some(min), Some(max)) if !min.is_null() && !max.is_null() => {
                        format!("{}–{}", min, max)
                    }
                    (_, Some(max)) if !max.is_null() => format!("≤ {}", max),
                    (Some(min), _) if !min.is_null() => format!("≥ {}", min),
                    _ => "Any".to_string(),
                }
            } else {
                obj.iter()
                    .map(|(k, v)| {
                        let k_fmt = format_object_token(k);
                        let v_fmt = match v {
                            serde_json::Value::String(s) => format_object_token(s),
                            serde_json::Value::Array(items) => items
                                .iter()
                                .map(|it| match it {
                                    serde_json::Value::String(s) => format_object_token(s),
                                    other => format_rule_value(_rule_id, other),
                                })
                                .collect::<Vec<_>>()
                                .join(", "),
                            other => format_rule_value(_rule_id, other),
                        };
                        format!("{k_fmt}: {v_fmt}")
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        serde_json::Value::Null => "None".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn registry_dims_display() {
        let v = json!([{"aspect": "9:16", "w": 1080, "h": 1920}]);
        assert_eq!(format_rule_value("dimensions", &v), "1080 × 1920");

        let v_single = json!({"w": 1080, "h": 1920});
        assert_eq!(format_rule_value("dimensions", &v_single), "1080 × 1920");

        let v_width = json!({"width": 1920, "height": 1080});
        assert_eq!(format_rule_value("dimensions", &v_width), "1920 × 1080");
    }

    #[test]
    fn format_rule_value_formats_objects_cleanly() {
        let vp = json!({"h264": "high"});
        assert_eq!(format_rule_value("video_profile", &vp), "H.264: High");

        let fps = json!({"min": null, "max": 60});
        assert_eq!(format_rule_value("frame_rate", &fps), "≤ 60");
    }
}
