use std::collections::HashSet;
use std::fmt;
use std::mem;
use std::time::Duration;

use er::{Er, ErContextExt as _, ErResult, er_bail};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, LINK, USER_AGENT};
use reqwest::{Method, StatusCode, Url};
use serde::de::DeserializeOwned;

use super::api_types::{ErrorResponse, ValidationError};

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
pub(super) enum GitHubRequestError {
    Failed {
        method: Method,
        url: String,
    },
    RepeatedPage {
        url: String,
    },
    Body {
        method: Method,
        url: String,
        status: StatusCode,
    },
    Status {
        method: Method,
        url: String,
        status: StatusCode,
        message: String,
        already_exists: bool,
    },
}

impl GitHubRequestError {
    pub(super) fn already_exists(&self) -> bool {
        match self {
            Self::Failed { method: _, url: _ }
            | Self::RepeatedPage { url: _ }
            | Self::Body {
                method: _,
                url: _,
                status: _,
            } => false,
            Self::Status {
                method: _,
                url: _,
                status: _,
                message: _,
                already_exists,
            } => *already_exists,
        }
    }
}

pub(super) struct GitHubResponse {
    url: Url,
    status: StatusCode,
    body: Vec<u8>,
    headers: HeaderMap,
}

impl GitHubResponse {
    pub(super) fn json<T: DeserializeOwned>(&self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(&self.body)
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
            HeaderValue::from_static(concat!("groma/", env!("CARGO_PKG_VERSION"))),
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

    async fn send(
        &self,
        method: Method,
        url: Url,
        json_body: Option<serde_json::Value>,
    ) -> ErResult<GitHubResponse, GitHubRequestError> {
        tracing::debug!(%method, %url, "sending GitHub API request");
        let mut request = self
            .http
            .request(method.clone(), url.clone())
            .header(AUTHORIZATION, format!("Bearer {}", self.token));
        if let Some(json_body) = &json_body {
            request = request.json(json_body);
        }

        let mut response = request
            .send()
            .await
            .er(|| GitHubRequestError::failed(method.clone(), url.as_str()))?;
        let status = response.status();
        let response_url = response.url().clone();
        let headers = mem::take(response.headers_mut());
        let body = response
            .bytes()
            .await
            .er(|| GitHubRequestError::body(method, url.as_str(), status))?
            .to_vec();

        Ok(GitHubResponse {
            url: response_url,
            status,
            body,
            headers,
        })
    }

    pub(super) async fn send_expecting(
        &self,
        method: Method,
        url: Url,
        json_body: Option<serde_json::Value>,
        accepted_statuses: &[StatusCode],
    ) -> ErResult<GitHubResponse, GitHubRequestError> {
        let response = self.send(method.clone(), url.clone(), json_body).await?;
        if response.status.is_success() || accepted_statuses.contains(&response.status) {
            return Ok(response);
        }

        let status_error = |message, already_exists| {
            GitHubRequestError::status(
                method.clone(),
                url.as_str(),
                response.status,
                message,
                already_exists,
            )
        };
        let raw_body = || String::from_utf8_lossy(&response.body).into_owned();
        let ErrorResponse { message, errors } =
            response.json().er(|| status_error(raw_body(), false))?;

        let already_exists = response.status == StatusCode::UNPROCESSABLE_ENTITY
            && !errors.is_empty()
            && errors.iter().all(
                |ValidationError {
                     resource,
                     field,
                     code,
                     message: _,
                 }| {
                    resource.as_deref() == Some("Label")
                        && field.as_deref() == Some("name")
                        && code == "already_exists"
                },
            );
        let details: Vec<String> = errors
            .iter()
            .map(
                |ValidationError {
                     resource: _,
                     field,
                     code,
                     message,
                 }| {
                    let field = field.as_deref().unwrap_or("request");
                    match message {
                        Some(message) => format!("{field} {code} ({message})"),
                        None => format!("{field} {code}"),
                    }
                },
            )
            .collect();
        let message = message.unwrap_or_else(raw_body);
        let message = if details.is_empty() {
            message
        } else {
            format!("{message}: {}", details.join(", "))
        };

        er_bail!(status_error(message, already_exists));
    }

    pub(super) async fn get_all_pages<T: DeserializeOwned>(
        &self,
        first_page: Url,
    ) -> ErResult<Vec<T>, GitHubRequestError> {
        let mut items = Vec::new();
        let mut visited = HashSet::new();
        let mut page = Some(first_page);
        while let Some(url) = page {
            if !visited.insert(url.clone()) {
                er_bail!(GitHubRequestError::repeated_page(url.as_str()));
            }

            let error_context = || GitHubRequestError::failed(Method::GET, url.as_str());
            let response = self
                .send_expecting(Method::GET, url.clone(), None, &[])
                .await?;
            items.extend(response.json::<Vec<T>>().er(error_context)?);
            page = next_page_link(&response.url, &response.headers).er(error_context)?;
        }
        Ok(items)
    }
}

#[derive(Er)]
struct ParseLinkHeaderError {
    msg: &'static str,
}

fn next_page_link(page: &Url, headers: &HeaderMap) -> ErResult<Option<Url>, ParseLinkHeaderError> {
    for value in headers.get_all(LINK) {
        let link = value.to_str().er("invalid Link header text")?;
        for entry in link_parts(link, ',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
        {
            let (target, parameters) = entry
                .strip_prefix('<')
                .and_then(|entry| entry.split_once('>'))
                .er("expected the page URL in angle brackets")?;
            let parameters = parameters.trim_start();
            if parameters.is_empty() {
                continue;
            }
            let parameters = parameters
                .strip_prefix(';')
                .er::<ParseLinkHeaderError>("missing semicolon before Link parameters")
                .unwrap_or_else(|error| {
                    tracing::warn!(
                        %page,
                        target,
                        report = %error.er_report(),
                        "reading Link parameters without a semicolon"
                    );
                    parameters
                });
            let is_next = link_parts(parameters, ';').any(|parameter| {
                parameter.split_once('=').is_some_and(|(name, value)| {
                    name.trim().eq_ignore_ascii_case("rel")
                        && value
                            .trim()
                            .trim_matches('"')
                            .split_ascii_whitespace()
                            .any(|relation| relation.eq_ignore_ascii_case("next"))
                })
            });
            if is_next {
                return page.join(target).map(Some).er("invalid next page URL");
            }
        }
    }
    Ok(None)
}

/// Commas and semicolons inside a URL or quoted parameter belong to that value.
fn link_parts(input: &str, separator: char) -> impl Iterator<Item = &str> {
    let mut closing = None;
    let mut escaped = false;
    input.split(move |character| {
        if escaped {
            escaped = false;
            return false;
        }
        match (closing, character) {
            (None, '<') => closing = Some('>'),
            (None, '"') => closing = Some('"'),
            (None, _) => return character == separator,
            (Some('"'), '\\') => escaped = true,
            (Some(end), _) if character == end => closing = None,
            (Some(_), _) => {}
        }
        false
    })
}
