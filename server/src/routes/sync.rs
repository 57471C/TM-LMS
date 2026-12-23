use serde_json::Value;

use crate::integrations::{
    build_swp_filehold_document, business_offset, IntegrationError, DEFAULT_FILEHOLD_FOLDER,
    DEFAULT_FILEHOLD_SCHEMA,
};
use crate::models::Employee;

use super::{configured_vision_api, AppState};

fn effective_sync_enabled(module_override: Option<bool>, global_enabled: bool) -> bool {
    module_override.unwrap_or(global_enabled)
}

pub(super) async fn save_completion_to_swp(
    state: &AppState,
    staff_id: &str,
    doc_id: &str,
    completed_at: chrono::DateTime<chrono::Utc>,
    module_override: Option<bool>,
) -> Result<(), IntegrationError> {
    let global_enabled = state
        .db
        .get_setting("swp_sync_enabled")
        .await
        .map_err(|err| IntegrationError::Unavailable(err.to_string()))?
        .as_deref()
        == Some("1");
    if !effective_sync_enabled(module_override, global_enabled) {
        return Err(IntegrationError::NotConfigured);
    }
    let Ok(numeric_doc_id) = doc_id.trim().parse::<i64>() else {
        return Err(IntegrationError::NotConfigured);
    };
    let api = configured_vision_api(state).await?;
    let completed_date = completed_at
        .with_timezone(&business_offset())
        .format("%Y-%m-%d")
        .to_string();
    state
        .integrations
        .save_swp_completion(&api, staff_id, numeric_doc_id, &completed_date, 2)
        .await
}

pub(super) async fn upload_certificate_to_filehold(
    state: &AppState,
    employee: &Employee,
    module_title: &str,
    doc_id: &str,
    completed_at: chrono::DateTime<chrono::Utc>,
    pdf: &[u8],
    module_override: Option<bool>,
) -> Result<String, (IntegrationError, Value)> {
    let global_enabled = state
        .db
        .get_setting("filehold_enabled")
        .await
        .map_err(|err| (IntegrationError::Unavailable(err.to_string()), Value::Null))?
        .as_deref()
        != Some("0");
    if !effective_sync_enabled(module_override, global_enabled) {
        return Err((IntegrationError::NotConfigured, Value::Null));
    }
    let api = configured_vision_api(state)
        .await
        .map_err(|err| (err, Value::Null))?;
    let folder_template = state
        .db
        .get_setting("filehold_folder_path")
        .await
        .map_err(|err| (IntegrationError::Unavailable(err.to_string()), Value::Null))?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FILEHOLD_FOLDER.to_string());
    let schema = state
        .db
        .get_setting("filehold_schema")
        .await
        .map_err(|err| (IntegrationError::Unavailable(err.to_string()), Value::Null))?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FILEHOLD_SCHEMA.to_string());
    let archive_filename = certificate_filename(&employee.staff_id, module_title, doc_id, completed_at);
    let doc = build_swp_filehold_document(
        &folder_template,
        &schema,
        employee,
        module_title,
        doc_id,
        &archive_filename,
        completed_at,
    )
    .map_err(|err| (err, Value::Null))?;
    state
        .integrations
        .upload_filehold_document(&api, &doc, pdf)
        .await
        .map_err(|err| (err, doc.metadata_value))
}


pub(super) fn certificate_filename(
    staff_id: &str,
    title: &str,
    fallback_doc_id: &str,
    completed_at: chrono::DateTime<chrono::Utc>,
) -> String {
    let safe_title = sanitize_certificate_title(title, fallback_doc_id);
    let yyyymmdd = completed_at.with_timezone(&business_offset()).format("%Y%m%d");
    format!("{staff_id}-{safe_title}-{yyyymmdd}.pdf")
}

pub(super) fn sanitize_certificate_title(title: &str, fallback_doc_id: &str) -> String {
    let mut replaced = String::with_capacity(title.len());
    for ch in title.chars() {
        if ch.is_control() {
            continue;
        }
        if matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            replaced.push('-');
        } else {
            replaced.push(ch);
        }
    }
    let mut collapsed = String::with_capacity(replaced.len());
    let mut in_space = false;
    for ch in replaced.chars() {
        if ch.is_whitespace() {
            if !in_space {
                collapsed.push(' ');
                in_space = true;
            }
        } else {
            collapsed.push(ch);
            in_space = false;
        }
    }
    let mut safe = collapsed.trim().to_string();
    loop {
        let next = safe.trim_end_matches('.').trim().to_string();
        if next.len() == safe.len() {
            break;
        }
        safe = next;
    }
    if !safe.is_empty() {
        return safe;
    }
    let fallback = fallback_doc_id.trim();
    if fallback.is_empty() {
        "module".to_string()
    } else {
        fallback.to_string()
    }
}

pub(super) fn content_disposition_filename(filename: &str) -> String {
    let cleaned: String = filename
        .chars()
        .filter(|ch| !ch.is_control() && *ch != '"' && *ch != '\\')
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "certificate.pdf".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use crate::integrations::business_offset;

    use super::{certificate_filename, content_disposition_filename, effective_sync_enabled};

    fn aest_noon(year: i32, month: u32, day: u32) -> chrono::DateTime<Utc> {
        business_offset()
            .with_ymd_and_hms(year, month, day, 12, 0, 0)
            .single()
            .expect("AEST noon exists")
            .with_timezone(&Utc)
    }

    #[test]
    fn certificate_filename_uses_staff_title_and_business_date() {
        let completed_at = aest_noon(2026, 12, 17);
        assert_eq!(
            certificate_filename("2662", "Manual Handling Refresher", "SWP-1", completed_at),
            "2662-Manual Handling Refresher-20261217.pdf",
        );
    }

    #[test]
    fn certificate_filename_rolls_utc_evening_to_next_aest_day() {
        let completed_at = Utc
            .with_ymd_and_hms(2026, 12, 22, 22, 30, 0)
            .single()
            .expect("valid UTC timestamp");
        assert_eq!(
            certificate_filename("2662", "Manual Handling", "SWP-1", completed_at),
            "2662-Manual Handling-20261223.pdf",
        );
    }

    #[test]
    fn certificate_filename_sanitizes_illegal_characters() {
        let completed_at = aest_noon(2026, 12, 17);
        assert_eq!(
            certificate_filename("2662", "  Quiz: A/B*?\n\"<ok>|  ..", "SWP-9", completed_at),
            "2662-Quiz- A-B----ok---20261217.pdf",
        );
        assert_eq!(
            certificate_filename("2662", "Hello   World...", "DOC", completed_at),
            "2662-Hello World-20261217.pdf",
        );
        assert_eq!(
            certificate_filename("2662", " \n\t... ", "SWP-9", completed_at),
            "2662-SWP-9-20261217.pdf",
        );
        assert_eq!(
            certificate_filename("2662", "...", "   ", completed_at),
            "2662-module-20261217.pdf",
        );
        assert_eq!(
            certificate_filename(
                "2662",
                "Refer to the SWP, SOP, SDS or department training",
                "DOC",
                completed_at,
            ),
            "2662-Refer to the SWP, SOP, SDS or department training-20261217.pdf",
        );
    }

    #[test]
    fn content_disposition_filename_sanitizes_quotes_and_controls() {
        assert_eq!(
            content_disposition_filename("2662-Manual Handling-20261222.pdf"),
            "2662-Manual Handling-20261222.pdf"
        );
        assert_eq!(
            content_disposition_filename("bad\"name\\here\r\n.pdf"),
            "badnamehere.pdf"
        );
        assert_eq!(content_disposition_filename("  \"\r\n "), "certificate.pdf");
    }

    #[test]
    fn effective_sync_precedence_respects_module_override() {
        assert!(!effective_sync_enabled(None, false));
        assert!(effective_sync_enabled(None, true));
        assert!(!effective_sync_enabled(Some(false), false));
        assert!(!effective_sync_enabled(Some(false), true));
        assert!(effective_sync_enabled(Some(true), false));
        assert!(effective_sync_enabled(Some(true), true));
    }
}
