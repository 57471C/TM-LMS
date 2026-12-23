use std::time::Duration;

use chrono::{DateTime, FixedOffset, Utc};
use serde_json::{json, Map, Value};

use crate::models::Employee;

#[derive(Debug)]
pub enum IntegrationError {
    NotConfigured,
    Unavailable(String),
    Rejected(String),
}

impl std::fmt::Display for IntegrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConfigured => write!(f, "not configured"),
            Self::Unavailable(message) | Self::Rejected(message) => write!(f, "{message}"),
        }
    }
}

pub const DEFAULT_STAFF_API_BASE: &str = "https://apps.tmhpl.com.au/triplem.web/VisionAppApi";
pub const DEFAULT_STAFF_ENDPOINT: &str = "ListEmployeeDetail";
pub const DEFAULT_DOC_ENDPOINT: &str = "GetSWPDocName";
pub const DEFAULT_SWP_STATUS_ENDPOINT: &str = "ListEmployeeSWPStatus";
pub const DEFAULT_SWP_SAVE_ENDPOINT: &str = "SaveSWPCompletion";
pub const DEFAULT_FILEHOLD_ENDPOINT: &str = "AddFileHoldDocument";
pub const DEFAULT_FILEHOLD_FOLDER: &str = "Human Resources/Scanned Personnel Records/{StaffID}";
pub const DEFAULT_FILEHOLD_SCHEMA: &str = "HR-WHS";

/// Queensland AEST (UTC+10, no DST).
pub fn business_offset() -> FixedOffset {
    FixedOffset::east_opt(10 * 3600).expect("valid UTC+10 offset")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwpDocInfo {
    pub name: String,
    pub lifetime_months: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwpModuleStatus {
    pub doc_id: i64,
    pub last_completed: Option<String>,
    pub next_due: Option<String>,
    pub status: String,
}

#[derive(Clone)]
pub struct StaffApi {
    pub base: String,
    pub endpoint: String,
    pub key: String,
}

#[derive(Debug, Clone)]
pub struct FileHoldDocument {
    pub folder_path: String,
    pub schema_name: String,
    pub document_name: String,
    pub archive_name: String,
    pub metadata_json: String,
    pub metadata_value: Value,
}

#[derive(Clone)]
pub struct Integrations {
    staff_client: reqwest::Client,
    filehold_client: reqwest::Client,
    disabled: bool,
}

impl Integrations {
    pub fn from_env() -> Self {
        Self {
            staff_client: http_client(false, 20),
            filehold_client: http_client(false, 60),
            disabled: false,
        }
    }

    pub fn disabled() -> Self {
        Self {
            staff_client: http_client(false, 20),
            filehold_client: http_client(false, 60),
            disabled: true,
        }
    }

    /// POST `{base}/{endpoint}` with `{EmployeeNumber}` and header `X-API-Key`.
    /// The key is not written into the URL, the body, or the error text.
    pub async fn lookup_staff(
        &self,
        api: &StaffApi,
        staff_id: &str,
    ) -> Result<Option<Employee>, IntegrationError> {
        if self.disabled {
            return Err(IntegrationError::NotConfigured);
        }
        let url = staff_url(&api.base, &api.endpoint)?;
        if url.contains(&api.key) {
            return Err(IntegrationError::Rejected(
                "Staff API settings are invalid".into(),
            ));
        }
        let response = self
            .staff_client
            .post(&url)
            .header("accept", "application/json")
            .header("x-api-key", &api.key)
            .json(&json!({ "EmployeeNumber": staff_id }))
            .send()
            .await
            .map_err(|_| IntegrationError::Unavailable("Staff lookup failed".into()))?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if status.is_redirection() || status.is_server_error() {
            return Err(IntegrationError::Unavailable(format!(
                "Staff lookup returned {status}"
            )));
        }
        if !status.is_success() {
            return Err(IntegrationError::Rejected(format!(
                "Staff lookup returned {status}"
            )));
        }
        let body: Value = response
            .json()
            .await
            .map_err(|_| IntegrationError::Unavailable("Staff lookup was not JSON".into()))?;
        Ok(employee_from_list(&body, staff_id))
    }

    /// POST `{base}/GetSWPDocName` with `{DocID}` and header `X-API-Key`.
    pub async fn lookup_swp_doc(
        &self,
        api: &StaffApi,
        doc_id: &str,
    ) -> Result<Option<SwpDocInfo>, IntegrationError> {
        if self.disabled {
            return Err(IntegrationError::NotConfigured);
        }
        let url = staff_url(&api.base, DEFAULT_DOC_ENDPOINT)?;
        if url.contains(&api.key) {
            return Err(IntegrationError::Rejected(
                "Vision API settings are invalid".into(),
            ));
        }
        let response = self
            .staff_client
            .post(&url)
            .header("accept", "application/json")
            .header("x-api-key", &api.key)
            .json(&json!({ "DocID": doc_id }))
            .send()
            .await
            .map_err(|_| IntegrationError::Unavailable("SWP lookup failed".into()))?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if status.is_redirection() || status.is_server_error() {
            return Err(IntegrationError::Unavailable(format!(
                "SWP lookup returned {status}"
            )));
        }
        if !status.is_success() {
            return Err(IntegrationError::Rejected(format!(
                "SWP lookup returned {status}"
            )));
        }
        let body: Value = response
            .json()
            .await
            .map_err(|_| IntegrationError::Unavailable("SWP lookup was not JSON".into()))?;
        doc_info_from(&body, &api.key)
    }

    /// POST `{base}/ListEmployeeSWPStatus` with JSON `{employeeNumber, docIds}` and header `X-API-Key`.
    pub async fn list_employee_swp_status(
        &self,
        api: &StaffApi,
        employee_number: &str,
        doc_ids: &[i64],
    ) -> Result<Vec<SwpModuleStatus>, IntegrationError> {
        if self.disabled {
            return Err(IntegrationError::NotConfigured);
        }
        if doc_ids.is_empty() {
            return Ok(Vec::new());
        }
        let url = staff_url(&api.base, DEFAULT_SWP_STATUS_ENDPOINT)?;
        if url.contains(&api.key) {
            return Err(IntegrationError::Rejected(
                "Vision API settings are invalid".into(),
            ));
        }
        let response = self
            .staff_client
            .post(&url)
            .header("accept", "application/json")
            .header("x-api-key", &api.key)
            .json(&json!({
                "employeeNumber": employee_number,
                "docIds": doc_ids,
            }))
            .send()
            .await
            .map_err(|_| IntegrationError::Unavailable("SWP status lookup failed".into()))?;
        let status = response.status();
        if status.is_redirection() || status.is_server_error() {
            return Err(IntegrationError::Unavailable(format!(
                "SWP status lookup returned {status}"
            )));
        }
        if !status.is_success() {
            return Err(IntegrationError::Rejected(format!(
                "SWP status lookup returned {status}"
            )));
        }
        let body: Value = response
            .json()
            .await
            .map_err(|_| IntegrationError::Unavailable("SWP status lookup was not JSON".into()))?;
        employee_swp_statuses_from(&body, &api.key)
    }

    /// POST `{base}/SaveSWPCompletion` as form-urlencoded with header `X-API-Key`.
    pub async fn save_swp_completion(
        &self,
        api: &StaffApi,
        employee_number: &str,
        doc_id: i64,
        completed_date: &str,
        status_code: i32,
    ) -> Result<(), IntegrationError> {
        if self.disabled {
            return Err(IntegrationError::NotConfigured);
        }
        let url = staff_url(&api.base, DEFAULT_SWP_SAVE_ENDPOINT)?;
        if url.contains(&api.key) {
            return Err(IntegrationError::Rejected(
                "Vision API settings are invalid".into(),
            ));
        }
        let doc_id_text = doc_id.to_string();
        let status_text = status_code.to_string();
        let response = self
            .staff_client
            .post(&url)
            .header("accept", "application/json")
            .header("x-api-key", &api.key)
            .form(&[
                ("employeeNumber", employee_number),
                ("docId", doc_id_text.as_str()),
                ("completedDate", completed_date),
                ("status", status_text.as_str()),
            ])
            .send()
            .await
            .map_err(|_| IntegrationError::Unavailable("SWP completion update failed".into()))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        save_swp_response_result(status.as_u16(), &text, &api.key)
    }

    /// POST `{base}/AddFileHoldDocument` as `multipart/form-data` with header `X-Api-Key`.
    pub async fn upload_filehold_document(
        &self,
        api: &StaffApi,
        doc: &FileHoldDocument,
        pdf: &[u8],
    ) -> Result<String, IntegrationError> {
        if self.disabled {
            return Err(IntegrationError::NotConfigured);
        }
        let url = staff_url(&api.base, DEFAULT_FILEHOLD_ENDPOINT)?;
        if url.contains(&api.key) {
            return Err(IntegrationError::Rejected(
                "FileHold upload is not configured".into(),
            ));
        }
        let part = reqwest::multipart::Part::bytes(pdf.to_vec())
            .file_name(doc.archive_name.clone())
            .mime_str("application/pdf")
            .map_err(|err| IntegrationError::Unavailable(format!("PDF part: {err}")))?;
        let form = reqwest::multipart::Form::new()
            .text("folderPath", doc.folder_path.clone())
            .text("schemaName", doc.schema_name.clone())
            .text("documentName", doc.document_name.clone())
            .text("metadata", doc.metadata_json.clone())
            .part("file", part);
        let response = self
            .filehold_client
            .post(&url)
            .header("accept", "application/json")
            .header("X-Api-Key", &api.key)
            .multipart(form)
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    IntegrationError::Unavailable("FileHold upload timed out".into())
                } else {
                    IntegrationError::Unavailable("FileHold upload failed".into())
                }
            })?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        filehold_response_result(status.as_u16(), &text, &api.key)
    }
}

fn http_client(follow_redirects: bool, timeout_secs: u64) -> reqwest::Client {
    let redirects = if follow_redirects {
        reqwest::redirect::Policy::default()
    } else {
        reqwest::redirect::Policy::none()
    };
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .redirect(redirects)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn staff_url(base: &str, endpoint: &str) -> Result<String, IntegrationError> {
    let base = check_base_url(base)?;
    let endpoint = check_endpoint(endpoint)?;
    Ok(format!("{base}/{endpoint}"))
}

pub fn check_base_url(value: &str) -> Result<String, IntegrationError> {
    let text = value.trim();
    if text.is_empty() || text.len() > 300 {
        return Err(IntegrationError::Rejected(
            "Base URL must be an http(s) URL".into(),
        ));
    }
    let Some((scheme, rest)) = text.split_once("://") else {
        return Err(IntegrationError::Rejected(
            "Base URL must be an http(s) URL".into(),
        ));
    };
    if scheme != "https" && scheme != "http" {
        return Err(IntegrationError::Rejected(
            "Base URL must be an http(s) URL".into(),
        ));
    }
    if rest.is_empty()
        || rest.contains('@')
        || rest.contains('?')
        || rest.contains('#')
        || rest.contains(' ')
    {
        return Err(IntegrationError::Rejected(
            "Base URL cannot include a password or query".into(),
        ));
    }
    Ok(text.trim_end_matches('/').to_string())
}

pub fn check_endpoint(value: &str) -> Result<String, IntegrationError> {
    let text = value.trim();
    let ok = !text.is_empty()
        && text.len() <= 80
        && text.chars().enumerate().all(|(index, ch)| {
            ch.is_ascii_alphanumeric() || ((ch == '_' || ch == '-') && index > 0)
        });
    if !ok {
        return Err(IntegrationError::Rejected(
            "Endpoint must be a name like ListEmployeeDetail".into(),
        ));
    }
    Ok(text.to_string())
}

pub fn check_api_key(value: &str) -> Result<String, IntegrationError> {
    if value.is_empty() || value.len() > 500 || value.chars().any(|ch| ch.is_control()) {
        return Err(IntegrationError::Rejected("API key is invalid".into()));
    }
    Ok(value.to_string())
}

pub fn check_filehold_folder_template(value: &str) -> Result<String, IntegrationError> {
    let text = value.trim();
    if text.is_empty()
        || text.chars().count() > 300
        || text.contains('\\')
        || text.contains("..")
        || text.chars().any(|ch| ch.is_control())
    {
        return Err(IntegrationError::Rejected(
            "FileHold folder path is invalid".into(),
        ));
    }
    Ok(text.to_string())
}

pub fn check_filehold_schema(value: &str) -> Result<String, IntegrationError> {
    let text = value.trim();
    if text.is_empty()
        || text.chars().count() > 80
        || text.contains('/')
        || text.contains('\\')
        || text.contains('{')
        || text.contains('}')
        || text.chars().any(|ch| ch.is_control())
    {
        return Err(IntegrationError::Rejected(
            "FileHold schema name is invalid".into(),
        ));
    }
    Ok(text.to_string())
}

pub fn build_swp_filehold_document(
    folder_template: &str,
    schema_name: &str,
    employee: &Employee,
    module_title: &str,
    doc_id: &str,
    archive_filename: &str,
    completed_at: DateTime<Utc>,
) -> Result<FileHoldDocument, IntegrationError> {
    let schema = check_filehold_schema(schema_name)?;
    let expanded_folder = check_filehold_folder_template(folder_template)?
        .replace("{StaffID}", employee.staff_id.trim())
        .replace("{staff_id}", employee.staff_id.trim());
    let folder_path = expanded_folder.trim().to_string();
    if folder_path.is_empty()
        || folder_path.chars().count() > 300
        || folder_path.contains('{')
        || folder_path.contains('}')
        || folder_path.contains('\\')
        || folder_path.contains("..")
        || folder_path.chars().any(|ch| ch.is_control())
    {
        return Err(IntegrationError::Rejected(
            "FileHold folder path is not ready".into(),
        ));
    }

    let archive_name = archive_filename.trim().to_string();
    let document_name = strip_pdf_extension(&archive_name).trim().to_string();
    if document_name.is_empty() {
        return Err(IntegrationError::Rejected(
            "FileHold document name is not ready".into(),
        ));
    }

    let doc_desc = {
        let trimmed = module_title.trim();
        if trimmed.is_empty() {
            doc_id.trim().to_string()
        } else {
            trimmed.to_string()
        }
    };
    let file_date = completed_at
        .with_timezone(&business_offset())
        .format("%Y-%m-%d")
        .to_string();

    let mut pairs = Map::new();
    pairs.insert("Document Description".into(), Value::String(doc_desc));
    let staff_trimmed = employee.staff_id.trim();
    if !staff_trimmed.is_empty() && staff_trimmed.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(number) = staff_trimmed.parse::<i64>() {
            pairs.insert("Employee Number".into(), Value::Number(number.into()));
        }
    }
    pairs.insert(
        "Employee Name".into(),
        Value::String(employee.name.trim().to_string()),
    );
    // FileHold's HR-WHS schema requires the trailing space on "Work Area ".
    pairs.insert(
        "Work Area ".into(),
        Value::String(employee.work_area.trim().to_string()),
    );
    pairs.insert(
        "Document Group".into(),
        Value::String("WHS Training".to_string()),
    );
    pairs.insert(
        "Key Word Search".into(),
        Value::String(document_name.clone()),
    );
    pairs.insert("FileDate".into(), Value::String(file_date));

    let metadata_value = Value::Object(pairs);
    let metadata_json = serde_json::to_string(&metadata_value)
        .map_err(|_| IntegrationError::Unavailable("FileHold metadata encoding failed".into()))?;

    Ok(FileHoldDocument {
        folder_path,
        schema_name: schema,
        document_name,
        archive_name,
        metadata_json,
        metadata_value,
    })
}

fn strip_pdf_extension(filename: &str) -> &str {
    if filename.len() >= 4 && filename[filename.len() - 4..].eq_ignore_ascii_case(".pdf") {
        &filename[..filename.len() - 4]
    } else {
        filename
    }
}

fn clean_public_message(text: &str, token: &str) -> Option<String> {
    let mut out = String::new();
    for ch in text.chars() {
        if !ch.is_control() {
            out.push(ch);
        }
    }
    if !token.is_empty() {
        out = out.replace(token, "");
    }
    let trimmed: String = out.trim().chars().take(240).collect();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn json_error_message(parsed: &Value, token: &str) -> Option<String> {
    let obj = parsed.as_object()?;
    for key in [
        "message", "error", "Message", "title", "Error", "detail", "Detail", "Title",
    ] {
        if let Some(text) = obj.get(key).and_then(Value::as_str) {
            if let Some(clean) = clean_public_message(text, token) {
                return Some(clean);
            }
        }
    }
    match obj.get("data") {
        Some(Value::String(text)) => clean_public_message(text, token),
        Some(Value::Object(data)) => {
            for key in ["message", "error"] {
                if let Some(text) = data.get(key).and_then(Value::as_str) {
                    if let Some(clean) = clean_public_message(text, token) {
                        return Some(clean);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn filehold_response_result(
    status: u16,
    body: &str,
    token: &str,
) -> Result<String, IntegrationError> {
    let parsed: Option<Value> = if body.len() <= 100_000 {
        serde_json::from_str(body).ok()
    } else {
        None
    };
    if matches!(status, 200 | 201 | 204) {
        if let Some(Value::Object(ref obj)) = parsed {
            if let Some(status_text) = obj.get("status").and_then(Value::as_str) {
                if !status_text.eq_ignore_ascii_case("ok") {
                    let message = parsed
                        .as_ref()
                        .and_then(|v| json_error_message(v, token))
                        .or_else(|| clean_public_message(status_text, token))
                        .unwrap_or_else(|| "FileHold upload was refused".to_string());
                    return Err(IntegrationError::Rejected(message));
                }
            }
        }
        return Ok(document_id_from(body).unwrap_or_else(|| "uploaded".to_string()));
    }
    let message = parsed
        .as_ref()
        .and_then(|v| json_error_message(v, token))
        .unwrap_or_else(|| format!("FileHold upload failed (HTTP {status})"));
    if (300..400).contains(&status) || status >= 500 {
        Err(IntegrationError::Unavailable(message))
    } else {
        Err(IntegrationError::Rejected(message))
    }
}

fn parse_positive_months(value: Option<&Value>) -> Option<i32> {
    let raw = match value? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }?;
    if raw > 0 {
        i32::try_from(raw).ok()
    } else {
        None
    }
}

fn doc_info_from(body: &Value, token: &str) -> Result<Option<SwpDocInfo>, IntegrationError> {
    let Some(status) = body.get("status").and_then(Value::as_str) else {
        return Ok(None);
    };
    if status.eq_ignore_ascii_case("ok") {
        let Some(data) = body.get("data") else {
            return Ok(None);
        };
        let Some(name) = text_field(data, &["SWPName"]) else {
            return Ok(None);
        };
        let trimmed = name.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > 240
            || trimmed.chars().any(|ch| ch.is_control())
        {
            return Ok(None);
        }
        let lifetime_months = data
            .as_object()
            .and_then(|obj| {
                obj.get("Lifetime").or_else(|| {
                    obj.iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case("Lifetime"))
                        .map(|(_, v)| v)
                })
            })
            .and_then(|v| parse_positive_months(Some(v)));
        return Ok(Some(SwpDocInfo {
            name: trimmed.to_string(),
            lifetime_months,
        }));
    }
    let lower = status.to_ascii_lowercase();
    if lower.contains("key") || lower.contains("unauth") {
        let message =
            clean_public_message(status, token).unwrap_or_else(|| "SWP lookup was rejected".into());
        return Err(IntegrationError::Rejected(message));
    }
    Ok(None)
}

fn employee_swp_statuses_from(
    body: &Value,
    token: &str,
) -> Result<Vec<SwpModuleStatus>, IntegrationError> {
    let Some(status) = body.get("status").and_then(Value::as_str) else {
        return Err(IntegrationError::Unavailable(
            "SWP status response was missing status".into(),
        ));
    };
    if !status.eq_ignore_ascii_case("ok") {
        let message = json_error_message(body, token)
            .or_else(|| clean_public_message(status, token))
            .unwrap_or_else(|| "SWP status lookup was rejected".into());
        return Err(IntegrationError::Rejected(message));
    }
    let Some(rows) = body.get("data").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(obj) = row.as_object() else {
            continue;
        };
        let doc_id = obj
            .get("DocID")
            .or_else(|| {
                obj.iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("DocID"))
                    .map(|(_, v)| v)
            })
            .and_then(|v| match v {
                Value::Number(n) => n.as_i64(),
                Value::String(s) => s.trim().parse::<i64>().ok(),
                _ => None,
            });
        let Some(doc_id) = doc_id else {
            continue;
        };
        let status_label = text_field(row, &["Status"]).unwrap_or_default();
        let last_completed = text_field(row, &["LastCompleted"]).map(|s| s.trim().to_string());
        let next_due = text_field(row, &["NextDue"]).map(|s| s.trim().to_string());
        out.push(SwpModuleStatus {
            doc_id,
            last_completed: last_completed.filter(|s| !s.is_empty()),
            next_due: next_due.filter(|s| !s.is_empty()),
            status: status_label.trim().to_string(),
        });
    }
    Ok(out)
}

fn save_swp_response_result(
    status: u16,
    body: &str,
    token: &str,
) -> Result<(), IntegrationError> {
    let parsed: Option<Value> = if body.len() <= 100_000 {
        serde_json::from_str(body).ok()
    } else {
        None
    };
    if matches!(status, 200 | 201 | 204) {
        if let Some(ref value) = parsed {
            if let Some(status_text) = value.get("status").and_then(Value::as_str) {
                if status_text.eq_ignore_ascii_case("ok") {
                    return Ok(());
                }
                let message = json_error_message(value, token)
                    .or_else(|| clean_public_message(status_text, token))
                    .unwrap_or_else(|| "SWP update was refused".to_string());
                return Err(IntegrationError::Rejected(message));
            }
        }
        let message = clean_public_message(body, token)
            .unwrap_or_else(|| "SWP update returned unexpected response".to_string());
        return Err(IntegrationError::Unavailable(message));
    }
    let message = parsed
        .as_ref()
        .and_then(|v| json_error_message(v, token))
        .unwrap_or_else(|| format!("SWP update failed (HTTP {status})"));
    if (300..400).contains(&status) || status >= 500 {
        Err(IntegrationError::Unavailable(message))
    } else {
        Err(IntegrationError::Rejected(message))
    }
}

fn employee_from_list(body: &Value, staff_id: &str) -> Option<Employee> {
    if !body
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("ok"))
    {
        return None;
    }
    let data = body.get("data")?;
    let name = text_field(data, &["EmployeeName"]).unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    let work_area = text_field(data, &["WorkArea"]).unwrap_or_default();
    Some(Employee {
        staff_id: staff_id.to_string(),
        name,
        work_area,
    })
}

fn text_field(body: &Value, keys: &[&str]) -> Option<String> {
    let obj = body.as_object()?;
    for key in keys {
        if let Some(value) = obj.get(*key).and_then(Value::as_str) {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    for (key, value) in obj {
        if keys.iter().any(|want| key.eq_ignore_ascii_case(want)) {
            if let Some(text) = value.as_str() {
                if !text.is_empty() {
                    return Some(text.to_string());
                }
            }
        }
    }
    None
}

fn document_id_from(text: &str) -> Option<String> {
    let json: Value = serde_json::from_str(text).ok()?;
    let candidates = [Some(&json), json.get("data")];
    for container in candidates.into_iter().flatten() {
        for key in [
            "documentId",
            "DocumentId",
            "id",
            "metadataVersionId",
            "documentVersionId",
        ] {
            if let Some(value) = container.get(key) {
                if let Some(text) = value.as_str() {
                    if !text.is_empty() {
                        return Some(text.to_string());
                    }
                }
                if let Some(n) = value.as_i64() {
                    return Some(n.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    #[test]
    fn staff_url_joins_base_and_endpoint() {
        let url = staff_url(DEFAULT_STAFF_API_BASE, DEFAULT_STAFF_ENDPOINT).unwrap();
        assert_eq!(
            url,
            "https://apps.tmhpl.com.au/triplem.web/VisionAppApi/ListEmployeeDetail"
        );
    }

    #[test]
    fn staff_url_rejects_secrets_in_the_address() {
        assert!(check_base_url("https://user:secret@apps.example/api").is_err());
        assert!(check_base_url("https://apps.example/api?token=secret").is_err());
        assert!(check_endpoint("List/Employee").is_err());
        assert!(check_api_key("bad\nkey").is_err());
    }

    #[test]
    fn list_employee_detail_reads_name_and_area() {
        let body = json!({
            "status": "ok",
            "data": { "EmployeeName": "Jane Carter", "WorkArea": "Workshop" }
        });
        let employee = employee_from_list(&body, "1001").unwrap();
        assert_eq!(employee.name, "Jane Carter");
        assert_eq!(employee.work_area, "Workshop");
        assert!(employee_from_list(&json!({"status": "ok", "data": {}}), "1001").is_none());
        assert!(employee_from_list(&json!({"status": "error"}), "1001").is_none());
    }

    #[test]
    fn doc_info_from_parses_swp_name_lifetime_and_auth_failures() {
        let with_lifetime = json!({
            "status": "ok",
            "data": { "SWPName": "SWP-ALU - Monorail", "Lifetime": 12 }
        });
        assert_eq!(
            doc_info_from(&with_lifetime, "secret").unwrap(),
            Some(SwpDocInfo {
                name: "SWP-ALU - Monorail".to_string(),
                lifetime_months: Some(12),
            })
        );
        let zero_lifetime = json!({
            "status": "ok",
            "data": { "SWPName": "Test Video Module #1", "Lifetime": 0 }
        });
        assert_eq!(
            doc_info_from(&zero_lifetime, "secret").unwrap(),
            Some(SwpDocInfo {
                name: "Test Video Module #1".to_string(),
                lifetime_months: None,
            })
        );
        let missing_lifetime = json!({
            "status": "ok",
            "data": { "SWPName": "VT - LMS Test ID", "Lifetime": null }
        });
        assert_eq!(
            doc_info_from(&missing_lifetime, "secret").unwrap(),
            Some(SwpDocInfo {
                name: "VT - LMS Test ID".to_string(),
                lifetime_months: None,
            })
        );
        assert_eq!(
            doc_info_from(&json!({"status": "ok", "data": {}}), "secret").unwrap(),
            None
        );
        assert_eq!(
            doc_info_from(&json!({"status": "not found"}), "secret").unwrap(),
            None
        );
        let err = doc_info_from(&json!({"status": "Missing API Key secret"}), "secret")
            .err()
            .expect("expected auth rejection");
        assert!(!err.to_string().contains("secret"));
    }

    #[test]
    fn employee_swp_statuses_from_parses_rows_and_rejects_errors() {
        let body = json!({
            "status": "ok",
            "data": [
                {
                    "DocID": 31,
                    "SWPName": "Cutting Knives",
                    "LastCompleted": "2024-07-22",
                    "NextDue": "2027-07-22",
                    "Status": "Current"
                },
                {
                    "DocID": "565",
                    "LastCompleted": "",
                    "NextDue": null,
                    "Status": "Over Due"
                }
            ]
        });
        let rows = employee_swp_statuses_from(&body, "tok").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            SwpModuleStatus {
                doc_id: 31,
                last_completed: Some("2024-07-22".into()),
                next_due: Some("2027-07-22".into()),
                status: "Current".into(),
            }
        );
        assert_eq!(
            rows[1],
            SwpModuleStatus {
                doc_id: 565,
                last_completed: None,
                next_due: None,
                status: "Over Due".into(),
            }
        );
        let err = employee_swp_statuses_from(&json!({"status": "Invalid key tok"}), "tok")
            .err()
            .expect("expected rejection");
        assert!(!err.to_string().contains("tok"));
    }

    #[test]
    fn save_swp_response_result_handles_ok_and_unlinked_rejection() {
        assert!(save_swp_response_result(200, r#"{"status":"ok"}"#, "tok").is_ok());
        let err = save_swp_response_result(
            200,
            r#"{"status":"Employee 2662 is not assigned to DocID 565."}"#,
            "tok",
        )
        .err()
        .expect("should reject unlinked employee");
        assert_eq!(err.to_string(), "Employee 2662 is not assigned to DocID 565.");
        let err500 = save_swp_response_result(502, r#"{"status":"boom tok"}"#, "tok")
            .err()
            .expect("5xx should be unavailable");
        assert!(matches!(err500, IntegrationError::Unavailable(_)));
        assert!(!err500.to_string().contains("tok"));
    }

    #[test]
    fn build_swp_filehold_document_matches_whs_swp_schema() {
        let employee = Employee {
            staff_id: "2662".into(),
            name: "Jane Carter".into(),
            work_area: "Alum Processing (ALU)".into(),
        };
        let completed_at = business_offset()
            .with_ymd_and_hms(2026, 12, 21, 14, 0, 0)
            .single()
            .unwrap()
            .with_timezone(&Utc);
        let doc = build_swp_filehold_document(
            DEFAULT_FILEHOLD_FOLDER,
            DEFAULT_FILEHOLD_SCHEMA,
            &employee,
            "VT - LMS Test ID",
            "565",
            "2662-VT - LMS Test ID-20261221.pdf",
            completed_at,
        )
        .unwrap();
        assert_eq!(doc.folder_path, "Human Resources/Scanned Personnel Records/2662");
        assert_eq!(doc.schema_name, "HR-WHS");
        assert_eq!(doc.document_name, "2662-VT - LMS Test ID-20261221");
        assert_eq!(doc.archive_name, "2662-VT - LMS Test ID-20261221.pdf");
        assert_eq!(
            doc.metadata_value,
            json!({
                "Document Description": "VT - LMS Test ID",
                "Employee Number": 2662,
                "Employee Name": "Jane Carter",
                "Work Area ": "Alum Processing (ALU)",
                "Document Group": "WHS Training",
                "Key Word Search": "2662-VT - LMS Test ID-20261221",
                "FileDate": "2026-12-21",
            })
        );
    }

    #[test]
    fn filehold_response_result_validates_status_and_strips_token() {
        assert_eq!(
            filehold_response_result(200, r#"{"status":"ok","data":{"documentId":42}}"#, "tok")
                .unwrap(),
            "42"
        );
        assert_eq!(filehold_response_result(204, "", "tok").unwrap(), "uploaded");
        assert_eq!(filehold_response_result(200, "OK", "tok").unwrap(), "uploaded");
        let err = filehold_response_result(
            200,
            r#"{"status":"error","data":{"message":"Bad schema tok"}}"#,
            "tok",
        )
        .err()
        .expect("should reject non-ok status");
        assert!(!err.to_string().contains("tok"));
        assert!(err.to_string().contains("Bad schema"));
        let err500 = filehold_response_result(502, r#"{"message":"gateway tok"}"#, "tok")
            .err()
            .expect("5xx should fail");
        assert!(matches!(err500, IntegrationError::Unavailable(_)));
        assert!(!err500.to_string().contains("tok"));
    }

    #[test]
    fn business_offset_rolls_utc_evening_to_next_aest_day() {
        let employee = Employee {
            staff_id: "2662".into(),
            name: "Jane Carter".into(),
            work_area: "Alum Processing (ALU)".into(),
        };
        let completed_at = Utc
            .with_ymd_and_hms(2026, 12, 22, 22, 30, 0)
            .single()
            .unwrap();
        let doc = build_swp_filehold_document(
            DEFAULT_FILEHOLD_FOLDER,
            DEFAULT_FILEHOLD_SCHEMA,
            &employee,
            "VT - LMS Test ID",
            "565",
            "2662-VT - LMS Test ID-20261223.pdf",
            completed_at,
        )
        .unwrap();
        assert_eq!(doc.metadata_value["FileDate"], "2026-12-23");
    }

    #[tokio::test]
    async fn disabled_integrations_short_circuit_without_network() {
        let integrations = Integrations::disabled();
        let api = StaffApi {
            base: "http://127.0.0.1:1".into(),
            endpoint: DEFAULT_STAFF_ENDPOINT.into(),
            key: "test-key".into(),
        };
        let employee = Employee {
            staff_id: "1001".into(),
            name: "Test".into(),
            work_area: "QHS".into(),
        };
        let doc = build_swp_filehold_document(
            DEFAULT_FILEHOLD_FOLDER,
            DEFAULT_FILEHOLD_SCHEMA,
            &employee,
            "Doc",
            "1",
            "1001-Doc-20261223.pdf",
            Utc::now(),
        )
        .unwrap();
        assert!(matches!(
            integrations.lookup_staff(&api, "1001").await,
            Err(IntegrationError::NotConfigured)
        ));
        assert!(matches!(
            integrations.lookup_swp_doc(&api, "1").await,
            Err(IntegrationError::NotConfigured)
        ));
        assert!(matches!(
            integrations
                .list_employee_swp_status(&api, "1001", &[1])
                .await,
            Err(IntegrationError::NotConfigured)
        ));
        assert!(matches!(
            integrations
                .save_swp_completion(&api, "1001", 1, "2026-12-23", 2)
                .await,
            Err(IntegrationError::NotConfigured)
        ));
        assert!(matches!(
            integrations.upload_filehold_document(&api, &doc, b"%PDF").await,
            Err(IntegrationError::NotConfigured)
        ));
    }
}
