use anyhow::{Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use reqwest::Client;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

use super::auth_models::{Installation, InstallationToken};
use super::models::{JobsResponse, Repository, WorkflowRunsResponse};
use super::generate_jwt;
use crate::config::GitHubAuth;

const GITHUB_API_BASE: &str = "https://api.github.com";

enum AuthMethod {
    PersonalAccessToken(String),
    GitHubApp {
        app_id: u64,
        private_key_path: String,
        installation_id: Option<u64>,
        cached_token: Option<(String, u64)>, // (token, expiration timestamp)
    },
}

#[derive(Clone)]
pub struct GitHubClient {
    client: Client,
    auth: Arc<Mutex<AuthMethod>>,
}

impl GitHubClient {
    pub fn new(auth_config: GitHubAuth) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("ghtui"));
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );

        let client = Client::builder()
            .default_headers(headers)
            .build()
            .context("Failed to create HTTP client")?;

        let auth = match auth_config {
            GitHubAuth::PersonalAccessToken { token } => AuthMethod::PersonalAccessToken(token),
            GitHubAuth::GitHubApp {
                app_id,
                private_key_path,
                installation_id,
            } => AuthMethod::GitHubApp {
                app_id,
                private_key_path,
                installation_id,
                cached_token: None,
            },
        };

        Ok(Self { client, auth: Arc::new(Mutex::new(auth)) })
    }

    async fn get_auth_token(&self) -> Result<String> {
        let mut auth = self.auth.lock().await;
        match &mut *auth {
            AuthMethod::PersonalAccessToken(token) => Ok(token.clone()),
            AuthMethod::GitHubApp {
                app_id,
                private_key_path,
                installation_id,
                cached_token,
            } => {
                // Check if we have a valid cached token
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .context("Failed to get current time")?
                    .as_secs();

                if let Some((token, expiration)) = cached_token {
                    // Token expires in less than 5 minutes, refresh it
                    if *expiration > now + 300 {
                        return Ok(token.clone());
                    }
                }

                // Generate JWT
                let jwt = generate_jwt(*app_id, private_key_path)?;

                // Get installation ID if not provided
                let inst_id = if let Some(id) = installation_id {
                    *id
                } else {
                    // List installations and use the first one
                    let installations = self.list_installations(&jwt).await?;
                    if installations.is_empty() {
                        anyhow::bail!("No GitHub App installations found");
                    }
                    installations[0].id
                };

                // Get installation token
                let inst_token = self.get_installation_token(&jwt, inst_id).await?;
                
                // Parse expiration from ISO 8601 timestamp
                let exp_time = now + 3600; // Default to 1 hour

                // Cache the token
                *cached_token = Some((inst_token.token.clone(), exp_time));

                Ok(inst_token.token)
            }
        }
    }

    fn auth_header(&self, token: &str) -> String {
        format!("Bearer {}", token)
    }

    async fn list_installations(&self, jwt: &str) -> Result<Vec<Installation>> {
        let url = format!("{}/app/installations", GITHUB_API_BASE);
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header(jwt))
            .send()
            .await
            .context("Failed to fetch installations")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("GitHub API error ({}): {}", status, body);
        }

        let installations = response
            .json::<Vec<Installation>>()
            .await
            .context("Failed to parse installations response")?;

        Ok(installations)
    }

    async fn get_installation_token(&self, jwt: &str, installation_id: u64) -> Result<InstallationToken> {
        let url = format!(
            "{}/app/installations/{}/access_tokens",
            GITHUB_API_BASE, installation_id
        );
        let response = self
            .client
            .post(&url)
            .header(AUTHORIZATION, self.auth_header(jwt))
            .send()
            .await
            .context("Failed to create installation token")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("GitHub API error ({}): {}", status, body);
        }

        let token = response
            .json::<InstallationToken>()
            .await
            .context("Failed to parse installation token response")?;

        Ok(token)
    }

    pub async fn list_user_repos(&self) -> Result<Vec<Repository>> {
        let token = self.get_auth_token().await?;
        let url = format!("{}/user/repos", GITHUB_API_BASE);
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header(&token))
            .query(&[("per_page", "100"), ("sort", "updated")])
            .send()
            .await
            .context("Failed to fetch repositories")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("GitHub API error ({}): {}", status, body);
        }

        let repos = response
            .json::<Vec<Repository>>()
            .await
            .context("Failed to parse repositories response")?;

        Ok(repos)
    }

    pub async fn list_workflow_runs(
        &self,
        owner: &str,
        repo: &str,
        per_page: u32,
    ) -> Result<WorkflowRunsResponse> {
        let token = self.get_auth_token().await?;
        let url = format!("{}/repos/{}/{}/actions/runs", GITHUB_API_BASE, owner, repo);
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header(&token))
            .query(&[("per_page", per_page.to_string().as_str())])
            .send()
            .await
            .context("Failed to fetch workflow runs")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("GitHub API error ({}): {}", status, body);
        }

        let runs = response
            .json::<WorkflowRunsResponse>()
            .await
            .context("Failed to parse workflow runs response")?;

        Ok(runs)
    }

    pub async fn list_jobs_for_run(
        &self,
        owner: &str,
        repo: &str,
        run_id: u64,
    ) -> Result<JobsResponse> {
        let token = self.get_auth_token().await?;
        let url = format!(
            "{}/repos/{}/{}/actions/runs/{}/jobs",
            GITHUB_API_BASE, owner, repo, run_id
        );
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header(&token))
            .send()
            .await
            .context("Failed to fetch jobs")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("GitHub API error ({}): {}", status, body);
        }

        let jobs = response
            .json::<JobsResponse>()
            .await
            .context("Failed to parse jobs response")?;

        Ok(jobs)
    }

    pub async fn get_job_logs(&self, owner: &str, repo: &str, job_id: u64) -> Result<String> {
        let token = self.get_auth_token().await?;
        let url = format!(
            "{}/repos/{}/{}/actions/jobs/{}/logs",
            GITHUB_API_BASE, owner, repo, job_id
        );
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header(&token))
            .send()
            .await
            .context("Failed to fetch job logs")?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("GitHub API error ({}): {}", status, body);
        }

        let logs = response
            .text()
            .await
            .context("Failed to read job logs")?;

        Ok(logs)
    }
}
