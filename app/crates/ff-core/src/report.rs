use crate::types::{CompatReport, FileEntry, Job};

pub fn format_compat_report(
    file: &FileEntry,
    profile_name: &str,
    report: Option<&CompatReport>,
) -> String {
    let mut txt = format!(
        "FRAMEFORGE INSPECTION & COMPATIBILITY REPORT\n\
         ==========================================\n\n\
         File: {}\n\
         Path: {}\n\
         Size: {} bytes\n\
         Destination: {}\n\n",
        file.name, file.path, file.size_bytes, profile_name
    );

    if let Some(rep) = report {
        txt.push_str(&format!("Readiness: {:?}\n\nCHECKS:\n", rep.readiness));
        for c in &rep.checks {
            let comp = match (&c.actual, &c.expected) {
                (Some(a), Some(e)) => format!(" ({} -> {})", a, e),
                (Some(a), None) => format!(" ({})", a),
                _ => String::new(),
            };
            txt.push_str(&format!(
                "- [{:?}] {}{}: {}\n",
                c.status, c.label, comp, c.explanation
            ));
        }
    }
    txt
}

pub fn format_job_report(job: &Job) -> String {
    let mut txt = format!(
        "FRAMEFORGE EXPORT REPORT\n\
         ========================\n\n\
         Job ID: {}\n\
         Source: {}\n\
         Output: {}\n\
         Destination: {}\n\
         State: {:?}\n\
         Created: {}\n",
        job.id, job.source_path, job.plan.output_path, job.profile_name, job.state, job.created_at
    );

    if let Some(r) = &job.report {
        txt.push_str("\nCOMPARE:\n");
        for row in &r.compare {
            txt.push_str(&format!(
                "- {}: {} -> {}\n",
                row.label, row.before, row.after
            ));
        }
        txt.push_str("\nVALIDATION CHECKS:\n");
        for val in &r.validation {
            txt.push_str(&format!(
                "- [{:?}] {}: {}\n",
                val.result,
                val.label,
                val.detail.as_deref().unwrap_or("Pass")
            ));
        }
        if !r.notes.is_empty() {
            txt.push_str("\nNOTES:\n");
            for n in &r.notes {
                txt.push_str(&format!("- {}\n", n));
            }
        }
    }
    txt
}
