use crate::{
    profiles::model::Rule,
    types::{CheckStatus, RuleStatus, SourceType},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawResult {
    Pass,
    Fail,
    Unknown,
}

pub fn apply_capping(raw: RawResult, rule: &Rule, profile_context: &str) -> CheckStatus {
    if rule.value.is_null() || rule.status == RuleStatus::Unknown {
        return CheckStatus::Unknown;
    }

    match raw {
        RawResult::Unknown => CheckStatus::Unknown,
        RawResult::Pass => CheckStatus::Pass,
        RawResult::Fail => {
            if rule.status == RuleStatus::Required
                && rule.source_type == SourceType::Official
                && rule.verified
                && profile_context == "organic"
            {
                CheckStatus::ActionNeeded
            } else {
                CheckStatus::Warning
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a9_caps() {
        // Table-driven test per PHASE-3.md:
        // required/recommended × official/community/app × verified true/false × organic
        let cases = vec![
            // 1. Required + Official + Verified + Organic -> ActionNeeded
            (
                RuleStatus::Required,
                SourceType::Official,
                true,
                "organic",
                CheckStatus::ActionNeeded,
            ),
            // 2. Required + Official + Unverified + Organic -> Warning
            (
                RuleStatus::Required,
                SourceType::Official,
                false,
                "organic",
                CheckStatus::Warning,
            ),
            // 3. Required + Community + Verified + Organic -> Warning (TikTok rule)
            (
                RuleStatus::Required,
                SourceType::Community,
                true,
                "organic",
                CheckStatus::Warning,
            ),
            // 4. Required + AppDefault + Verified + Organic -> Warning
            (
                RuleStatus::Required,
                SourceType::AppDefault,
                true,
                "organic",
                CheckStatus::Warning,
            ),
            // 5. Recommended + Official + Verified + Organic -> Warning
            (
                RuleStatus::Recommended,
                SourceType::Official,
                true,
                "organic",
                CheckStatus::Warning,
            ),
            // 6. Optional + Official + Verified + Organic -> Warning
            (
                RuleStatus::Optional,
                SourceType::Official,
                true,
                "organic",
                CheckStatus::Warning,
            ),
            // 7. Required + Official + Verified + Ads context -> Warning
            (
                RuleStatus::Required,
                SourceType::Official,
                true,
                "ads",
                CheckStatus::Warning,
            ),
        ];

        for (status, source_type, verified, context, expected) in cases {
            let rule = Rule {
                value: serde_json::json!(true),
                status,
                source_type,
                verified,
                note: None,
            };
            let capped = apply_capping(RawResult::Fail, &rule, context);
            assert_eq!(
                capped, expected,
                "Failed for status={:?}, source={:?}, verified={}, context={}",
                status, source_type, verified, context
            );
        }

        // Pass always returns Pass
        let rule = Rule {
            value: serde_json::json!(true),
            status: RuleStatus::Required,
            source_type: SourceType::Official,
            verified: true,
            note: None,
        };
        assert_eq!(
            apply_capping(RawResult::Pass, &rule, "organic"),
            CheckStatus::Pass
        );

        // Null value or Unknown status always returns Unknown
        let null_rule = Rule {
            value: serde_json::Value::Null,
            status: RuleStatus::Required,
            source_type: SourceType::Official,
            verified: true,
            note: None,
        };
        assert_eq!(
            apply_capping(RawResult::Pass, &null_rule, "organic"),
            CheckStatus::Unknown
        );
        assert_eq!(
            apply_capping(RawResult::Fail, &null_rule, "organic"),
            CheckStatus::Unknown
        );
    }
}
