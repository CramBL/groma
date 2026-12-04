use std::env::{self, VarError};

use caliper_forge::GitHubForge;
use caliper_model::RepositoryPath;
use er::{Er, ErContextExt as _, ErResult};
use tokio::runtime::Runtime;

use crate::arguments::ForgeConnectionArguments;

pub(crate) struct ForgeConnection {
    pub(crate) forge: GitHubForge,
    pub(crate) runtime: Runtime,
    pub(crate) repository: RepositoryPath,
}

#[derive(Er)]
pub(crate) struct ConnectToForgeError {
    pub(crate) api_url: String,
}

pub(crate) fn connect_to_forge(
    ForgeConnectionArguments {
        repository,
        api_url,
        token_env,
    }: ForgeConnectionArguments,
) -> ErResult<ForgeConnection, ConnectToForgeError> {
    let error_context = |()| api_url.as_str();
    let forge = GitHubForge::builder()
        .api_base_url(&api_url)
        .token(read_token(&token_env).er(error_context)?)
        .build()
        .er(error_context)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .er(error_context)?;
    Ok(ForgeConnection {
        forge,
        runtime,
        repository,
    })
}

#[derive(Er)]
pub(crate) enum ReadTokenError {
    Missing { variable: String },
    NotUnicode { variable: String },
}

fn read_token(variable: &str) -> Result<String, ReadTokenError> {
    match env::var(variable) {
        Ok(token) if !token.is_empty() => Ok(token),
        Ok(_) | Err(VarError::NotPresent) => Err(ReadTokenError::missing(variable)),
        Err(VarError::NotUnicode(_)) => Err(ReadTokenError::not_unicode(variable)),
    }
}
