use anyhow::{Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use reqwest::Client;

use super::models::{JobsResponse, Repository, WorkflowRunsResponse};

const GITHUB_API_BASE: &str = "https://api.github.com";

#[derive(Clone)]
pub struct GitHubClient {
    client: Client,
    token: String,
}

impl GitHubClient {
    pub fn new(token: String) -> Result<Self> {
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

        Ok(Self { client, token })
    }

    fn auth_header(&self) -> String {
        format!("Bearer {}", self.token)
    }

    pub async fn list_user_repos(&self) -> Result<Vec<Repository>> {
        let url = format!("{}/user/repos", GITHUB_API_BASE);
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header())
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
        let url = format!("{}/repos/{}/{}/actions/runs", GITHUB_API_BASE, owner, repo);
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header())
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
        let url = format!(
            "{}/repos/{}/{}/actions/runs/{}/jobs",
            GITHUB_API_BASE, owner, repo, run_id
        );
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header())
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
        let url = format!(
            "{}/repos/{}/{}/actions/jobs/{}/logs",
            GITHUB_API_BASE, owner, repo, job_id
        );
        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, self.auth_header())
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
