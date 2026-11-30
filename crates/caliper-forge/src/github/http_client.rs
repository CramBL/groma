use std::fmt;
use std::time::Duration;

use er::{Er, ErContextExt as _, ErResult};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, LINK, USER_AGENT};
use reqwest::{Method, StatusCode, Url};
use serde::de::DeserializeOwned;

const API_VERSION: &str = "2026-03-10";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) struct GitHubHttpClient {
    http: reqwest::Client,
    api_base_url: Url,
    token: String,
}

impl fmt::Debug for GitHubHttpClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            http: _,
            api_base_url,
            token: _,
        } = self;
        formatter
            .debug_struct("GitHubHttpClient")
            .field("api_base_url", &api_base_url.as_str())
            .field("token", &"[redacted]")
            .finish()
    }
}

#[derive(Er)]
pub struct CreateGitHubForgeError {
    pub api_base_url: String,
}

#[derive(Er)]
pub(super) struct GitHubRequestError {
    pub(super) method: Method,
    pub(super) url: String,
}

#[derive(Er)]
pub(super) struct UnexpectedStatusError {
    pub(super) status: u16,
    pub(super) message: String,
}

pub(super) struct GitHubResponse {
    pub(super) status: StatusCode,
    body: Vec<u8>,
    next_page: Option<Url>,
}

impl GitHubResponse {
    pub(super) fn json<T: DeserializeOwned>(&self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(&self.body)
    }

    fn message(&self) -> String {
        #[derive(serde::Deserialize)]
        struct ErrorBody {
            message: String,
        }
        self.json::<ErrorBody>().map_or_else(
            |_| String::from_utf8_lossy(&self.body).into_owned(),
            |ErrorBody { message }| message,
        )
    }
}

impl GitHubHttpClient {
    pub(super) fn new(api_base_url: &str, token: String) -> ErResult<Self, CreateGitHubForgeError> {
        let mut headers = HeaderMap::new();
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        headers.insert(
            "X-GitHub-Api-Version",
            HeaderValue::from_static(API_VERSION),
        );
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static(concat!("caliper-cli/", env!("CARGO_PKG_VERSION"))),
        );
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .er(api_base_url)?;
        let api_base_url = Url::parse(api_base_url).er(api_base_url)?;
        Ok(Self {
            http,
            api_base_url,
            token,
        })
    }

    pub(super) fn endpoint<'segment>(
        &self,
        segments: impl IntoIterator<Item = &'segment str>,
    ) -> Url {
        let mut url = self.api_base_url.clone();
        if let Ok(mut path) = url.path_segments_mut() {
            path.pop_if_empty().extend(segments);
        }
        url
    }

    pub(super) async fn send(
        &self,
        method: Method,
        url: Url,
        json_body: Option<serde_json::Value>,
    ) -> ErResult<GitHubResponse, GitHubRequestError> {
        let error_context = |()| (method.clone(), url.to_string());
        tracing::debug!(%method, %url, "sending GitHub API request");
        let mut request = self
            .http
            .request(method.clone(), url.clone())
            .header(AUTHORIZATION, format!("Bearer {}", self.token));
        if let Some(json_body) = &json_body {
            request = request.json(json_body);
        }
        let response = request.send().await.er(error_context)?;
        let status = response.status();
        let next_page = next_page_link(response.headers());
        let body = response.bytes().await.er(error_context)?.to_vec();
        Ok(GitHubResponse {
            status,
            body,
            next_page,
        })
    }

    pub(super) async fn send_expecting(
        &self,
        method: Method,
        url: Url,
        json_body: Option<serde_json::Value>,
        accepted_statuses: &[StatusCode],
    ) -> ErResult<GitHubResponse, GitHubRequestError> {
        let error_context = |()| (method.clone(), url.to_string());
        let response = self
            .send(method.clone(), url.clone(), json_body)
            .await
            .er(error_context)?;
        if response.status.is_success() || accepted_statuses.contains(&response.status) {
            return Ok(response);
        }
        Err(UnexpectedStatusError::new(
            response.status.as_u16(),
            response.message(),
        ))
        .er(error_context)
    }

    pub(super) async fn get_all_pages<T: DeserializeOwned>(
        &self,
        first_page: Url,
    ) -> ErResult<Vec<T>, GitHubRequestError> {
        let mut items = Vec::new();
        let mut page = Some(first_page);
        while let Some(url) = page {
            let error_context = |()| (Method::GET, url.to_string());
            let response = self
                .send_expecting(Method::GET, url.clone(), None, &[])
                .await
                .er(error_context)?;
            items.extend(response.json::<Vec<T>>().er(error_context)?);
            page = response.next_page;
        }
        Ok(items)
    }
}

fn next_page_link(headers: &HeaderMap) -> Option<Url> {
    let link = headers.get(LINK)?.to_str().ok()?;
    link.split(',').find_map(|entry| {
        let (target, parameters) = entry.split_once(';')?;
        let is_next = parameters
            .split(';')
            .any(|parameter| parameter.trim() == r#"rel="next""#);
        let target = target.trim().strip_prefix('<')?.strip_suffix('>')?;
        is_next.then(|| Url::parse(target).ok()).flatten()
    })
}
