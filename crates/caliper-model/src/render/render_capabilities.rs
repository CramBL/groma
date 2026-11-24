use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderCapabilities {
    pub callouts: CalloutSyntax,
    pub collapsible_sections: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutSyntax {
    Alerts,
    Blockquote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForgeDialect {
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitlab")]
    GitLab,
    #[serde(rename = "forgejo")]
    Forgejo,
}

impl ForgeDialect {
    #[must_use]
    pub fn render_capabilities(self) -> RenderCapabilities {
        match self {
            Self::GitHub => RenderCapabilities {
                callouts: CalloutSyntax::Alerts,
                collapsible_sections: true,
            },
            Self::GitLab | Self::Forgejo => RenderCapabilities {
                callouts: CalloutSyntax::Blockquote,
                collapsible_sections: true,
            },
        }
    }
}
