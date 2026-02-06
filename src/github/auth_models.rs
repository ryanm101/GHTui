use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Installation {
    pub id: u64,
    #[allow(dead_code)]
    pub account: Account,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct Account {
    pub login: String,
    #[serde(rename = "type")]
    pub account_type: String,
}

#[derive(Debug, Deserialize)]
pub struct InstallationToken {
    pub token: String,
    #[allow(dead_code)]
    pub expires_at: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct InstallationTokenRequest {
    pub repositories: Option<Vec<String>>,
}
