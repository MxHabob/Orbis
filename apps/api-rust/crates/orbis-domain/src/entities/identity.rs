use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityProtocol {
    GoogleOidc,
    MicrosoftEntra,
    OidcGeneric,
    LdapBind,
}

impl IdentityProtocol {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::GoogleOidc => "google_oidc",
            Self::MicrosoftEntra => "microsoft_entra",
            Self::OidcGeneric => "oidc_generic",
            Self::LdapBind => "ldap_bind",
        }
    }

    pub fn from_provider_name(provider: &str) -> Option<Self> {
        match provider.trim().to_ascii_lowercase().as_str() {
            "google" | "google-workspace" | "google_workspace" => Some(Self::GoogleOidc),
            "microsoft" | "microsoft-365" | "microsoft_365" | "entra" | "azure-ad" => {
                Some(Self::MicrosoftEntra)
            }
            "oidc" | "oidc-sso" | "oidc_sso" | "sso" | "keycloak" | "okta" | "auth0" => {
                Some(Self::OidcGeneric)
            }
            "active-directory" | "active_directory" | "ad" | "ldap" => Some(Self::LdapBind),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IdentityProvider {
    Password,
    Google,
    Apple,
    Microsoft,
    Oidc,
    ActiveDirectory,
    Custom(String),
}

impl std::fmt::Display for IdentityProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password => write!(f, "password"),
            Self::Google => write!(f, "google"),
            Self::Apple => write!(f, "apple"),
            Self::Microsoft => write!(f, "microsoft"),
            Self::Oidc => write!(f, "oidc"),
            Self::ActiveDirectory => write!(f, "active-directory"),
            Self::Custom(s) => write!(f, "{}", s),
        }
    }
}

impl From<&str> for IdentityProvider {
    fn from(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "password" => Self::Password,
            "google" | "google-workspace" | "google_workspace" => Self::Google,
            "apple" => Self::Apple,
            "microsoft" | "microsoft-365" | "microsoft_365" => Self::Microsoft,
            "oidc" | "oidc-sso" | "oidc_sso" => Self::Oidc,
            "active-directory" | "active_directory" | "ldap" => Self::ActiveDirectory,
            other => Self::Custom(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityProfile {
    #[serde(default)]
    pub subject: Option<String>,
    pub name: Option<String>,
    pub given_name: Option<String>,
    pub family_name: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
    pub picture: Option<String>,
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserIdentity {
    pub id: Uuid,
    pub user_id: Uuid,
    pub provider: IdentityProvider,
    pub provider_user_id: String,
    pub email: Option<String>,
    pub is_primary: bool,
    pub profile_data: Option<serde_json::Value>,
    pub connected_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}
