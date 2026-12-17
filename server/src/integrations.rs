use std::time::Duration;

use serde_json::{json, Value};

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

#[derive(Clone)]
pub struct StaffApi {
    pub base: String,
    pub endpoint: String,
    pub key: String,
}

#[derive(Clone)]
pub struct Integrations {
    client: reqwest::Client,
    staff_client: reqwest::Client,
    swp_base: Option<String>,
    swp_key: Option<String>,
    filehold_base: Option<String>,
    filehold_user: Option<String>,
    filehold_password: Option<String>,
    filehold_schema: String,
    filehold_upload_path: String,
}

impl Integrations {
    pub fn from_env() -> Self {
        Self {
            client: http_client(true),
            staff_client: http_client(false),
            swp_base: nonempty("SWP_BASE_URL"),
            swp_key: nonempty("SWP_API_KEY"),
            filehold_base: nonempty("FILEHOLD_BASE_URL"),
            filehold_user: nonempty("FILEHOLD_USERNAME"),
            filehold_password: nonempty("FILEHOLD_PASSWORD"),
            filehold_schema: nonempty("FILEHOLD_SCHEMA").unwrap_or_else(|| "HR-WHS".to_string()),
            filehold_upload_path: nonempty("FILEHOLD_UPLOAD_PATH")
                .unwrap_or_else(|| "/documents".to_string()),
        }
    }

    pub fn disabled() -> Self {
        Self {
            client: http_client(true),
            staff_client: http_client(false),
            swp_base: None,
            swp_key: None,
            filehold_base: None,
            filehold_user: None,
            filehold_password: None,
            filehold_schema: "HR-WHS".to_string(),
            filehold_upload_path: "/documents".to_string(),
        }
    }

    /// POST `{base}/{endpoint}` with `{EmployeeNumber}` and header `X-API-Key`.
    /// The key is not written into the URL, the body, or the error text.
    pub async fn lookup_staff(
        &self,
        api: &StaffApi,
        staff_id: &str,
    ) -> Result<Option<Employee>, IntegrationError> {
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

    pub async fn update_completion(
        &self,
        employee_id: &str,
        doc_id: &str,
        last_completed: &str,
        status: &str,
    ) -> Result<(), IntegrationError> {
        let Some(base) = &self.swp_base else {
            return Err(IntegrationError::NotConfigured);
        };
        let url = format!("{}/completions", trim_slash(base));
        let mut request = self.client.post(url).json(&json!({
            "employee_id": employee_id,
            "doc_id": doc_id,
            "last_completed": last_completed,
            "status": status,
        }));
        if let Some(key) = &self.swp_key {
            request = request.bearer_auth(key);
        }
        let response = request
            .send()
            .await
            .map_err(|err| IntegrationError::Unavailable(format!("SWP update failed: {err}")))?;
        if response.status().is_success() {
            return Ok(());
        }
        let code = response.status();
        let text = response.text().await.unwrap_or_default();
        let message = format!("SWP update returned {code}: {}", trim_msg(&text));
        if code.is_server_error() {
            Err(IntegrationError::Unavailable(message))
        } else {
            Err(IntegrationError::Rejected(message))
        }
    }

    pub async fn upload_pdf(
        &self,
        filename: &str,
        pdf: &[u8],
        metadata: &Value,
    ) -> Result<String, IntegrationError> {
        let Some(base) = &self.filehold_base else {
            return Err(IntegrationError::NotConfigured);
        };
        let (user, password) = match (&self.filehold_user, &self.filehold_password) {
            (Some(user), Some(password)) => (user, password),
            _ => {
                return Err(IntegrationError::Unavailable(
                    "FileHold username and password are not set".into(),
                ))
            }
        };
        let session = self.filehold_session(base, user, password).await?;
        let path = if self.filehold_upload_path.starts_with('/') {
            self.filehold_upload_path.clone()
        } else {
            format!("/{}", self.filehold_upload_path)
        };
        let url = format!("{}{path}", trim_slash(base));
        let part = reqwest::multipart::Part::bytes(pdf.to_vec())
            .file_name(filename.to_string())
            .mime_str("application/pdf")
            .map_err(|err| IntegrationError::Unavailable(format!("PDF part: {err}")))?;
        let form = reqwest::multipart::Form::new()
            .part("file", part)
            .text("schema", self.filehold_schema.clone())
            .text("DocumentSchema", self.filehold_schema.clone())
            .text("metadata", metadata.to_string());
        let response = self
            .client
            .post(url)
            .bearer_auth(&session)
            .multipart(form)
            .send()
            .await
            .map_err(|err| {
                IntegrationError::Unavailable(format!("FileHold upload failed: {err}"))
            })?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            let message = format!("FileHold upload returned {status}: {}", trim_msg(&text));
            return if status.is_server_error() {
                Err(IntegrationError::Unavailable(message))
            } else {
                Err(IntegrationError::Rejected(message))
            };
        }
        Ok(document_id_from(&text).unwrap_or_else(|| "uploaded".to_string()))
    }

    async fn filehold_session(
        &self,
        base: &str,
        username: &str,
        password: &str,
    ) -> Result<String, IntegrationError> {
        let url = format!("{}/auth/session", trim_slash(base));
        let response = self
            .client
            .post(url)
            .json(&json!({
                "username": username,
                "password": password,
                "clientType": "CustomClient",
                "clientBuildNumber": "tm-lms",
                "clientVersion": "0.1.0",
            }))
            .send()
            .await
            .map_err(|err| IntegrationError::Unavailable(format!("FileHold auth failed: {err}")))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| IntegrationError::Unavailable(format!("FileHold auth body: {err}")))?;
        if !status.is_success() {
            return Err(IntegrationError::Rejected(format!(
                "FileHold auth returned {status}: {}",
                trim_msg(&text)
            )));
        }
        session_guid(&text).ok_or_else(|| {
            IntegrationError::Unavailable("FileHold auth response had no session GUID".into())
        })
    }
}

fn http_client(follow_redirects: bool) -> reqwest::Client {
    let redirects = if follow_redirects {
        reqwest::redirect::Policy::default()
    } else {
        reqwest::redirect::Policy::none()
    };
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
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

fn nonempty(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn trim_slash(value: &str) -> &str {
    value.trim_end_matches('/')
}

fn trim_msg(text: &str) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    compact.chars().take(300).collect()
}

fn employee_from_list(body: &Value, staff_id: &str) -> Option<Employee> {
    if body.get("status").and_then(Value::as_str) != Some("ok") {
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

fn session_guid(text: &str) -> Option<String> {
    let trimmed = text.trim().trim_matches('"');
    if looks_like_guid(trimmed) {
        return Some(trimmed.to_string());
    }
    let json: Value = serde_json::from_str(text).ok()?;
    for key in [
        "sessionId",
        "session_id",
        "guid",
        "token",
        "id",
        "data",
        "result",
    ] {
        if let Some(value) = json.get(key).and_then(Value::as_str) {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    if let Some(obj) = json.as_object() {
        for (key, value) in obj {
            if key.to_ascii_lowercase().contains("session") || key.eq_ignore_ascii_case("guid") {
                if let Some(text) = value.as_str() {
                    if !text.is_empty() {
                        return Some(text.to_string());
                    }
                }
            }
        }
    }
    None
}

fn looks_like_guid(value: &str) -> bool {
    let hexish = value.len() >= 32 && value.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    hexish && value.chars().any(|c| c == '-')
        || (value.len() >= 32 && value.chars().all(|c| c.is_ascii_hexdigit()))
}

fn document_id_from(text: &str) -> Option<String> {
    let json: Value = serde_json::from_str(text).ok()?;
    for key in [
        "documentId",
        "DocumentId",
        "id",
        "metadataVersionId",
        "documentVersionId",
    ] {
        if let Some(value) = json.get(key) {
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
    None
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
