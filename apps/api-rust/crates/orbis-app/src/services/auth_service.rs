use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use orbis_domain::entities::device::{DeviceType, UserDevice};
use orbis_domain::entities::identity::{IdentityProtocol, IdentityProvider, UserIdentity};
use orbis_domain::entities::mfa::{MfaEnrollmentResult, MfaFactor, MfaRecoveryCode, MfaType};
use orbis_domain::entities::person::Person;
use orbis_domain::entities::session::{ClientPlatform, Session};
use orbis_domain::entities::settings::{
    PlatformSessionPolicy, SecuritySettings, SessionConcurrencyStrategy,
};
use orbis_domain::entities::user::User;
use orbis_domain::errors::DomainError;
use orbis_domain::iam::permission::Permission;
use serde::{Deserialize, Serialize};

use crate::context::RequestContext;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{
    AcademicPeriodRepository, EmployeeRepository, EnrollmentRepository, IntegrationRepository,
    MfaFactorRepository, MfaRecoveryCodeRepository, OrganizationRepository, PersonRepository,
    SectionRepository, SectionSubjectRepository, SessionRepository, SettingsRepository,
    StudentGuardianRepository, StudentRepository, UserDeviceRepository, UserIdentityRepository,
    UserRepository,
};
use crate::ports::security::{
    IdentityAssertion, IdentityGatewayConfig, OidcService, PasswordHasher, TokenService,
    TotpService,
};

pub fn hash_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hex::encode(hasher.finalize())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionClientMetadata {
    pub platform: ClientPlatform,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub device_browser: Option<String>,
    pub client_ip: Option<String>,
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMetadataDto {
    pub session_id: Uuid,
    pub platform: ClientPlatform,
    pub expires_at: DateTime<Utc>,
    pub idle_expires_at: Option<DateTime<Utc>>,
    pub absolute_expires_at: DateTime<Utc>,
    pub idle_timeout_minutes: u32,
    pub warning_before_expiry_seconds: u32,
    pub server_time: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveSessionInfoDto {
    pub id: Uuid,
    pub platform: ClientPlatform,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub device_browser: Option<String>,
    pub client_ip: Option<String>,
    pub is_current: bool,
    pub is_trusted: bool,
    pub is_mfa_verified: bool,
    pub last_active_at: Option<DateTime<Utc>>,
    pub expires_at: DateTime<Utc>,
    pub absolute_expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshSessionResponse {
    pub token: String,
    pub refresh_token: String,
    pub session: SessionMetadataDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkedDependentDto {
    pub student_id: Uuid,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub relationship: String,
    pub is_primary_contact: bool,
    pub is_emergency_contact: bool,
    pub is_fee_payer: bool,
    pub current_grade_level: Option<String>,
    pub current_section_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectiveContextDto {
    pub effective_role: String,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    pub active_period_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub dependents: Vec<LinkedDependentDto>,
    pub teaching_classes: Vec<TeachingClassDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeachingClassDto {
    pub section_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub level: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub token: Option<String>,
    pub refresh_token: Option<String>,
    pub user: User,
    pub person: Option<Person>,
    pub effective_context: Option<EffectiveContextDto>,
    pub mfa_required: bool,
    pub mfa_token: Option<String>,
    pub mfa_enrollment_required: bool,
    pub session: Option<SessionMetadataDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionResponse {
    pub token: String,
    pub user: User,
    pub person: Option<Person>,
    pub effective_context: EffectiveContextDto,
    pub session: Option<SessionMetadataDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifiedSessionResponse {
    pub token: String,
    pub refresh_token: String,
    pub user_id: Uuid,
    pub session: SessionMetadataDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoogleLoginResult {
    pub token: Option<String>,
    pub refresh_token: Option<String>,
    pub user_id: Uuid,
    pub org_id: Uuid,
    pub mfa_required: bool,
    pub mfa_token: Option<String>,
    pub mfa_enrollment_required: bool,
    pub session: Option<SessionMetadataDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicIdentityProviderInfo {
    pub id: String,
    pub app_id: String,
    pub name: String,
    pub protocol: String,
    pub enabled: bool,
    pub supports_pkce: bool,
    pub display_name: Option<String>,
}

pub struct AuthService {
    pub user_repo: Arc<dyn UserRepository>,
    pub person_repo: Arc<dyn PersonRepository>,
    pub session_repo: Arc<dyn SessionRepository>,
    pub mfa_factor_repo: Arc<dyn MfaFactorRepository>,
    pub mfa_recovery_code_repo: Arc<dyn MfaRecoveryCodeRepository>,
    pub user_device_repo: Arc<dyn UserDeviceRepository>,
    pub user_identity_repo: Arc<dyn UserIdentityRepository>,
    pub token_service: Arc<dyn TokenService>,
    pub password_hasher: Arc<dyn PasswordHasher>,
    pub totp_service: Arc<dyn TotpService>,
    pub oidc_service: Arc<dyn OidcService>,
    pub integration_repo: Option<Arc<dyn IntegrationRepository>>,
    pub org_repo: Option<Arc<dyn OrganizationRepository>>,
    pub settings_repo: Option<Arc<dyn SettingsRepository>>,
    pub academic_period_repo: Option<Arc<dyn AcademicPeriodRepository>>,
    pub student_guardian_repo: Option<Arc<dyn StudentGuardianRepository>>,
    pub student_repo: Option<Arc<dyn StudentRepository>>,
    pub enrollment_repo: Option<Arc<dyn EnrollmentRepository>>,
    pub employee_repo: Option<Arc<dyn EmployeeRepository>>,
    pub section_subject_repo: Option<Arc<dyn SectionSubjectRepository>>,
    pub section_repo: Option<Arc<dyn SectionRepository>>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
    security_cache: RwLock<HashMap<Uuid, (DateTime<Utc>, SecuritySettings)>>,
    touch_throttle: RwLock<HashMap<Uuid, DateTime<Utc>>>,
}

fn auth_error(
    code: impl Into<String>,
    message: impl Into<String>,
    status: u16,
    details: Option<serde_json::Value>,
) -> DomainError {
    DomainError::AuthPolicy {
        code: code.into(),
        message: message.into(),
        status,
        details,
    }
}

fn compute_idle_expires_at(
    last_active_at: DateTime<Utc>,
    absolute_expires_at: DateTime<Utc>,
    policy: &PlatformSessionPolicy,
) -> Option<DateTime<Utc>> {
    if policy.idle_timeout_minutes == 0 {
        return None;
    }
    let idle_deadline = last_active_at + Duration::minutes(i64::from(policy.idle_timeout_minutes));
    Some(idle_deadline.min(absolute_expires_at))
}

fn session_is_active(session: &Session, security: &SecuritySettings, now: DateTime<Utc>) -> bool {
    let policy = security.policy_for(session.platform);
    let last = session.last_active_at.unwrap_or(session.created_at);
    compute_idle_expires_at(last, session.absolute_expires_at, policy)
        .is_none_or(|deadline| deadline > now)
}

fn build_session_metadata(
    session: &Session,
    policy: &PlatformSessionPolicy,
    now: DateTime<Utc>,
) -> SessionMetadataDto {
    let last_active = session.last_active_at.unwrap_or(session.created_at);
    SessionMetadataDto {
        session_id: session.id,
        platform: session.platform,
        expires_at: session.expires_at,
        idle_expires_at: compute_idle_expires_at(last_active, session.absolute_expires_at, policy),
        absolute_expires_at: session.absolute_expires_at,
        idle_timeout_minutes: policy.idle_timeout_minutes,
        warning_before_expiry_seconds: policy.warning_before_expiry_seconds,
        server_time: now,
    }
}

impl AuthService {
    pub fn new(
        user_repo: Arc<dyn UserRepository>,
        person_repo: Arc<dyn PersonRepository>,
        session_repo: Arc<dyn SessionRepository>,
        mfa_factor_repo: Arc<dyn MfaFactorRepository>,
        mfa_recovery_code_repo: Arc<dyn MfaRecoveryCodeRepository>,
        user_device_repo: Arc<dyn UserDeviceRepository>,
        user_identity_repo: Arc<dyn UserIdentityRepository>,
        token_service: Arc<dyn TokenService>,
        password_hasher: Arc<dyn PasswordHasher>,
        totp_service: Arc<dyn TotpService>,
        oidc_service: Arc<dyn OidcService>,
        integration_repo: Option<Arc<dyn IntegrationRepository>>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            user_repo,
            person_repo,
            session_repo,
            mfa_factor_repo,
            mfa_recovery_code_repo,
            user_device_repo,
            user_identity_repo,
            token_service,
            password_hasher,
            totp_service,
            oidc_service,
            integration_repo,
            org_repo: None,
            settings_repo: None,
            academic_period_repo: None,
            student_guardian_repo: None,
            student_repo: None,
            enrollment_repo: None,
            employee_repo: None,
            section_subject_repo: None,
            section_repo: None,
            permission_checker,
            security_cache: RwLock::new(HashMap::new()),
            touch_throttle: RwLock::new(HashMap::new()),
        }
    }

    pub fn with_settings_repo(mut self, settings_repo: Arc<dyn SettingsRepository>) -> Self {
        self.settings_repo = Some(settings_repo);
        self
    }

    pub fn with_org_repo(mut self, org_repo: Arc<dyn OrganizationRepository>) -> Self {
        self.org_repo = Some(org_repo);
        self
    }

    pub fn with_context_repos(
        mut self,
        academic_period_repo: Option<Arc<dyn AcademicPeriodRepository>>,
        student_guardian_repo: Option<Arc<dyn StudentGuardianRepository>>,
        student_repo: Option<Arc<dyn StudentRepository>>,
        enrollment_repo: Option<Arc<dyn EnrollmentRepository>>,
    ) -> Self {
        self.academic_period_repo = academic_period_repo;
        self.student_guardian_repo = student_guardian_repo;
        self.student_repo = student_repo;
        self.enrollment_repo = enrollment_repo;
        self
    }

    pub fn with_teaching_scope_repos(
        mut self,
        employee_repo: Arc<dyn EmployeeRepository>,
        section_subject_repo: Arc<dyn SectionSubjectRepository>,
        section_repo: Arc<dyn SectionRepository>,
    ) -> Self {
        self.employee_repo = Some(employee_repo);
        self.section_subject_repo = Some(section_subject_repo);
        self.section_repo = Some(section_repo);
        self
    }

    pub async fn resolve_security_settings(&self, org_id: Uuid) -> SecuritySettings {
        let now = Utc::now();
        {
            let cache = self.security_cache.read().await;
            if let Some((cached_at, policy)) = cache.get(&org_id) {
                if (now - *cached_at).num_seconds() < 30 {
                    return policy.clone();
                }
            }
        }
        let resolved = if let Some(ref repo) = self.settings_repo {
            match repo.get_settings(org_id).await {
                Ok(settings) => settings.security,
                Err(_) => SecuritySettings::default(),
            }
        } else {
            SecuritySettings::default()
        };
        let mut cache = self.security_cache.write().await;
        if cache.len() > 1024 {
            cache.retain(|_, (ts, _)| (now - *ts).num_seconds() < 30);
        }
        cache.insert(org_id, (now, resolved.clone()));
        resolved
    }

    pub async fn invalidate_security_cache(&self, org_id: Uuid) {
        let mut cache = self.security_cache.write().await;
        cache.remove(&org_id);
    }

    /// Build effective context (roles, permissions, active period, linked dependents)
    pub async fn build_effective_context(
        &self,
        user: &User,
        person: Option<&Person>,
    ) -> Result<EffectiveContextDto, DomainError> {
        let permissions = self
            .permission_checker
            .get_user_permissions(user.id, user.org_id)
            .await?;
        let roles = self
            .permission_checker
            .get_user_roles(user.id, user.org_id)
            .await?;

        let effective_role = if roles.contains(&"super_admin".to_string()) {
            "super_admin".to_string()
        } else if roles.contains(&"org_admin".to_string()) {
            "org_admin".to_string()
        } else if roles.contains(&"principal".to_string()) {
            "principal".to_string()
        } else if roles.contains(&"teacher".to_string()) {
            "teacher".to_string()
        } else if roles.contains(&"guardian".to_string()) {
            "guardian".to_string()
        } else if roles.contains(&"student".to_string()) {
            "student".to_string()
        } else if let Some(first) = roles.first() {
            first.clone()
        } else {
            "guest".to_string()
        };

        let active_period_id = if let Some(ref pr) = self.academic_period_repo {
            pr.find_by_org(user.org_id)
                .await?
                .into_iter()
                .find(|p| {
                    matches!(
                        p.state,
                        orbis_domain::entities::academic_period::AcademicPeriodState::ActiveTeaching
                            | orbis_domain::entities::academic_period::AcademicPeriodState::EnrollmentOpen
                    )
                })
                .map(|p| p.id)
        } else {
            None
        };

        let mut dependents = Vec::new();
        if let (Some(person), Some(gr), Some(sr)) = (
            person,
            self.student_guardian_repo.as_ref(),
            self.student_repo.as_ref(),
        ) {
            for guardianship in gr.find_by_guardian(person.id).await? {
                if let Some(student) = sr.find_by_id(guardianship.student_id).await? {
                    let student_person = self.person_repo.find_by_id(student.person_id).await?;
                    let (full_name, full_name_ar) = student_person
                        .map(|student_person| {
                            (student_person.full_name(), student_person.full_name_ar())
                        })
                        .unwrap_or_else(|| (format!("Student {}", student.student_number), None));

                    dependents.push(LinkedDependentDto {
                        student_id: student.id,
                        full_name,
                        full_name_ar,
                        relationship: guardianship.relationship,
                        is_primary_contact: guardianship.is_primary,
                        is_emergency_contact: guardianship.is_emergency_contact,
                        is_fee_payer: guardianship.is_payer,
                        current_grade_level: None,
                        current_section_name: None,
                    });
                }
            }
        }

        let student_id = if roles.iter().any(|role| role == "student") {
            if let Some(student_repo) = self.student_repo.as_ref() {
                student_repo
                    .find_by_user_id(user.org_id, user.id)
                    .await?
                    .map(|student| student.id)
            } else {
                None
            }
        } else {
            None
        };

        let mut teaching_classes = Vec::new();
        if roles.iter().any(|role| role == "teacher") {
            if let (
                Some(period_id),
                Some(employee_repo),
                Some(section_subject_repo),
                Some(section_repo),
            ) = (
                active_period_id,
                self.employee_repo.as_ref(),
                self.section_subject_repo.as_ref(),
                self.section_repo.as_ref(),
            ) {
                if let Some(employee) = employee_repo.find_by_user_id(user.org_id, user.id).await? {
                    let assignments = section_subject_repo
                        .find_by_teacher(employee.id, period_id)
                        .await?;
                    let mut seen_class_ids = std::collections::HashSet::new();
                    for assignment in assignments.into_iter().filter(|item| item.is_active) {
                        if !seen_class_ids.insert(assignment.section_id) {
                            continue;
                        }
                        if let Some(section) =
                            section_repo.find_by_id(assignment.section_id).await?
                        {
                            if section.org_id == user.org_id
                                && section.is_active
                                && !section.is_deleted
                            {
                                teaching_classes.push(TeachingClassDto {
                                    section_id: section.id,
                                    name: section.name,
                                    name_ar: section.name_ar,
                                    level: section.level,
                                });
                            }
                        }
                    }
                }
            }
        }

        Ok(EffectiveContextDto {
            effective_role,
            roles,
            permissions,
            active_period_id,
            student_id,
            dependents,
            teaching_classes,
        })
    }

    fn ensure_user_eligible(&self, user: &User, now: DateTime<Utc>) -> Result<(), DomainError> {
        if user.is_deleted {
            return Err(auth_error(
                "ACCOUNT_DELETED",
                "This account is no longer active",
                401,
                None,
            ));
        }
        if !user.status.eq_ignore_ascii_case("active") {
            return Err(auth_error(
                "ACCOUNT_SUSPENDED",
                "Your account has been suspended by an administrator",
                403,
                None,
            ));
        }
        if let Some(locked_until) = user.locked_until {
            if locked_until > now {
                let remaining_secs = (locked_until - now).num_seconds().max(1);
                let remaining_mins = (remaining_secs + 59) / 60;
                return Err(auth_error(
                    "ACCOUNT_LOCKED",
                    format!(
                        "Account is temporarily locked due to repeated failed sign-in attempts. Try again in {} minute(s) or contact an administrator.",
                        remaining_mins
                    ),
                    423,
                    Some(serde_json::json!({
                        "locked_until": locked_until,
                        "retry_after_seconds": remaining_secs,
                    })),
                ));
            }
        }
        Ok(())
    }

    async fn enforce_concurrency_limit(
        &self,
        user_id: Uuid,
        security: &SecuritySettings,
    ) -> Result<(), DomainError> {
        if security.max_concurrent_sessions_per_user == 0
            || security.concurrency_strategy == SessionConcurrencyStrategy::Unlimited
        {
            return Ok(());
        }

        let now = Utc::now();
        let mut active = self.session_repo.find_active_by_user(user_id).await?;
        active.retain(|session| session_is_active(session, security, now));
        let limit = security.max_concurrent_sessions_per_user as usize;
        if active.len() < limit {
            return Ok(());
        }

        match security.concurrency_strategy {
            SessionConcurrencyStrategy::RejectNew => Err(auth_error(
                "MAX_SESSIONS_REACHED",
                format!(
                    "Maximum active sessions ({}) reached for this account. Sign out from another device to continue.",
                    limit
                ),
                403,
                Some(serde_json::json!({ "max_sessions": limit })),
            )),
            SessionConcurrencyStrategy::EvictOldest => {
                let to_evict = active.len() - limit + 1;
                for old_session in active.into_iter().take(to_evict) {
                    self.session_repo
                        .revoke_by_id(old_session.id, "evicted_by_concurrency_limit")
                        .await?;
                }
                Ok(())
            }
            SessionConcurrencyStrategy::Unlimited => Ok(()),
        }
    }

    async fn issue_session(
        &self,
        user: &User,
        role_str: &str,
        client_meta: &SessionClientMetadata,
        security: &SecuritySettings,
        is_mfa_verified: bool,
        is_trusted: bool,
        stay_signed_in: bool,
    ) -> Result<(String, String, Session, SessionMetadataDto), DomainError> {
        self.enforce_concurrency_limit(user.id, security).await?;

        let now = Utc::now();
        let session_id = Uuid::new_v4();
        let platform = client_meta.platform;
        let policy = security.policy_for(platform);

        let effective_stay_signed_in = stay_signed_in && policy.allow_stay_signed_in;
        let effective_absolute_hours = if effective_stay_signed_in {
            i64::from(policy.absolute_lifetime_hours)
        } else {
            i64::from(policy.absolute_lifetime_hours).min(12)
        };
        let effective_trusted = is_trusted && effective_stay_signed_in;

        let absolute_expires_at = now + Duration::hours(effective_absolute_hours);
        let access_ttl_secs = i64::from(policy.access_token_ttl_minutes) * 60;
        let access_expires_at = (now + Duration::seconds(access_ttl_secs)).min(absolute_expires_at);

        let refresh_ttl_secs = if policy.idle_timeout_minutes > 0 {
            let idle_secs = i64::from(policy.idle_timeout_minutes) * 60;
            let abs_secs = (absolute_expires_at - now).num_seconds().max(60);
            idle_secs.min(abs_secs)
        } else {
            (absolute_expires_at - now).num_seconds().max(60)
        };
        let refresh_expires_at = now + Duration::seconds(refresh_ttl_secs);

        let user_id_str = user.id.to_string();
        let org_id_str = user.org_id.to_string();

        let access_token = self
            .token_service
            .generate_access_token(
                &user_id_str,
                &org_id_str,
                role_str,
                session_id,
                platform,
                (access_expires_at - now).num_seconds().max(60),
            )
            .await?;
        let refresh_token = self
            .token_service
            .generate_refresh_token(
                &user_id_str,
                &org_id_str,
                role_str,
                session_id,
                platform,
                refresh_ttl_secs,
            )
            .await?;

        let device_uuid = if let Some(ref dev_id) = client_meta.device_id {
            let dev_type = match platform {
                ClientPlatform::Mobile => "mobile",
                ClientPlatform::Desktop => "desktop",
                ClientPlatform::Web => "web",
            };
            let dev_name = client_meta
                .device_name
                .clone()
                .unwrap_or_else(|| format!("Orbis {}", platform));
            let device = self
                .register_device_with_meta(
                    user.id,
                    dev_id.clone(),
                    dev_name,
                    dev_type.to_string(),
                    client_meta.device_os.clone(),
                    client_meta.device_browser.clone(),
                    client_meta.user_agent.clone(),
                    client_meta.client_ip.clone(),
                    effective_trusted,
                )
                .await?;
            Some(device.id)
        } else {
            None
        };

        let session = Session {
            id: session_id,
            user_id: user.id,
            device_id: device_uuid,
            token: hash_token(&access_token),
            refresh_token: Some(hash_token(&refresh_token)),
            previous_refresh_token: None,
            family_id: Some(Uuid::new_v4().to_string()),
            platform,
            is_revoked: false,
            revoked_reason: None,
            is_current: true,
            is_trusted: effective_trusted,
            is_mfa_verified,
            expires_at: access_expires_at,
            refresh_expires_at: Some(refresh_expires_at),
            absolute_expires_at,
            last_active_at: Some(now),
            rotated_at: None,
            client_ip: client_meta.client_ip.clone(),
            user_agent: client_meta.user_agent.clone(),
            device_name: client_meta.device_name.clone(),
            device_os: client_meta.device_os.clone(),
            device_browser: client_meta.device_browser.clone(),
            created_at: now,
        };

        self.session_repo.save(&session).await?;
        let meta = build_session_metadata(&session, policy, now);
        Ok((access_token, refresh_token, session, meta))
    }

    pub async fn login(
        &self,
        ctx: &RequestContext,
        identifier: &str,
        password: &str,
    ) -> Result<LoginResponse, DomainError> {
        self.login_with_meta(ctx, identifier, password, &SessionClientMetadata::default())
            .await
    }

    pub async fn login_with_meta(
        &self,
        ctx: &RequestContext,
        identifier: &str,
        password: &str,
        client_meta: &SessionClientMetadata,
    ) -> Result<LoginResponse, DomainError> {
        self.login_with_meta_opts(ctx, identifier, password, client_meta, true)
            .await
    }

    async fn find_login_user(&self, identifier: &str) -> Result<Option<User>, DomainError> {
        let normalized = identifier.trim().to_lowercase();
        let user = if normalized.contains('@') {
            self.user_repo.find_by_email(&normalized).await?
        } else {
            None
        };

        Ok(match user {
            Some(u) => Some(u),
            None => {
                if let Some(identity) = self
                    .user_identity_repo
                    .find_by_provider("password", &normalized)
                    .await?
                {
                    self.user_repo.find_by_id(identity.user_id).await?
                } else {
                    self.user_repo.find_by_email(&normalized).await?
                }
            }
        })
    }

    pub async fn find_password_recovery_user(
        &self,
        identifier: &str,
        org_id: Option<Uuid>,
    ) -> Result<Option<User>, DomainError> {
        let Some(user) = self.find_login_user(identifier).await? else {
            return Ok(None);
        };
        if org_id.is_some_and(|id| id != user.org_id)
            || !user.status.eq_ignore_ascii_case("active")
            || user.is_deleted
            || user.password_hash.is_none()
            || !self
                .resolve_security_settings(user.org_id)
                .await
                .allow_password_login
        {
            return Ok(None);
        }
        Ok(Some(user))
    }

    /// Authenticate user via email/username and password, creating a platform-scoped session.
    pub async fn login_with_meta_opts(
        &self,
        _ctx: &RequestContext,
        identifier: &str,
        password: &str,
        client_meta: &SessionClientMetadata,
        stay_signed_in: bool,
    ) -> Result<LoginResponse, DomainError> {
        let now = Utc::now();
        let mut user = self
            .find_login_user(identifier)
            .await?
            .ok_or_else(|| DomainError::Unauthorized("Invalid credentials".into()))?;

        let security = self.resolve_security_settings(user.org_id).await;
        if !security.allow_password_login {
            return Err(auth_error(
                "METHOD_DISABLED",
                "Password sign-in is disabled by your organization administrator",
                403,
                None,
            ));
        }

        self.ensure_user_eligible(&user, now)?;

        let hash = user.password_hash.as_ref().ok_or_else(|| {
            DomainError::Unauthorized("Password authentication not supported for this user".into())
        })?;

        let is_valid = self.password_hasher.verify(password, hash).await?;
        if !is_valid {
            user.failed_login_attempts = user.failed_login_attempts.saturating_add(1);
            if security.max_failed_login_attempts > 0
                && user.failed_login_attempts >= security.max_failed_login_attempts as i32
            {
                let lock_duration = if security.lockout_duration_minutes == 0 {
                    Duration::days(3650)
                } else {
                    Duration::minutes(i64::from(security.lockout_duration_minutes))
                };
                user.locked_until = Some(now + lock_duration);
            }
            user.updated_at = now;
            let _ = self.user_repo.save(&user).await;
            if let Some(locked_until) = user.locked_until {
                if locked_until > now {
                    return Err(auth_error(
                        "ACCOUNT_LOCKED",
                        "Too many failed sign-in attempts. Your account has been temporarily locked.",
                        423,
                        Some(serde_json::json!({ "locked_until": locked_until })),
                    ));
                }
            }
            return Err(DomainError::Unauthorized(
                "Invalid email or password".into(),
            ));
        }

        // Reset failure counter and record successful sign-in.
        user.failed_login_attempts = 0;
        user.locked_until = None;
        user.login_count = user.login_count.saturating_add(1);
        user.updated_at = now;
        self.user_repo.save(&user).await?;

        let person = self.person_repo.find_by_id(user.person_id).await?;
        let effective_context = self.build_effective_context(&user, person.as_ref()).await?;

        let user_id_str = user.id.to_string();
        let org_id_str = user.org_id.to_string();
        let role_str = effective_context.effective_role.clone();

        let has_verified_mfa = self
            .mfa_factor_repo
            .find_by_user(user.id)
            .await?
            .iter()
            .any(|factor| factor.is_verified);

        let is_admin_role = matches!(
            role_str.as_str(),
            "super_admin" | "org_admin" | "admin" | "principal"
        );
        let mfa_enrollment_required =
            security.require_mfa_for_admins && is_admin_role && !has_verified_mfa;

        let is_trusted_device = if let Some(ref dev_id) = client_meta.device_id {
            let policy = security.policy_for(client_meta.platform);
            if policy.remember_trusted_device_days > 0 {
                self.user_device_repo
                    .find_by_device_id(user.id, dev_id)
                    .await
                    .ok()
                    .flatten()
                    .is_some_and(|d| {
                        d.is_trusted && d.trusted_until.is_some_and(|until| until > now)
                    })
            } else {
                false
            }
        } else {
            false
        };

        if (user.is_mfa_enabled || has_verified_mfa) && !is_trusted_device {
            if !has_verified_mfa {
                return Err(DomainError::Internal(
                    "MFA is enabled but no verified factor is available".into(),
                ));
            }
            let mfa_token = self
                .token_service
                .generate_mfa_token(&user_id_str, &org_id_str, &role_str)
                .await?;
            self.save_mfa_challenge_session(user.id, &mfa_token, client_meta.platform)
                .await?;
            return Ok(LoginResponse {
                token: None,
                refresh_token: None,
                user,
                person,
                effective_context: Some(effective_context),
                mfa_required: true,
                mfa_token: Some(mfa_token),
                mfa_enrollment_required: false,
                session: None,
            });
        }

        let mfa_verified = has_verified_mfa && is_trusted_device;
        let (access_token, refresh_token, _session, session_meta) = self
            .issue_session(
                &user,
                &role_str,
                client_meta,
                &security,
                mfa_verified,
                stay_signed_in || is_trusted_device,
                stay_signed_in,
            )
            .await?;

        Ok(LoginResponse {
            token: Some(access_token),
            refresh_token: Some(refresh_token),
            user,
            person,
            effective_context: Some(effective_context),
            mfa_required: false,
            mfa_token: None,
            mfa_enrollment_required,
            session: Some(session_meta),
        })
    }

    /// Register a new user in the organization
    pub async fn register_user(
        &self,
        ctx: &RequestContext,
        full_name: String,
        email: Option<String>,
        password_plain: Option<String>,
        _role: Option<String>,
        org_id: Option<Uuid>,
    ) -> Result<User, DomainError> {
        self.permission_checker
            .check(ctx, Permission::UserWrite)
            .await?;
        if _role.is_some() {
            self.permission_checker
                .check(ctx, Permission::UserRoleWrite)
                .await?;
        }
        let actual_org_id = org_id.unwrap_or(ctx.tenant_id);
        if actual_org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Organization not found".into()));
        }

        if let Some(ref e) = email {
            if self.user_repo.find_by_email(e).await?.is_some() {
                return Err(DomainError::Conflict(format!(
                    "Email '{}' already registered",
                    e
                )));
            }
        }

        let now = Utc::now();
        let person_id = Uuid::new_v4();

        let name_parts: Vec<&str> = full_name.split_whitespace().collect();
        let first_name = name_parts.first().unwrap_or(&"").to_string();
        let last_name = if name_parts.len() > 1 {
            name_parts[1..].join(" ")
        } else {
            first_name.clone()
        };

        let person = Person {
            id: person_id,
            org_id: Some(actual_org_id),
            first_name,
            middle_name: None,
            last_name,
            first_name_ar: None,
            middle_name_ar: None,
            last_name_ar: None,
            display_name: None,
            national_id: None,
            passport_number: None,
            gender: None,
            birth_date: None,
            place_of_birth: None,
            nationality: None,
            blood_type: None,
            marital_status: None,
            medical_notes: None,
            special_needs_notes: None,
            phone: None,
            email: email.clone(),
            address: None,
            avatar_url: None,
            created_at: now,
            updated_at: now,
        };
        let password_hash = match password_plain {
            Some(p) => Some(self.password_hasher.hash(&p).await?),
            None => None,
        };

        let user_id = Uuid::new_v4();
        let user = User {
            id: user_id,
            person_id,
            org_id: actual_org_id,
            email,
            is_email_verified: false,
            phone: None,
            is_phone_verified: false,
            password_hash,
            is_mfa_enabled: false,
            status: "active".to_string(),
            login_count: 0,
            failed_login_attempts: 0,
            locked_until: None,
            is_deleted: false,
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
        };

        self.user_repo
            .create_with_person(ctx, &person, &user)
            .await?;

        Ok(user)
    }

    async fn resolve_session_by_access_token(
        &self,
        sid: Option<Uuid>,
        token_hash: &str,
    ) -> Result<Option<Session>, DomainError> {
        if let Some(session_id) = sid {
            if let Some(session) = self.session_repo.find_by_id(session_id).await? {
                return Ok(Some(session));
            }
        }
        self.session_repo.find_by_token(token_hash).await
    }

    /// Resolve an access token against the current session, org policy, and account.
    pub async fn authenticated_user(&self, token: &str) -> Result<User, DomainError> {
        let (user, _) = self.authenticated_session(token, true).await?;
        Ok(user)
    }

    pub async fn authenticated_session(
        &self,
        token: &str,
        touch_activity: bool,
    ) -> Result<(User, Session), DomainError> {
        let now = Utc::now();
        let claims = self
            .token_service
            .validate_token(token)
            .await
            .map_err(|_| {
                auth_error(
                    "ACCESS_TOKEN_EXPIRED",
                    "Invalid or expired access token",
                    401,
                    None,
                )
            })?;
        let user_id = Uuid::parse_str(&claims.sub).map_err(|_| {
            auth_error(
                "INVALID_TOKEN",
                "Invalid or expired user session",
                401,
                None,
            )
        })?;
        let org_id = Uuid::parse_str(&claims.org_id).map_err(|_| {
            auth_error(
                "INVALID_TOKEN",
                "Invalid or expired user session",
                401,
                None,
            )
        })?;

        let token_hash = hash_token(token);
        let (session_res, security, user_res) = tokio::join!(
            self.resolve_session_by_access_token(claims.sid, &token_hash),
            self.resolve_security_settings(org_id),
            self.user_repo.find_by_id(user_id),
        );
        let session = session_res?
            .filter(|s| s.user_id == user_id && s.token == token_hash)
            .ok_or_else(|| {
                auth_error(
                    "SESSION_NOT_FOUND",
                    "Invalid or expired user session",
                    401,
                    None,
                )
            })?;

        if session.is_revoked {
            return Err(auth_error(
                "SESSION_REVOKED",
                "Your session was signed out or revoked",
                401,
                None,
            ));
        }

        if session.absolute_expires_at <= now {
            let _ = self
                .session_repo
                .revoke_by_id(session.id, "absolute_lifetime_expired")
                .await;
            return Err(auth_error(
                "SESSION_ABSOLUTE_EXPIRED",
                "Your session reached the maximum allowed duration. Please sign in again.",
                401,
                None,
            ));
        }

        let policy = security.policy_for(session.platform);
        let last_active = session.last_active_at.unwrap_or(session.created_at);
        if policy.idle_timeout_minutes > 0 {
            let idle_deadline =
                last_active + Duration::minutes(i64::from(policy.idle_timeout_minutes));
            if idle_deadline <= now {
                let _ = self
                    .session_repo
                    .revoke_by_id(session.id, "idle_timeout_expired")
                    .await;
                return Err(auth_error(
                    "SESSION_IDLE_EXPIRED",
                    "Your session expired due to inactivity. Sign in again to continue.",
                    401,
                    None,
                ));
            }
        }

        if session.expires_at <= now {
            return Err(auth_error(
                "ACCESS_TOKEN_EXPIRED",
                "Access token expired; refresh required",
                401,
                None,
            ));
        }

        let user = user_res?
            .filter(|user| {
                user.org_id == org_id
                    && !user.is_deleted
                    && user.status.eq_ignore_ascii_case("active")
                    && user.locked_until.is_none_or(|until| until <= now)
                    && (!user.is_mfa_enabled || session.is_mfa_verified)
            })
            .ok_or_else(|| {
                auth_error(
                    "SESSION_INVALIDATED",
                    "Invalid or expired user session",
                    401,
                    None,
                )
            })?;

        if touch_activity {
            let interval = i64::from(security.idle_activity_touch_interval_seconds);
            if (now - last_active).num_seconds() >= interval {
                let should_touch = {
                    let throttle = self.touch_throttle.read().await;
                    throttle
                        .get(&session.id)
                        .is_none_or(|prev| (now - *prev).num_seconds() >= interval)
                };
                if should_touch {
                    {
                        let mut throttle = self.touch_throttle.write().await;
                        if throttle.len() > 2048 {
                            throttle.retain(|_, ts| (now - *ts).num_seconds() < 3600);
                        }
                        throttle.insert(session.id, now);
                    }
                    let _ = self.session_repo.touch_last_active(session.id, now).await;
                }
            }
        }

        Ok((user, session))
    }

    /// Rotate refresh & access tokens while enforcing idle timeout, absolute lifetime, and reuse detection.
    pub async fn refresh_session(
        &self,
        refresh_token: &str,
        _client_meta: &SessionClientMetadata,
    ) -> Result<RefreshSessionResponse, DomainError> {
        let now = Utc::now();
        let claims = self
            .token_service
            .validate_refresh_token(refresh_token)
            .await
            .map_err(|_| {
                auth_error(
                    "INVALID_REFRESH_TOKEN",
                    "Refresh token is invalid or expired",
                    401,
                    None,
                )
            })?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| auth_error("INVALID_REFRESH_TOKEN", "Invalid token subject", 401, None))?;
        let org_id = Uuid::parse_str(&claims.org_id)
            .map_err(|_| auth_error("INVALID_REFRESH_TOKEN", "Invalid token org", 401, None))?;

        let refresh_hash = hash_token(refresh_token);
        let mut session = if let Some(sid) = claims.sid {
            self.session_repo.find_by_id(sid).await?
        } else {
            self.session_repo
                .find_by_refresh_token(&refresh_hash)
                .await?
        }
        .filter(|s| s.user_id == user_id)
        .ok_or_else(|| auth_error("SESSION_NOT_FOUND", "Session no longer exists", 401, None))?;

        if session.is_revoked {
            return Err(auth_error(
                "SESSION_REVOKED",
                "Session has been revoked",
                401,
                None,
            ));
        }

        let security = self.resolve_security_settings(org_id).await;
        let policy = security.policy_for(session.platform);

        let is_current_match = session.refresh_token.as_deref() == Some(refresh_hash.as_str());
        if !is_current_match {
            let is_previous_match =
                session.previous_refresh_token.as_deref() == Some(refresh_hash.as_str());
            let within_grace = is_previous_match
                && session.rotated_at.is_some_and(|rotated| {
                    (now - rotated).num_seconds()
                        <= i64::from(security.refresh_rotation_grace_seconds)
                });
            if within_grace {
                return Err(auth_error(
                    "REFRESH_TOKEN_ROTATED_GRACE",
                    "Session was already refreshed concurrently",
                    409,
                    None,
                ));
            }
            if let Some(ref fid) = session.family_id {
                let _ = self
                    .session_repo
                    .revoke_family(fid, "refresh_token_reuse_detected")
                    .await;
            } else {
                let _ = self
                    .session_repo
                    .revoke_by_id(session.id, "refresh_token_reuse_detected")
                    .await;
            }
            return Err(auth_error(
                "TOKEN_REUSE_DETECTED",
                "Security alert: refresh token reuse detected. Please sign in again.",
                401,
                None,
            ));
        }

        if session.absolute_expires_at <= now {
            let _ = self
                .session_repo
                .revoke_by_id(session.id, "absolute_lifetime_expired")
                .await;
            return Err(auth_error(
                "SESSION_ABSOLUTE_EXPIRED",
                "Maximum session lifetime reached. Please sign in again.",
                401,
                None,
            ));
        }

        if let Some(refresh_exp) = session.refresh_expires_at {
            if refresh_exp <= now {
                let _ = self
                    .session_repo
                    .revoke_by_id(session.id, "refresh_token_expired")
                    .await;
                return Err(auth_error(
                    "SESSION_IDLE_EXPIRED",
                    "Session expired due to inactivity. Please sign in again.",
                    401,
                    None,
                ));
            }
        }

        let last_active = session.last_active_at.unwrap_or(session.created_at);
        if policy.idle_timeout_minutes > 0
            && last_active + Duration::minutes(i64::from(policy.idle_timeout_minutes)) <= now
        {
            let _ = self
                .session_repo
                .revoke_by_id(session.id, "idle_timeout_expired")
                .await;
            return Err(auth_error(
                "SESSION_IDLE_EXPIRED",
                "Session expired due to inactivity. Please sign in again.",
                401,
                None,
            ));
        }

        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| auth_error("SESSION_INVALIDATED", "User not found", 401, None))?;
        self.ensure_user_eligible(&user, now)?;
        if user.org_id != org_id {
            return Err(auth_error(
                "SESSION_INVALIDATED",
                "Organization mismatch",
                401,
                None,
            ));
        }

        let person = self.person_repo.find_by_id(user.person_id).await?;
        let effective_context = self.build_effective_context(&user, person.as_ref()).await?;
        let role_str = effective_context.effective_role;

        let access_ttl_secs = i64::from(policy.access_token_ttl_minutes) * 60;
        let next_access_exp =
            (now + Duration::seconds(access_ttl_secs)).min(session.absolute_expires_at);
        let refresh_ttl_secs = if policy.idle_timeout_minutes > 0 {
            let idle_secs = i64::from(policy.idle_timeout_minutes) * 60;
            let abs_secs = (session.absolute_expires_at - now).num_seconds().max(60);
            idle_secs.min(abs_secs)
        } else {
            (session.absolute_expires_at - now).num_seconds().max(60)
        };
        let next_refresh_exp = now + Duration::seconds(refresh_ttl_secs);

        let new_access_token = self
            .token_service
            .generate_access_token(
                &user.id.to_string(),
                &user.org_id.to_string(),
                &role_str,
                session.id,
                session.platform,
                (next_access_exp - now).num_seconds().max(60),
            )
            .await?;
        let new_refresh_token = self
            .token_service
            .generate_refresh_token(
                &user.id.to_string(),
                &user.org_id.to_string(),
                &role_str,
                session.id,
                session.platform,
                refresh_ttl_secs,
            )
            .await?;

        session.previous_refresh_token = session.refresh_token.take();
        session.token = hash_token(&new_access_token);
        session.refresh_token = Some(hash_token(&new_refresh_token));
        session.expires_at = next_access_exp;
        session.refresh_expires_at = Some(next_refresh_exp);
        session.last_active_at = Some(now);
        session.rotated_at = Some(now);
        self.session_repo.save(&session).await?;

        let meta = build_session_metadata(&session, policy, now);
        Ok(RefreshSessionResponse {
            token: new_access_token,
            refresh_token: new_refresh_token,
            session: meta,
        })
    }

    /// Explicitly record user activity and return refreshed session deadlines.
    pub async fn heartbeat(&self, token: &str) -> Result<SessionMetadataDto, DomainError> {
        let now = Utc::now();
        let (user, mut session) = self.authenticated_session(token, false).await?;
        self.session_repo.touch_last_active(session.id, now).await?;
        session.last_active_at = Some(now);

        let security = self.resolve_security_settings(user.org_id).await;
        let policy = security.policy_for(session.platform);
        Ok(build_session_metadata(&session, policy, now))
    }

    pub async fn session_metadata_for(&self, user: &User, session: &Session) -> SessionMetadataDto {
        let security = self.resolve_security_settings(user.org_id).await;
        let policy = security.policy_for(session.platform);
        build_session_metadata(session, policy, Utc::now())
    }

    pub async fn get_user(&self, id: Uuid) -> Result<Option<User>, DomainError> {
        self.user_repo.find_by_id(id).await
    }

    async fn save_mfa_challenge_session(
        &self,
        user_id: Uuid,
        token: &str,
        platform: ClientPlatform,
    ) -> Result<(), DomainError> {
        let now = Utc::now();
        let exp = now + Duration::minutes(5);
        self.session_repo
            .save(&Session {
                id: Uuid::new_v4(),
                user_id,
                token: hash_token(token),
                refresh_token: None,
                previous_refresh_token: None,
                device_id: None,
                family_id: None,
                platform,
                is_revoked: false,
                revoked_reason: None,
                is_current: false,
                is_trusted: false,
                is_mfa_verified: false,
                expires_at: exp,
                refresh_expires_at: None,
                absolute_expires_at: exp,
                last_active_at: Some(now),
                rotated_at: None,
                client_ip: None,
                user_agent: None,
                device_name: None,
                device_os: None,
                device_browser: None,
                created_at: now,
            })
            .await
    }

    /// List users in an organization
    pub async fn list_users(&self, org_id: Uuid) -> Result<Vec<User>, DomainError> {
        self.user_repo.find_by_org(org_id).await
    }

    /// Update user details
    pub async fn update_user(
        &self,
        ctx: &RequestContext,
        user_id: Uuid,
        full_name: Option<String>,
    ) -> Result<User, DomainError> {
        self.permission_checker
            .check(ctx, Permission::UserWrite)
            .await?;

        let mut user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("User {} not found", user_id)))?;

        if let Some(name) = full_name {
            if let Ok(Some(mut person)) = self.person_repo.find_by_id(user.person_id).await {
                let parts: Vec<&str> = name.split_whitespace().collect();
                person.first_name = parts.first().unwrap_or(&"").to_string();
                person.middle_name = None;
                person.last_name = if parts.len() > 1 {
                    parts[1..].join(" ")
                } else {
                    String::new()
                };
                person.display_name = None;
                person.updated_at = Utc::now();
                self.person_repo.save(&person).await?;
            }
        }
        user.updated_at = Utc::now();
        self.user_repo.save(&user).await?;

        Ok(user)
    }

    /// Invalidate current session or all sessions for the user.
    pub async fn logout(&self, token: &str) -> Result<(), DomainError> {
        self.logout_with_scope(token, false).await
    }

    pub async fn logout_with_scope(
        &self,
        token: &str,
        all_sessions: bool,
    ) -> Result<(), DomainError> {
        let token_hash = hash_token(token);
        if let Ok(claims) = self.token_service.validate_token(token).await {
            if all_sessions {
                if let Ok(user_id) = Uuid::parse_str(&claims.sub) {
                    let _ = self
                        .session_repo
                        .revoke_all_for_user(user_id, None, "user_logout_all")
                        .await;
                    return Ok(());
                }
            }
            if let Some(sid) = claims.sid {
                let _ = self.session_repo.revoke_by_id(sid, "user_logout").await;
                return Ok(());
            }
        }
        self.session_repo.invalidate(&token_hash).await
    }

    pub async fn list_sessions(
        &self,
        user_id: Uuid,
        current_session_id: Option<Uuid>,
    ) -> Result<Vec<ActiveSessionInfoDto>, DomainError> {
        let sessions = self.session_repo.find_active_by_user(user_id).await?;
        if sessions.is_empty() {
            return Ok(Vec::new());
        }
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".into()))?;
        let security = self.resolve_security_settings(user.org_id).await;
        let now = Utc::now();

        Ok(sessions
            .into_iter()
            .filter(|s| session_is_active(s, &security, now))
            .map(|s| ActiveSessionInfoDto {
                id: s.id,
                platform: s.platform,
                device_name: s.device_name,
                device_os: s.device_os,
                device_browser: s.device_browser,
                client_ip: s.client_ip,
                is_current: current_session_id.is_some_and(|cid| cid == s.id),
                is_trusted: s.is_trusted,
                is_mfa_verified: s.is_mfa_verified,
                last_active_at: s.last_active_at,
                expires_at: s.expires_at,
                absolute_expires_at: s.absolute_expires_at,
                created_at: s.created_at,
            })
            .collect())
    }

    pub async fn revoke_session_by_id(
        &self,
        user_id: Uuid,
        target_session_id: Uuid,
    ) -> Result<bool, DomainError> {
        let session = self
            .session_repo
            .find_by_id(target_session_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Session not found".into()))?;
        if session.user_id != user_id {
            return Err(DomainError::Forbidden(
                "Cannot revoke another user's session".into(),
            ));
        }
        self.session_repo
            .revoke_by_id(target_session_id, "user_revoked")
            .await
    }

    pub async fn revoke_other_sessions(
        &self,
        user_id: Uuid,
        current_session_id: Uuid,
    ) -> Result<u64, DomainError> {
        self.session_repo
            .revoke_all_for_user(user_id, Some(current_session_id), "user_revoked_others")
            .await
    }

    pub async fn revoke_all_user_sessions(
        &self,
        user_id: Uuid,
        reason: &str,
    ) -> Result<u64, DomainError> {
        self.session_repo
            .revoke_all_for_user(user_id, None, reason)
            .await
    }

    pub async fn unlock_user_account(
        &self,
        ctx: &RequestContext,
        target_user_id: Uuid,
    ) -> Result<User, DomainError> {
        self.permission_checker
            .check(ctx, Permission::UserWrite)
            .await?;
        let mut user = self
            .user_repo
            .find_by_id(target_user_id)
            .await?
            .filter(|u| u.org_id == ctx.tenant_id && !u.is_deleted)
            .ok_or_else(|| DomainError::NotFound(format!("User {} not found", target_user_id)))?;
        user.failed_login_attempts = 0;
        user.locked_until = None;
        user.updated_at = Utc::now();
        user.updated_by = ctx.user_id();
        self.user_repo.save(&user).await?;
        Ok(user)
    }

    /// Enroll MFA factor (TOTP)
    pub async fn enroll_totp(
        &self,
        ctx: &RequestContext,
        factor_name: Option<String>,
    ) -> Result<MfaEnrollmentResult, DomainError> {
        let user_id = ctx
            .actor
            .id()
            .ok_or_else(|| DomainError::Unauthorized("Not authenticated".into()))?;
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".into()))?;

        for factor in self.mfa_factor_repo.find_by_user(user_id).await? {
            if !factor.is_verified {
                self.mfa_factor_repo.delete(factor.id).await?;
            }
        }

        let secret = self.totp_service.generate_secret();
        let account_name = user.email.clone().unwrap_or_else(|| user.id.to_string());
        let qr_code_uri = self
            .totp_service
            .generate_qr_uri("Orbis", &account_name, &secret);

        let factor_id = Uuid::new_v4();
        let now = Utc::now();

        let factor = MfaFactor {
            id: factor_id,
            user_id,
            factor_type: MfaType::Totp,
            factor_name: factor_name.unwrap_or_else(|| "Authenticator App".to_string()),
            secret_encrypted: self.totp_service.encrypt_secret(&secret)?,
            is_verified: false,
            is_default: true,
            created_at: now,
            last_used_at: None,
        };
        self.mfa_factor_repo.save(&factor).await?;

        Ok(MfaEnrollmentResult {
            factor_id,
            secret,
            qr_code_uri,
        })
    }

    /// Verify TOTP enrollment and activate MFA
    pub async fn verify_totp_enrollment(
        &self,
        ctx: &RequestContext,
        factor_id: Uuid,
        code: &str,
    ) -> Result<Vec<String>, DomainError> {
        let user_id = ctx
            .actor
            .id()
            .ok_or_else(|| DomainError::Unauthorized("Not authenticated".into()))?;
        let factor = self
            .mfa_factor_repo
            .find_by_id(factor_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Factor not found".into()))?;

        if factor.user_id != user_id {
            return Err(DomainError::Forbidden("Invalid factor".into()));
        }
        if factor.is_verified {
            return Err(DomainError::Conflict(
                "MFA factor has already been activated".into(),
            ));
        }

        let secret = self.totp_service.decrypt_secret(&factor.secret_encrypted)?;
        let is_valid = self.totp_service.verify_code(&secret, code);
        if !is_valid {
            return Err(DomainError::Validation("Invalid verification code".into()));
        }

        let now = Utc::now();
        let raw_recovery_codes = self.totp_service.generate_recovery_codes(8);
        let mut recovery_code_entities = Vec::with_capacity(raw_recovery_codes.len());
        for code in &raw_recovery_codes {
            recovery_code_entities.push(MfaRecoveryCode {
                id: Uuid::new_v4(),
                user_id,
                code_hash: self.password_hasher.hash(code).await?,
                is_used: false,
                created_at: now,
                used_at: None,
            });
        }
        self.mfa_recovery_code_repo
            .save_all(&recovery_code_entities)
            .await?;

        let mut updated_factor = factor;
        if !updated_factor.secret_encrypted.starts_with("v1:") {
            let secret = self
                .totp_service
                .decrypt_secret(&updated_factor.secret_encrypted)?;
            updated_factor.secret_encrypted = self.totp_service.encrypt_secret(&secret)?;
        }
        updated_factor.is_verified = true;
        updated_factor.last_used_at = Some(now);
        self.mfa_factor_repo.save(&updated_factor).await?;

        if let Some(mut user) = self.user_repo.find_by_id(user_id).await? {
            user.is_mfa_enabled = true;
            user.updated_at = now;
            self.user_repo.save(&user).await?;
        }

        Ok(raw_recovery_codes)
    }

    pub async fn verify_mfa_challenge(
        &self,
        mfa_token: &str,
        code: &str,
        device_id: Option<String>,
        remember_device: bool,
    ) -> Result<VerifiedSessionResponse, DomainError> {
        let mut meta = SessionClientMetadata::default();
        meta.device_id = device_id;
        self.verify_mfa_challenge_with_meta(mfa_token, code, remember_device, &meta)
            .await
    }

    /// Verify MFA challenge and issue platform-scoped session tokens
    pub async fn verify_mfa_challenge_with_meta(
        &self,
        mfa_token: &str,
        code: &str,
        remember_device: bool,
        client_meta: &SessionClientMetadata,
    ) -> Result<VerifiedSessionResponse, DomainError> {
        let now = Utc::now();
        let claims = self.token_service.validate_mfa_token(mfa_token).await?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| DomainError::Unauthorized("Invalid MFA token subject".into()))?;
        let mut user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".into()))?;
        if user.org_id.to_string() != claims.org_id {
            return Err(DomainError::Unauthorized("Invalid MFA token scope".into()));
        }
        self.ensure_user_eligible(&user, now)?;
        let security = self.resolve_security_settings(user.org_id).await;

        let mfa_hash = hash_token(mfa_token);
        let challenge_session = self
            .session_repo
            .find_by_token(&mfa_hash)
            .await?
            .filter(|session| {
                session.user_id == user_id && !session.is_mfa_verified && session.expires_at > now
            })
            .ok_or_else(|| {
                DomainError::Unauthorized("MFA challenge has expired or was already used".into())
            })?;

        let factors = self.mfa_factor_repo.find_by_user(user_id).await?;
        let verified_factor = factors.into_iter().find(|f| f.is_verified);

        let mut authenticated = false;

        if let Some(mut factor) = verified_factor {
            let secret = self.totp_service.decrypt_secret(&factor.secret_encrypted)?;
            if self.totp_service.verify_code(&secret, code) {
                if !factor.secret_encrypted.starts_with("v1:") {
                    let secret = self.totp_service.decrypt_secret(&factor.secret_encrypted)?;
                    factor.secret_encrypted = self.totp_service.encrypt_secret(&secret)?;
                }
                factor.last_used_at = Some(now);
                self.mfa_factor_repo.save(&factor).await?;
                authenticated = true;
            }
        }

        if !authenticated {
            let active_codes = self
                .mfa_recovery_code_repo
                .find_active_by_user(user_id)
                .await?;
            for rc in active_codes {
                if self.password_hasher.verify(code, &rc.code_hash).await? {
                    authenticated = self.mfa_recovery_code_repo.mark_used(rc.id).await?;
                    if authenticated {
                        break;
                    }
                }
            }
        }

        if !authenticated {
            user.failed_login_attempts = user.failed_login_attempts.saturating_add(1);
            if security.max_failed_login_attempts > 0
                && user.failed_login_attempts >= security.max_failed_login_attempts as i32
            {
                let lock_duration = if security.lockout_duration_minutes == 0 {
                    Duration::days(3650)
                } else {
                    Duration::minutes(i64::from(security.lockout_duration_minutes))
                };
                user.locked_until = Some(now + lock_duration);
                let _ = self.session_repo.consume_mfa_challenge(&mfa_hash).await;
            }
            user.updated_at = now;
            let _ = self.user_repo.save(&user).await;
            if let Some(locked_until) = user.locked_until {
                if locked_until > now {
                    return Err(auth_error(
                        "ACCOUNT_LOCKED",
                        "Too many failed verification attempts. Your account has been temporarily locked.",
                        423,
                        Some(serde_json::json!({ "locked_until": locked_until })),
                    ));
                }
            }
            return Err(DomainError::Unauthorized(
                "Invalid authentication code or recovery code".into(),
            ));
        }

        if user.failed_login_attempts > 0 {
            user.failed_login_attempts = 0;
            user.locked_until = None;
            user.updated_at = now;
            let _ = self.user_repo.save(&user).await;
        }

        if !self.session_repo.consume_mfa_challenge(&mfa_hash).await? {
            return Err(DomainError::Unauthorized(
                "MFA challenge has expired or was already used".into(),
            ));
        }

        let effective_platform = if client_meta.platform == ClientPlatform::Web
            && challenge_session.platform != ClientPlatform::Web
        {
            challenge_session.platform
        } else {
            client_meta.platform
        };
        let policy = security.policy_for(effective_platform);

        if let Some(ref dev_id) = client_meta.device_id {
            if remember_device && policy.remember_trusted_device_days > 0 {
                if let Ok(Some(mut dev)) = self
                    .user_device_repo
                    .find_by_device_id(user_id, dev_id)
                    .await
                {
                    dev.is_trusted = true;
                    dev.trusted_until =
                        Some(now + Duration::days(i64::from(policy.remember_trusted_device_days)));
                    dev.last_active_at = now;
                    let _ = self.user_device_repo.save(&dev).await;
                }
            }
        }

        let person = self.person_repo.find_by_id(user.person_id).await?;
        let effective_context = self.build_effective_context(&user, person.as_ref()).await?;
        let mut effective_meta = client_meta.clone();
        effective_meta.platform = effective_platform;

        let (access_token, refresh_token, _session, session_meta) = self
            .issue_session(
                &user,
                &effective_context.effective_role,
                &effective_meta,
                &security,
                true,
                remember_device,
                true,
            )
            .await?;

        Ok(VerifiedSessionResponse {
            token: access_token,
            refresh_token,
            user_id,
            session: session_meta,
        })
    }

    fn canonical_identity_provider(
        provider: &str,
    ) -> Result<
        (
            &'static str,
            &'static [&'static str],
            IdentityProtocol,
            &'static str,
        ),
        DomainError,
    > {
        match provider.trim().to_ascii_lowercase().as_str() {
            "google" | "google-workspace" | "google_workspace" => Ok((
                "google",
                &["google-workspace", "google"],
                IdentityProtocol::GoogleOidc,
                "google-workspace",
            )),
            "microsoft" | "microsoft-365" | "microsoft_365" | "entra" | "azure-ad" => Ok((
                "microsoft",
                &["microsoft-365", "microsoft"],
                IdentityProtocol::MicrosoftEntra,
                "microsoft-365",
            )),
            "oidc" | "oidc-sso" | "oidc_sso" | "sso" | "keycloak" | "okta" | "auth0" => Ok((
                "oidc",
                &["oidc-sso", "oidc"],
                IdentityProtocol::OidcGeneric,
                "oidc-sso",
            )),
            other => Err(DomainError::Validation(format!(
                "Unsupported authentication identity provider '{other}'"
            ))),
        }
    }

    async fn resolve_default_org_id(
        &self,
        org_id: Option<Uuid>,
    ) -> Result<Option<Uuid>, DomainError> {
        if let Some(id) = org_id {
            return Ok(Some(id));
        }
        if let Some(ref repo) = self.org_repo {
            if let Some(org) = repo.find_first().await? {
                return Ok(Some(org.id));
            }
        }
        Ok(None)
    }

    async fn resolve_identity_gateway_config(
        &self,
        org_id: Option<Uuid>,
        provider: &str,
    ) -> Result<(Option<Uuid>, &'static str, IdentityGatewayConfig, bool), DomainError> {
        let (slug, candidates, protocol, app_id) = Self::canonical_identity_provider(provider)?;
        let resolved_org = self.resolve_default_org_id(org_id).await?;
        let mut gateway_cfg = IdentityGatewayConfig {
            protocol: Some(protocol),
            provider_id: app_id.to_string(),
            auto_link_by_email: true,
            ..Default::default()
        };
        let mut sso_allowed = true;

        if let (Some(oid), Some(repo)) = (resolved_org, self.integration_repo.as_ref()) {
            let mut found = None;
            for name in candidates {
                if let Some(cfg) = repo.find_config_by_provider(oid, name).await? {
                    found = Some(cfg);
                    break;
                }
            }
            if let Some(cfg) = found {
                if !cfg.is_enabled {
                    return Err(auth_error(
                        "METHOD_DISABLED",
                        format!("{} integration is disabled for this organization", slug),
                        403,
                        None,
                    ));
                }
                if let Some(ref settings) = cfg.settings {
                    if settings.get("enable_sso").and_then(|v| v.as_bool()) == Some(false) {
                        sso_allowed = false;
                    }
                    gateway_cfg.issuer_url = settings
                        .get("issuer_url")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    gateway_cfg.tenant_id = settings
                        .get("tenant_id")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    gateway_cfg.client_id = settings
                        .get("client_id")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    gateway_cfg.domain = settings
                        .get("domain")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    gateway_cfg.scopes = settings
                        .get("scopes")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    gateway_cfg.auto_link_by_email = settings
                        .get("auto_link_by_email")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                }
                if let Ok(secrets) = repo.get_secrets_by_config(cfg.id).await {
                    for s in secrets {
                        if s.key_name == "client_secret" {
                            gateway_cfg.client_secret = Some(s.secret_key);
                        }
                    }
                }
            } else if protocol != IdentityProtocol::GoogleOidc {
                return Err(auth_error(
                    "PROVIDER_NOT_CONFIGURED",
                    format!(
                        "{} is not configured in App Store Integrations for this organization",
                        app_id
                    ),
                    400,
                    None,
                ));
            }
        }

        if !sso_allowed {
            return Err(auth_error(
                "METHOD_DISABLED",
                format!("{} SSO is disabled by organization administrator", slug),
                403,
                None,
            ));
        }

        let auto_link = gateway_cfg.auto_link_by_email;
        Ok((resolved_org, slug, gateway_cfg, auto_link))
    }

    pub async fn list_public_identity_providers(
        &self,
        org_id: Option<Uuid>,
    ) -> Result<Vec<PublicIdentityProviderInfo>, DomainError> {
        let resolved_org = self.resolve_default_org_id(org_id).await?;
        let Some(oid) = resolved_org else {
            return Ok(Vec::new());
        };
        let Some(ref repo) = self.integration_repo else {
            return Ok(Vec::new());
        };

        let security = self.resolve_security_settings(oid).await;
        let configs = repo.find_configs_by_org(oid).await?;
        let mut providers = Vec::new();

        for (slug, app_id, name, protocol) in [
            (
                "google",
                "google-workspace",
                "Google Workspace",
                IdentityProtocol::GoogleOidc,
            ),
            (
                "microsoft",
                "microsoft-365",
                "Microsoft 365",
                IdentityProtocol::MicrosoftEntra,
            ),
            (
                "oidc",
                "oidc-sso",
                "OpenID Connect (SSO)",
                IdentityProtocol::OidcGeneric,
            ),
        ] {
            if protocol == IdentityProtocol::GoogleOidc && !security.allow_google_sso {
                continue;
            }
            if let Some(cfg) = configs.iter().find(|c| {
                c.provider_name.eq_ignore_ascii_case(app_id)
                    || c.provider_name.eq_ignore_ascii_case(slug)
            }) {
                if !cfg.is_enabled {
                    continue;
                }
                let sso_enabled = cfg
                    .settings
                    .as_ref()
                    .and_then(|s| s.get("enable_sso"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let has_client_id = cfg
                    .settings
                    .as_ref()
                    .and_then(|s| s.get("client_id"))
                    .and_then(|v| v.as_str())
                    .is_some_and(|v| !v.trim().is_empty());
                if !sso_enabled || !has_client_id {
                    continue;
                }
                let custom_name = cfg
                    .settings
                    .as_ref()
                    .and_then(|s| s.get("display_name"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                providers.push(PublicIdentityProviderInfo {
                    id: slug.to_string(),
                    app_id: app_id.to_string(),
                    name: name.to_string(),
                    protocol: protocol.as_str().to_string(),
                    enabled: true,
                    supports_pkce: true,
                    display_name: custom_name,
                });
            }
        }

        Ok(providers)
    }

    pub async fn authorize_external_identity(
        &self,
        org_id: Option<Uuid>,
        provider: &str,
        redirect_uri: &str,
        state: &str,
        code_challenge: Option<&str>,
        nonce: Option<&str>,
    ) -> Result<String, DomainError> {
        let (_, _, gateway_cfg, _) = self
            .resolve_identity_gateway_config(org_id, provider)
            .await?;
        self.oidc_service
            .build_authorization_url(&gateway_cfg, redirect_uri, state, code_challenge, nonce)
            .await
    }

    pub async fn list_user_identities(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<UserIdentity>, DomainError> {
        let all = self.user_identity_repo.find_by_user(user_id).await?;
        Ok(all
            .into_iter()
            .filter(|id| id.provider != IdentityProvider::Password)
            .collect())
    }

    pub async fn unlink_user_identity(
        &self,
        ctx: &RequestContext,
        provider: &str,
    ) -> Result<bool, DomainError> {
        let user_id = ctx
            .actor
            .id()
            .ok_or_else(|| DomainError::Unauthorized("Not authenticated".into()))?;
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".into()))?;
        let (slug, _, _, _) = Self::canonical_identity_provider(provider)?;
        let identities = self.user_identity_repo.find_by_user(user_id).await?;
        let matching: Vec<_> = identities
            .iter()
            .filter(|i| i.provider.to_string().eq_ignore_ascii_case(slug))
            .collect();
        if matching.is_empty() {
            return Ok(false);
        }
        let external_remaining = identities
            .iter()
            .filter(|i| {
                i.provider != IdentityProvider::Password
                    && !i.provider.to_string().eq_ignore_ascii_case(slug)
            })
            .count();
        if user.password_hash.is_none() && external_remaining == 0 {
            return Err(DomainError::Validation(
                "Cannot unlink your only sign-in method without a password set".into(),
            ));
        }
        for item in matching {
            self.user_identity_repo.delete(item.id).await?;
        }
        Ok(true)
    }

    /// Link an external identity provider (Google, Microsoft, Generic OIDC) via the Unified Gateway.
    pub async fn link_external_identity(
        &self,
        ctx: &RequestContext,
        provider: &str,
        assertion: IdentityAssertion,
    ) -> Result<UserIdentity, DomainError> {
        let user_id = ctx
            .actor
            .id()
            .ok_or_else(|| DomainError::Unauthorized("Not authenticated".into()))?;
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("User not found".into()))?;

        let (_, slug, gateway_cfg, _) = self
            .resolve_identity_gateway_config(Some(user.org_id), provider)
            .await?;
        let profile = match assertion {
            IdentityAssertion::IdToken(ref token)
                if slug == "google" && gateway_cfg.client_id.is_none() =>
            {
                self.oidc_service.verify_google_token(token).await?
            }
            other => {
                self.oidc_service
                    .verify_identity(&gateway_cfg, other)
                    .await?
            }
        };

        let email_key = profile
            .email
            .as_deref()
            .map(|e| e.trim().to_lowercase())
            .filter(|e| !e.is_empty());
        let provider_user_id = profile
            .subject
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| email_key.clone())
            .ok_or_else(|| {
                DomainError::Validation(format!(
                    "Invalid {slug} account profile: missing identifier"
                ))
            })?;

        if let Some(ref email) = email_key {
            self.verify_org_identity_config(user.org_id, slug, email)
                .await?;
        }

        let existing = match self
            .user_identity_repo
            .find_by_provider(slug, &provider_user_id)
            .await?
        {
            Some(found) => Some(found),
            None => match email_key {
                Some(ref em) if em != &provider_user_id => {
                    self.user_identity_repo.find_by_provider(slug, em).await?
                }
                _ => None,
            },
        };

        if let Some(existing) = existing {
            if existing.user_id != user_id {
                return Err(DomainError::Conflict(format!(
                    "This {slug} account is already linked to another user"
                )));
            }
            return Ok(existing);
        }

        let identity = UserIdentity {
            id: Uuid::new_v4(),
            user_id,
            provider: IdentityProvider::from(slug),
            provider_user_id,
            email: email_key.or(profile.email.clone()),
            is_primary: false,
            profile_data: Some(serde_json::to_value(&profile).unwrap_or_default()),
            connected_at: Utc::now(),
            last_used_at: Some(Utc::now()),
        };

        self.user_identity_repo.save(&identity).await?;
        Ok(identity)
    }

    /// Link Google account to existing user (delegates to Unified Identity Gateway)
    pub async fn link_google(
        &self,
        ctx: &RequestContext,
        id_token: &str,
    ) -> Result<UserIdentity, DomainError> {
        self.link_external_identity(
            ctx,
            "google",
            IdentityAssertion::IdToken(id_token.to_string()),
        )
        .await
    }

    pub async fn login_google(&self, id_token: &str) -> Result<GoogleLoginResult, DomainError> {
        self.login_google_with_meta(id_token, &SessionClientMetadata::default())
            .await
    }

    /// Login via Google identity (delegates to Unified Identity Gateway)
    pub async fn login_google_with_meta(
        &self,
        id_token: &str,
        client_meta: &SessionClientMetadata,
    ) -> Result<GoogleLoginResult, DomainError> {
        self.login_external_identity(
            "google",
            None,
            IdentityAssertion::IdToken(id_token.to_string()),
            client_meta,
            true,
        )
        .await
    }

    /// Unified external SSO login across Google Workspace, Microsoft 365, and Generic OIDC.
    pub async fn login_external_identity(
        &self,
        provider: &str,
        org_id: Option<Uuid>,
        assertion: IdentityAssertion,
        client_meta: &SessionClientMetadata,
        stay_signed_in: bool,
    ) -> Result<GoogleLoginResult, DomainError> {
        let now = Utc::now();
        let (_, slug, gateway_cfg, auto_link) = self
            .resolve_identity_gateway_config(org_id, provider)
            .await?;

        let profile = match assertion {
            IdentityAssertion::IdToken(ref token)
                if slug == "google" && gateway_cfg.client_id.is_none() =>
            {
                self.oidc_service.verify_google_token(token).await?
            }
            other => {
                self.oidc_service
                    .verify_identity(&gateway_cfg, other)
                    .await?
            }
        };

        let email_key = profile
            .email
            .as_deref()
            .map(|e| e.trim().to_lowercase())
            .filter(|e| !e.is_empty());
        let subject_key = profile
            .subject
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let lookup_key = subject_key
            .clone()
            .or_else(|| email_key.clone())
            .ok_or_else(|| {
                DomainError::Validation(format!(
                    "Invalid {slug} account profile: missing identifier"
                ))
            })?;

        let mut user = if let Some(identity) = self
            .user_identity_repo
            .find_by_provider(slug, &lookup_key)
            .await?
        {
            self.user_repo
                .find_by_id(identity.user_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("User not found".into()))?
        } else if let Some(ref em) = email_key {
            if let Some(identity) = self.user_identity_repo.find_by_provider(slug, em).await? {
                self.user_repo
                    .find_by_id(identity.user_id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("User not found".into()))?
            } else if auto_link && profile.email_verified != Some(false) {
                if let Some(existing_user) = self.user_repo.find_by_email(em).await? {
                    let new_identity = UserIdentity {
                        id: Uuid::new_v4(),
                        user_id: existing_user.id,
                        provider: IdentityProvider::from(slug),
                        provider_user_id: lookup_key.clone(),
                        email: Some(em.clone()),
                        is_primary: false,
                        profile_data: Some(serde_json::to_value(&profile).unwrap_or_default()),
                        connected_at: now,
                        last_used_at: Some(now),
                    };
                    let _ = self.user_identity_repo.save(&new_identity).await;
                    existing_user
                } else {
                    return Err(DomainError::NotFound(format!(
                        "No Orbis account linked with this {slug} identity"
                    )));
                }
            } else {
                return Err(DomainError::NotFound(format!(
                    "No Orbis account linked with this {slug} identity"
                )));
            }
        } else {
            return Err(DomainError::NotFound(format!(
                "No Orbis account linked with this {slug} identity"
            )));
        };

        let security = self.resolve_security_settings(user.org_id).await;
        if slug == "google" && !security.allow_google_sso {
            return Err(auth_error(
                "METHOD_DISABLED",
                "Google SSO is disabled by your organization administrator",
                403,
                None,
            ));
        }

        self.ensure_user_eligible(&user, now)?;
        if let Some(ref em) = email_key {
            self.verify_org_identity_config(user.org_id, slug, em)
                .await?;
        }

        user.failed_login_attempts = 0;
        user.locked_until = None;
        user.login_count = user.login_count.saturating_add(1);
        user.updated_at = now;
        self.user_repo.save(&user).await?;

        let person = self.person_repo.find_by_id(user.person_id).await?;
        let effective_context = self.build_effective_context(&user, person.as_ref()).await?;
        let effective_role = effective_context.effective_role.clone();

        let verified_factor_exists = self
            .mfa_factor_repo
            .find_by_user(user.id)
            .await?
            .iter()
            .any(|factor| factor.is_verified);

        let is_admin_role = matches!(
            effective_role.as_str(),
            "super_admin" | "org_admin" | "admin" | "principal"
        );
        let mfa_enrollment_required =
            security.require_mfa_for_admins && is_admin_role && !verified_factor_exists;

        if user.is_mfa_enabled || verified_factor_exists {
            if !verified_factor_exists {
                return Err(DomainError::Internal(
                    "MFA is enabled but no verified factor is available".into(),
                ));
            }
            let mfa_token = self
                .token_service
                .generate_mfa_token(
                    &user.id.to_string(),
                    &user.org_id.to_string(),
                    &effective_role,
                )
                .await?;
            self.save_mfa_challenge_session(user.id, &mfa_token, client_meta.platform)
                .await?;
            return Ok(GoogleLoginResult {
                token: None,
                refresh_token: None,
                user_id: user.id,
                org_id: user.org_id,
                mfa_required: true,
                mfa_token: Some(mfa_token),
                mfa_enrollment_required: false,
                session: None,
            });
        }

        let (access_token, refresh_token, _session, session_meta) = self
            .issue_session(
                &user,
                &effective_role,
                client_meta,
                &security,
                true,
                stay_signed_in,
                stay_signed_in,
            )
            .await?;

        Ok(GoogleLoginResult {
            token: Some(access_token),
            refresh_token: Some(refresh_token),
            user_id: user.id,
            org_id: user.org_id,
            mfa_required: false,
            mfa_token: None,
            mfa_enrollment_required,
            session: Some(session_meta),
        })
    }

    /// List user devices
    pub async fn list_devices(&self, ctx: &RequestContext) -> Result<Vec<UserDevice>, DomainError> {
        let user_id = ctx
            .actor
            .id()
            .ok_or_else(|| DomainError::Unauthorized("Not authenticated".into()))?;
        self.user_device_repo.find_by_user(user_id).await
    }

    /// Revoke a device
    pub async fn revoke_device(
        &self,
        ctx: &RequestContext,
        device_id: Uuid,
    ) -> Result<(), DomainError> {
        let user_id = ctx
            .actor
            .id()
            .ok_or_else(|| DomainError::Unauthorized("Not authenticated".into()))?;
        self.user_device_repo
            .revoke_for_user(user_id, device_id)
            .await
    }

    /// Register or update a user device
    pub async fn register_device(
        &self,
        user_id: Uuid,
        device_id: String,
        device_name: String,
        device_type: String,
        user_agent: Option<String>,
        ip_address: Option<String>,
    ) -> Result<UserDevice, DomainError> {
        self.register_device_with_meta(
            user_id,
            device_id,
            device_name,
            device_type,
            None,
            None,
            user_agent,
            ip_address,
            true,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn register_device_with_meta(
        &self,
        user_id: Uuid,
        device_id: String,
        device_name: String,
        device_type: String,
        os: Option<String>,
        browser: Option<String>,
        user_agent: Option<String>,
        ip_address: Option<String>,
        is_trusted: bool,
    ) -> Result<UserDevice, DomainError> {
        let now = Utc::now();
        let dev_type = DeviceType::from(device_type.as_str());
        let device = match self
            .user_device_repo
            .find_by_device_id(user_id, &device_id)
            .await?
        {
            Some(mut d) => {
                d.device_name = device_name;
                if os.is_some() {
                    d.os = os;
                }
                if browser.is_some() {
                    d.browser = browser;
                }
                d.client_ip = ip_address;
                d.last_active_at = now;
                self.user_device_repo.save(&d).await?;
                d
            }
            None => {
                let d = UserDevice {
                    id: Uuid::new_v4(),
                    user_id,
                    device_id: device_id.clone(),
                    device_name,
                    device_type: dev_type,
                    os,
                    browser,
                    client_ip: ip_address,
                    user_agent,
                    fingerprint_hash: device_id,
                    is_trusted,
                    trusted_until: None,
                    first_seen_at: now,
                    last_active_at: now,
                };
                self.user_device_repo.save(&d).await?;
                d
            }
        };
        Ok(device)
    }

    async fn verify_org_identity_config(
        &self,
        org_id: Uuid,
        provider_name: &str,
        email: &str,
    ) -> Result<(), DomainError> {
        if let Some(ref repo) = self.integration_repo {
            let provider_lower = provider_name.to_ascii_lowercase();
            let candidates: Vec<&str> = match provider_lower.as_str() {
                "google" => vec!["google-workspace", "google"],
                "microsoft" => vec!["microsoft-365", "microsoft"],
                "oidc" => vec!["oidc-sso", "oidc"],
                other => vec![other],
            };
            let mut org_config = None;
            for c in candidates {
                if let Some(cfg) = repo.find_config_by_provider(org_id, c).await? {
                    org_config = Some(cfg);
                    break;
                }
            }

            if let Some(config) = org_config {
                if !config.is_enabled {
                    return Err(DomainError::Forbidden(format!(
                        "{} integration is disabled for this organization",
                        provider_name
                    )));
                }

                if let Some(settings) = &config.settings {
                    if let Some(enable_sso) = settings.get("enable_sso").and_then(|v| v.as_bool()) {
                        if !enable_sso {
                            return Err(DomainError::Forbidden(format!(
                                "{} SSO is disabled by organization administrator",
                                provider_name
                            )));
                        }
                    }

                    if let Some(domain) = settings.get("domain").and_then(|v| v.as_str()) {
                        let domain = domain.trim().trim_start_matches('@').to_lowercase();
                        if !domain.is_empty() {
                            let email_lower = email.to_lowercase();
                            let expected_suffix = format!("@{}", domain);
                            if !email_lower.ends_with(&expected_suffix) {
                                return Err(DomainError::Validation(format!(
                                    "Account email ({}) does not match organization domain ({})",
                                    email, domain
                                )));
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::security::TokenClaims;
    use async_trait::async_trait;
    use orbis_domain::entities::settings::OrganizationSettings;
    use orbis_domain::iam::actor::Actor;
    use std::collections::HashMap;
    use tokio::sync::Mutex;

    struct MemUserRepo(Mutex<HashMap<Uuid, User>>);
    #[async_trait]
    impl UserRepository for MemUserRepo {
        async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, DomainError> {
            Ok(self.0.lock().await.get(&id).cloned())
        }
        async fn find_by_email(&self, email: &str) -> Result<Option<User>, DomainError> {
            Ok(self
                .0
                .lock()
                .await
                .values()
                .find(|u| u.email.as_deref() == Some(email))
                .cloned())
        }
        async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<User>, DomainError> {
            Ok(self
                .0
                .lock()
                .await
                .values()
                .filter(|u| u.org_id == org_id)
                .cloned()
                .collect())
        }
        async fn save(&self, user: &User) -> Result<(), DomainError> {
            self.0.lock().await.insert(user.id, user.clone());
            Ok(())
        }
        async fn create_with_person(
            &self,
            _ctx: &RequestContext,
            _person: &Person,
            user: &User,
        ) -> Result<(), DomainError> {
            self.save(user).await
        }
    }

    struct MemPersonRepo;
    #[async_trait]
    impl PersonRepository for MemPersonRepo {
        async fn find_by_id(&self, _id: Uuid) -> Result<Option<Person>, DomainError> {
            Ok(None)
        }
        async fn save(&self, _person: &Person) -> Result<(), DomainError> {
            Ok(())
        }
        async fn save_with_event(
            &self,
            _person: &Person,
            _ctx: &crate::context::RequestContext,
            _event: &orbis_domain::events::DomainEvent,
            _org_unit_id: Option<Uuid>,
        ) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct MemSessionRepo(Mutex<HashMap<Uuid, Session>>);
    #[async_trait]
    impl SessionRepository for MemSessionRepo {
        async fn find_by_id(&self, id: Uuid) -> Result<Option<Session>, DomainError> {
            Ok(self.0.lock().await.get(&id).cloned())
        }
        async fn find_by_token(&self, token_hash: &str) -> Result<Option<Session>, DomainError> {
            Ok(self
                .0
                .lock()
                .await
                .values()
                .find(|s| s.token == token_hash)
                .cloned())
        }
        async fn find_by_refresh_token(
            &self,
            refresh_token_hash: &str,
        ) -> Result<Option<Session>, DomainError> {
            Ok(self
                .0
                .lock()
                .await
                .values()
                .find(|s| {
                    s.refresh_token.as_deref() == Some(refresh_token_hash)
                        || s.previous_refresh_token.as_deref() == Some(refresh_token_hash)
                })
                .cloned())
        }
        async fn find_active_by_user(&self, user_id: Uuid) -> Result<Vec<Session>, DomainError> {
            let now = Utc::now();
            let mut items: Vec<_> = self
                .0
                .lock()
                .await
                .values()
                .filter(|s| {
                    s.user_id == user_id
                        && !s.is_revoked
                        && s.refresh_token.is_some()
                        && s.absolute_expires_at > now
                })
                .cloned()
                .collect();
            items.sort_by_key(|s| s.created_at);
            Ok(items)
        }
        async fn save(&self, session: &Session) -> Result<(), DomainError> {
            self.0.lock().await.insert(session.id, session.clone());
            Ok(())
        }
        async fn touch_last_active(
            &self,
            session_id: Uuid,
            at: DateTime<Utc>,
        ) -> Result<(), DomainError> {
            if let Some(s) = self.0.lock().await.get_mut(&session_id) {
                s.last_active_at = Some(at);
            }
            Ok(())
        }
        async fn revoke_by_id(&self, session_id: Uuid, reason: &str) -> Result<bool, DomainError> {
            if let Some(s) = self.0.lock().await.get_mut(&session_id) {
                if !s.is_revoked {
                    s.is_revoked = true;
                    s.revoked_reason = Some(reason.to_string());
                    return Ok(true);
                }
            }
            Ok(false)
        }
        async fn revoke_family(&self, family_id: &str, reason: &str) -> Result<u64, DomainError> {
            let mut count = 0;
            for s in self.0.lock().await.values_mut() {
                if s.family_id.as_deref() == Some(family_id) && !s.is_revoked {
                    s.is_revoked = true;
                    s.revoked_reason = Some(reason.to_string());
                    count += 1;
                }
            }
            Ok(count)
        }
        async fn revoke_all_for_user(
            &self,
            user_id: Uuid,
            except_session_id: Option<Uuid>,
            reason: &str,
        ) -> Result<u64, DomainError> {
            let mut count = 0;
            for s in self.0.lock().await.values_mut() {
                if s.user_id == user_id && Some(s.id) != except_session_id && !s.is_revoked {
                    s.is_revoked = true;
                    s.revoked_reason = Some(reason.to_string());
                    count += 1;
                }
            }
            Ok(count)
        }
        async fn invalidate(&self, token_hash: &str) -> Result<(), DomainError> {
            for s in self.0.lock().await.values_mut() {
                if s.token == token_hash {
                    s.is_revoked = true;
                }
            }
            Ok(())
        }
        async fn consume_mfa_challenge(&self, token_hash: &str) -> Result<bool, DomainError> {
            let mut map = self.0.lock().await;
            let key = map
                .iter()
                .find(|(_, s)| s.token == token_hash && !s.is_mfa_verified)
                .map(|(k, _)| *k);
            if let Some(id) = key {
                map.remove(&id);
                return Ok(true);
            }
            Ok(false)
        }
        async fn cleanup_expired(&self, _before: DateTime<Utc>) -> Result<u64, DomainError> {
            Ok(0)
        }
    }

    struct MemMfaRepo;
    #[async_trait]
    impl MfaFactorRepository for MemMfaRepo {
        async fn find_by_user(&self, _user_id: Uuid) -> Result<Vec<MfaFactor>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_id(&self, _id: Uuid) -> Result<Option<MfaFactor>, DomainError> {
            Ok(None)
        }
        async fn save(&self, _factor: &MfaFactor) -> Result<(), DomainError> {
            Ok(())
        }
        async fn delete(&self, _id: Uuid) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct MemRecoveryRepo;
    #[async_trait]
    impl MfaRecoveryCodeRepository for MemRecoveryRepo {
        async fn find_active_by_user(
            &self,
            _user_id: Uuid,
        ) -> Result<Vec<MfaRecoveryCode>, DomainError> {
            Ok(vec![])
        }
        async fn save_all(&self, _codes: &[MfaRecoveryCode]) -> Result<(), DomainError> {
            Ok(())
        }
        async fn mark_used(&self, _id: Uuid) -> Result<bool, DomainError> {
            Ok(false)
        }
    }

    struct MemDeviceRepo;
    #[async_trait]
    impl UserDeviceRepository for MemDeviceRepo {
        async fn find_by_user(&self, _user_id: Uuid) -> Result<Vec<UserDevice>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_device_id(
            &self,
            _user_id: Uuid,
            _device_id: &str,
        ) -> Result<Option<UserDevice>, DomainError> {
            Ok(None)
        }
        async fn save(&self, _device: &UserDevice) -> Result<(), DomainError> {
            Ok(())
        }
        async fn revoke_for_user(
            &self,
            _user_id: Uuid,
            _device_id: Uuid,
        ) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct MemIdentityRepo(Mutex<Vec<UserIdentity>>);
    impl MemIdentityRepo {
        fn new() -> Self {
            Self(Mutex::new(Vec::new()))
        }
    }
    #[async_trait]
    impl UserIdentityRepository for MemIdentityRepo {
        async fn find_by_provider(
            &self,
            provider: &str,
            provider_user_id: &str,
        ) -> Result<Option<UserIdentity>, DomainError> {
            Ok(self
                .0
                .lock()
                .await
                .iter()
                .find(|i| {
                    i.provider.to_string().eq_ignore_ascii_case(provider)
                        && i.provider_user_id == provider_user_id
                })
                .cloned())
        }
        async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserIdentity>, DomainError> {
            Ok(self
                .0
                .lock()
                .await
                .iter()
                .filter(|i| i.user_id == user_id)
                .cloned()
                .collect())
        }
        async fn save(&self, identity: &UserIdentity) -> Result<(), DomainError> {
            let mut items = self.0.lock().await;
            if let Some(existing) = items.iter_mut().find(|i| i.id == identity.id) {
                *existing = identity.clone();
            } else {
                items.push(identity.clone());
            }
            Ok(())
        }
        async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
            self.0.lock().await.retain(|i| i.id != id);
            Ok(())
        }
    }

    struct FakeTokenService;
    #[async_trait]
    impl TokenService for FakeTokenService {
        async fn generate_access_token(
            &self,
            user_id: &str,
            org_id: &str,
            role: &str,
            session_id: Uuid,
            platform: ClientPlatform,
            _ttl_seconds: i64,
        ) -> Result<String, DomainError> {
            Ok(format!(
                "access:{user_id}:{org_id}:{role}:{session_id}:{}:{}",
                platform.as_str(),
                Uuid::new_v4()
            ))
        }
        async fn generate_refresh_token(
            &self,
            user_id: &str,
            org_id: &str,
            role: &str,
            session_id: Uuid,
            platform: ClientPlatform,
            _ttl_seconds: i64,
        ) -> Result<String, DomainError> {
            Ok(format!(
                "refresh:{user_id}:{org_id}:{role}:{session_id}:{}:{}",
                platform.as_str(),
                Uuid::new_v4()
            ))
        }
        async fn generate_mfa_token(
            &self,
            user_id: &str,
            org_id: &str,
            role: &str,
        ) -> Result<String, DomainError> {
            Ok(format!("mfa:{user_id}:{org_id}:{role}:{}", Uuid::new_v4()))
        }
        async fn validate_token(&self, token: &str) -> Result<TokenClaims, DomainError> {
            let parts: Vec<&str> = token.split(':').collect();
            if parts.first() != Some(&"access") || parts.len() < 6 {
                return Err(DomainError::Unauthorized("Invalid access token".into()));
            }
            Ok(TokenClaims {
                sub: parts[1].to_string(),
                org_id: parts[2].to_string(),
                role: parts[3].to_string(),
                sid: Uuid::parse_str(parts[4]).ok(),
                jti: parts.get(6).map(|s| s.to_string()),
                platform: Some(ClientPlatform::from(parts[5])),
                exp: None,
                iat: None,
            })
        }
        async fn validate_refresh_token(&self, token: &str) -> Result<TokenClaims, DomainError> {
            let parts: Vec<&str> = token.split(':').collect();
            if parts.first() != Some(&"refresh") || parts.len() < 6 {
                return Err(DomainError::Unauthorized("Invalid refresh token".into()));
            }
            Ok(TokenClaims {
                sub: parts[1].to_string(),
                org_id: parts[2].to_string(),
                role: parts[3].to_string(),
                sid: Uuid::parse_str(parts[4]).ok(),
                jti: parts.get(6).map(|s| s.to_string()),
                platform: Some(ClientPlatform::from(parts[5])),
                exp: None,
                iat: None,
            })
        }
        async fn validate_mfa_token(&self, token: &str) -> Result<TokenClaims, DomainError> {
            let parts: Vec<&str> = token.split(':').collect();
            if parts.first() != Some(&"mfa") || parts.len() < 4 {
                return Err(DomainError::Unauthorized("Invalid mfa token".into()));
            }
            Ok(TokenClaims {
                sub: parts[1].to_string(),
                org_id: parts[2].to_string(),
                role: parts[3].to_string(),
                sid: None,
                jti: None,
                platform: None,
                exp: None,
                iat: None,
            })
        }
    }

    struct FakeHasher;
    #[async_trait]
    impl PasswordHasher for FakeHasher {
        async fn hash(&self, password: &str) -> Result<String, DomainError> {
            Ok(format!("hash:{password}"))
        }
        async fn verify(&self, password: &str, hash: &str) -> Result<bool, DomainError> {
            Ok(hash == format!("hash:{password}"))
        }
    }

    struct FakeTotp;
    impl TotpService for FakeTotp {
        fn generate_secret(&self) -> String {
            "SECRET".into()
        }
        fn generate_qr_uri(&self, _: &str, _: &str, _: &str) -> String {
            "otpauth://totp/test".into()
        }
        fn generate_recovery_codes(&self, _: usize) -> Vec<String> {
            vec![]
        }
        fn encrypt_secret(&self, s: &str) -> Result<String, DomainError> {
            Ok(s.into())
        }
        fn decrypt_secret(&self, s: &str) -> Result<String, DomainError> {
            Ok(s.into())
        }
        fn verify_code(&self, _: &str, _: &str) -> bool {
            false
        }
    }

    struct FakeOidc;
    #[async_trait]
    impl OidcService for FakeOidc {
        async fn verify_google_token(
            &self,
            token: &str,
        ) -> Result<orbis_domain::entities::identity::IdentityProfile, DomainError> {
            if token == "bad" {
                return Err(DomainError::Unauthorized("invalid".into()));
            }
            Ok(orbis_domain::entities::identity::IdentityProfile {
                subject: Some(format!("sub:{token}")),
                name: Some("Teacher User".into()),
                given_name: Some("Teacher".into()),
                family_name: Some("User".into()),
                email: Some("teacher@orbis.edu".into()),
                email_verified: Some(true),
                picture: None,
                locale: None,
            })
        }

        async fn verify_identity(
            &self,
            _config: &IdentityGatewayConfig,
            assertion: IdentityAssertion,
        ) -> Result<orbis_domain::entities::identity::IdentityProfile, DomainError> {
            match assertion {
                IdentityAssertion::IdToken(t) => self.verify_google_token(&t).await,
                IdentityAssertion::AuthorizationCode { code, .. } => {
                    self.verify_google_token(&code).await
                }
            }
        }

        async fn build_authorization_url(
            &self,
            config: &IdentityGatewayConfig,
            redirect_uri: &str,
            state: &str,
            code_challenge: Option<&str>,
            _nonce: Option<&str>,
        ) -> Result<String, DomainError> {
            let client_id = config.client_id.as_deref().unwrap_or("missing-client");
            let pkce = code_challenge.unwrap_or("");
            Ok(format!(
                "https://idp.example.edu/authorize?client_id={client_id}&redirect_uri={redirect_uri}&state={state}&code_challenge={pkce}"
            ))
        }
    }

    struct MemIntegrationRepo(Mutex<Vec<orbis_domain::entities::integration::IntegrationConfig>>);
    #[async_trait]
    impl IntegrationRepository for MemIntegrationRepo {
        async fn find_configs_by_org(
            &self,
            org_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::integration::IntegrationConfig>, DomainError>
        {
            Ok(self
                .0
                .lock()
                .await
                .iter()
                .filter(|c| c.org_id == org_id)
                .cloned()
                .collect())
        }
        async fn get_secrets_by_config(
            &self,
            _config_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::integration::IntegrationSecret>, DomainError>
        {
            Ok(vec![])
        }
        async fn save_config(
            &self,
            config: &orbis_domain::entities::integration::IntegrationConfig,
        ) -> Result<(), DomainError> {
            self.0.lock().await.push(config.clone());
            Ok(())
        }
        async fn save_secret(
            &self,
            _secret: &orbis_domain::entities::integration::IntegrationSecret,
        ) -> Result<(), DomainError> {
            Ok(())
        }
        async fn find_config_by_provider(
            &self,
            org_id: Uuid,
            provider_name: &str,
        ) -> Result<Option<orbis_domain::entities::integration::IntegrationConfig>, DomainError>
        {
            Ok(self
                .0
                .lock()
                .await
                .iter()
                .find(|c| c.org_id == org_id && c.provider_name.eq_ignore_ascii_case(provider_name))
                .cloned())
        }
        async fn delete_config(&self, config_id: Uuid) -> Result<(), DomainError> {
            self.0.lock().await.retain(|c| c.id != config_id);
            Ok(())
        }
        async fn delete_by_provider(
            &self,
            org_id: Uuid,
            provider_name: &str,
        ) -> Result<(), DomainError> {
            self.0.lock().await.retain(|c| {
                !(c.org_id == org_id && c.provider_name.eq_ignore_ascii_case(provider_name))
            });
            Ok(())
        }
    }

    struct MemSettingsRepo(Mutex<OrganizationSettings>);
    #[async_trait]
    impl SettingsRepository for MemSettingsRepo {
        async fn get_settings(&self, _org_id: Uuid) -> Result<OrganizationSettings, DomainError> {
            Ok(self.0.lock().await.clone())
        }
        async fn save_settings(
            &self,
            _ctx: &RequestContext,
            _org_id: Uuid,
            settings: &OrganizationSettings,
        ) -> Result<(), DomainError> {
            *self.0.lock().await = settings.clone();
            Ok(())
        }
    }

    struct AllowPerms;
    #[async_trait]
    impl PermissionCheckerPort for AllowPerms {
        async fn check(&self, _: &RequestContext, _: Permission) -> Result<(), DomainError> {
            Ok(())
        }
        async fn has_permission(&self, _: Uuid, _: Uuid, _: &str) -> Result<bool, DomainError> {
            Ok(true)
        }
        async fn get_user_permissions(&self, _: Uuid, _: Uuid) -> Result<Vec<String>, DomainError> {
            Ok(vec!["grade:write".into()])
        }
        async fn get_user_roles(&self, _: Uuid, _: Uuid) -> Result<Vec<String>, DomainError> {
            Ok(vec!["teacher".into()])
        }
    }

    fn test_ctx(org_id: Uuid) -> RequestContext {
        RequestContext {
            tenant_id: org_id,
            actor: Actor::System,
            request_id: "test".into(),
            source: crate::context::ActionSource::Api,
            org_unit_path: None,
        }
    }

    fn build_harness(
        settings: OrganizationSettings,
    ) -> (AuthService, Arc<MemSessionRepo>, Arc<MemUserRepo>, User) {
        let org_id = Uuid::new_v4();
        let user = User {
            id: Uuid::new_v4(),
            person_id: Uuid::new_v4(),
            org_id,
            email: Some("teacher@orbis.edu".into()),
            is_email_verified: true,
            phone: None,
            is_phone_verified: false,
            password_hash: Some("hash:secret123".into()),
            is_mfa_enabled: false,
            status: "active".into(),
            login_count: 0,
            failed_login_attempts: 0,
            locked_until: None,
            is_deleted: false,
            created_by: None,
            updated_by: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let mut users = HashMap::new();
        users.insert(user.id, user.clone());
        let user_repo = Arc::new(MemUserRepo(Mutex::new(users)));
        let session_repo = Arc::new(MemSessionRepo(Mutex::new(HashMap::new())));
        let settings_repo = Arc::new(MemSettingsRepo(Mutex::new(settings)));

        let service = AuthService::new(
            user_repo.clone(),
            Arc::new(MemPersonRepo),
            session_repo.clone(),
            Arc::new(MemMfaRepo),
            Arc::new(MemRecoveryRepo),
            Arc::new(MemDeviceRepo),
            Arc::new(MemIdentityRepo::new()),
            Arc::new(FakeTokenService),
            Arc::new(FakeHasher),
            Arc::new(FakeTotp),
            Arc::new(FakeOidc),
            None,
            Arc::new(AllowPerms),
        )
        .with_settings_repo(settings_repo);

        (service, session_repo, user_repo, user)
    }

    #[tokio::test]
    async fn user_registration_rejects_foreign_organization() {
        let (service, _, users, existing_user) = build_harness(OrganizationSettings::default());
        let result = service
            .register_user(
                &test_ctx(existing_user.org_id),
                "Another User".into(),
                Some("another@orbis.edu".into()),
                Some("secret123".into()),
                None,
                Some(Uuid::new_v4()),
            )
            .await;
        assert!(matches!(result, Err(DomainError::NotFound(_))));
        assert_eq!(users.0.lock().await.len(), 1);
    }

    #[tokio::test]
    async fn desktop_and_mobile_have_independent_sessions_and_owner_scoped_sign_out() {
        let (service, _, _, user) = build_harness(OrganizationSettings::default());
        let ctx = test_ctx(user.org_id);
        let desktop = service
            .login_with_meta(
                &ctx,
                "teacher@orbis.edu",
                "secret123",
                &SessionClientMetadata {
                    platform: ClientPlatform::Desktop,
                    device_id: Some("desktop-1".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let mobile = service
            .login_with_meta(
                &ctx,
                "teacher@orbis.edu",
                "secret123",
                &SessionClientMetadata {
                    platform: ClientPlatform::Mobile,
                    device_id: Some("phone-1".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let desktop_id = desktop.session.unwrap().session_id;
        let mobile_id = mobile.session.unwrap().session_id;
        assert_ne!(desktop_id, mobile_id);
        let active = service
            .list_sessions(user.id, Some(mobile_id))
            .await
            .unwrap();
        assert_eq!(active.len(), 2);
        assert_eq!(active.iter().filter(|s| s.is_current).count(), 1);
        assert!(active.iter().any(|s| s.id == mobile_id && s.is_current));
        assert!(
            service
                .revoke_session_by_id(Uuid::new_v4(), desktop_id)
                .await
                .is_err()
        );
        assert!(
            service
                .revoke_session_by_id(user.id, desktop_id)
                .await
                .unwrap()
        );
        let remaining = service
            .list_sessions(user.id, Some(mobile_id))
            .await
            .unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, mobile_id);
        assert!(
            service
                .refresh_session(
                    &desktop.refresh_token.unwrap(),
                    &SessionClientMetadata::default()
                )
                .await
                .is_err()
        );
        assert!(
            service
                .refresh_session(
                    &mobile.refresh_token.unwrap(),
                    &SessionClientMetadata::default()
                )
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn platform_policies_differ_between_web_desktop_and_mobile() {
        let (service, _, _, user) = build_harness(OrganizationSettings::default());
        let ctx = test_ctx(user.org_id);

        let web_login = service
            .login_with_meta(
                &ctx,
                "teacher@orbis.edu",
                "secret123",
                &SessionClientMetadata {
                    platform: ClientPlatform::Web,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let mobile_login = service
            .login_with_meta(
                &ctx,
                "teacher@orbis.edu",
                "secret123",
                &SessionClientMetadata {
                    platform: ClientPlatform::Mobile,
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        let web_meta = web_login.session.unwrap();
        let mobile_meta = mobile_login.session.unwrap();
        assert_eq!(web_meta.platform, ClientPlatform::Web);
        assert_eq!(web_meta.idle_timeout_minutes, 30);
        assert_eq!(mobile_meta.platform, ClientPlatform::Mobile);
        assert_eq!(mobile_meta.idle_timeout_minutes, 10080);
        assert!(mobile_meta.absolute_expires_at > web_meta.absolute_expires_at);
    }

    #[tokio::test]
    async fn refresh_rotation_supports_grace_window_and_revokes_family_on_reuse() {
        let mut settings = OrganizationSettings::default();
        settings.security.refresh_rotation_grace_seconds = 10;
        let (service, session_repo, _, user) = build_harness(settings);
        let ctx = test_ctx(user.org_id);

        let login = service
            .login_with_meta(
                &ctx,
                "teacher@orbis.edu",
                "secret123",
                &SessionClientMetadata::default(),
            )
            .await
            .unwrap();
        let refresh1 = login.refresh_token.unwrap();
        let sid = login.session.unwrap().session_id;

        // First rotation succeeds and returns new tokens.
        let rotated = service
            .refresh_session(&refresh1, &SessionClientMetadata::default())
            .await
            .unwrap();
        assert_ne!(rotated.refresh_token, refresh1);

        // Concurrent retry within grace window returns REFRESH_TOKEN_ROTATED_GRACE without revoking family.
        let grace_err = service
            .refresh_session(&refresh1, &SessionClientMetadata::default())
            .await
            .unwrap_err();
        match grace_err {
            DomainError::AuthPolicy { code, .. } => assert_eq!(code, "REFRESH_TOKEN_ROTATED_GRACE"),
            other => panic!("unexpected error: {other:?}"),
        }
        assert!(
            !session_repo
                .find_by_id(sid)
                .await
                .unwrap()
                .unwrap()
                .is_revoked
        );

        // Reuse outside grace window revokes the entire session family.
        {
            let mut map = session_repo.0.lock().await;
            let s = map.get_mut(&sid).unwrap();
            s.rotated_at = Some(Utc::now() - Duration::seconds(30));
        }
        let reuse_err = service
            .refresh_session(&refresh1, &SessionClientMetadata::default())
            .await
            .unwrap_err();
        match reuse_err {
            DomainError::AuthPolicy { code, .. } => assert_eq!(code, "TOKEN_REUSE_DETECTED"),
            other => panic!("unexpected error: {other:?}"),
        }
        assert!(
            session_repo
                .find_by_id(sid)
                .await
                .unwrap()
                .unwrap()
                .is_revoked
        );
    }

    #[tokio::test]
    async fn idle_and_absolute_timeouts_are_enforced_accurately() {
        let (service, session_repo, _, user) = build_harness(OrganizationSettings::default());
        let ctx = test_ctx(user.org_id);

        let login = service
            .login_with_meta(
                &ctx,
                "teacher@orbis.edu",
                "secret123",
                &SessionClientMetadata::default(),
            )
            .await
            .unwrap();
        let token = login.token.unwrap();
        let sid = login.session.unwrap().session_id;

        // Active user: last_active_at older than touch interval gets refreshed instead of expiring.
        {
            let mut map = session_repo.0.lock().await;
            let s = map.get_mut(&sid).unwrap();
            s.last_active_at = Some(Utc::now() - Duration::minutes(5));
        }
        assert!(service.authenticated_user(&token).await.is_ok());
        assert!(
            session_repo
                .find_by_id(sid)
                .await
                .unwrap()
                .unwrap()
                .last_active_at
                .unwrap()
                > Utc::now() - Duration::seconds(10)
        );

        // Idle past 30 minutes expires with SESSION_IDLE_EXPIRED.
        {
            let mut map = session_repo.0.lock().await;
            let s = map.get_mut(&sid).unwrap();
            s.last_active_at = Some(Utc::now() - Duration::minutes(35));
        }
        match service.authenticated_user(&token).await.unwrap_err() {
            DomainError::AuthPolicy { code, .. } => assert_eq!(code, "SESSION_IDLE_EXPIRED"),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[tokio::test]
    async fn brute_force_lockout_and_admin_unlock_work() {
        let mut settings = OrganizationSettings::default();
        settings.security.max_failed_login_attempts = 2;
        settings.security.lockout_duration_minutes = 15;
        let (service, _, _, user) = build_harness(settings);
        let ctx = test_ctx(user.org_id);

        assert!(
            service
                .login(&ctx, "teacher@orbis.edu", "wrong1")
                .await
                .is_err()
        );
        match service
            .login(&ctx, "teacher@orbis.edu", "wrong2")
            .await
            .unwrap_err()
        {
            DomainError::AuthPolicy { code, .. } => assert_eq!(code, "ACCOUNT_LOCKED"),
            other => panic!("unexpected error: {other:?}"),
        }
        // Even with the right password while locked, login must reject.
        match service
            .login(&ctx, "teacher@orbis.edu", "secret123")
            .await
            .unwrap_err()
        {
            DomainError::AuthPolicy { code, .. } => assert_eq!(code, "ACCOUNT_LOCKED"),
            other => panic!("unexpected error: {other:?}"),
        }

        // Admin unlock restores access.
        service.unlock_user_account(&ctx, user.id).await.unwrap();
        assert!(
            service
                .login(&ctx, "teacher@orbis.edu", "secret123")
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn stay_signed_in_false_caps_session_lifetime() {
        let mut settings = OrganizationSettings::default();
        settings.security.mobile.absolute_lifetime_hours = 720;
        let (service, _, _, user) = build_harness(settings);
        let ctx = test_ctx(user.org_id);
        let meta = SessionClientMetadata {
            platform: ClientPlatform::Mobile,
            ..Default::default()
        };

        let non_persistent = service
            .login_with_meta_opts(&ctx, "teacher@orbis.edu", "secret123", &meta, false)
            .await
            .unwrap();
        let abs = non_persistent.session.unwrap().absolute_expires_at;
        assert!(abs <= Utc::now() + Duration::hours(12) + Duration::minutes(1));
    }

    #[tokio::test]
    async fn unified_identity_gateway_lists_enabled_sso_providers_and_builds_authorize_urls() {
        let mut settings = OrganizationSettings::default();
        settings.security.allow_google_sso = true;
        let (base_service, session_repo, user_repo, user) = build_harness(settings);

        let oidc_cfg = orbis_domain::entities::integration::IntegrationConfig {
            id: Uuid::new_v4(),
            org_id: user.org_id,
            provider_name: "oidc-sso".into(),
            category: "identity".into(),
            is_enabled: true,
            env: "production".into(),
            settings: Some(serde_json::json!({
                "display_name": "Keycloak Campus",
                "issuer_url": "https://idp.example.edu/realms/orbis",
                "client_id": "orbis-portal",
                "enable_sso": true
            })),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let google_cfg = orbis_domain::entities::integration::IntegrationConfig {
            id: Uuid::new_v4(),
            org_id: user.org_id,
            provider_name: "google-workspace".into(),
            category: "identity".into(),
            is_enabled: true,
            env: "production".into(),
            settings: Some(serde_json::json!({
                "client_id": "google-client-123",
                "enable_sso": true
            })),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let disabled_ms = orbis_domain::entities::integration::IntegrationConfig {
            id: Uuid::new_v4(),
            org_id: user.org_id,
            provider_name: "microsoft-365".into(),
            category: "identity".into(),
            is_enabled: false,
            env: "production".into(),
            settings: Some(serde_json::json!({
                "client_id": "ms-disabled"
            })),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let integration_repo = Arc::new(MemIntegrationRepo(Mutex::new(vec![
            oidc_cfg,
            google_cfg,
            disabled_ms,
        ])));
        let identity_repo = Arc::new(MemIdentityRepo::new());
        let mut alt_settings = OrganizationSettings::default();
        alt_settings.security.allow_google_sso = true;
        let settings_repo = Arc::new(MemSettingsRepo(Mutex::new(alt_settings)));

        let service = AuthService::new(
            user_repo.clone(),
            Arc::new(MemPersonRepo),
            session_repo.clone(),
            Arc::new(MemMfaRepo),
            Arc::new(MemRecoveryRepo),
            Arc::new(MemDeviceRepo),
            identity_repo,
            Arc::new(FakeTokenService),
            Arc::new(FakeHasher),
            Arc::new(FakeTotp),
            Arc::new(FakeOidc),
            Some(integration_repo),
            Arc::new(AllowPerms),
        )
        .with_settings_repo(settings_repo.clone());

        let providers = service
            .list_public_identity_providers(Some(user.org_id))
            .await
            .unwrap();
        let ids: Vec<&str> = providers.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["google", "oidc"]);
        assert_eq!(
            providers[1].display_name.as_deref(),
            Some("Keycloak Campus")
        );

        let auth_url = service
            .authorize_external_identity(
                Some(user.org_id),
                "oidc",
                "https://school.edu/login/oidc",
                "state123",
                Some("pkce456"),
                None,
            )
            .await
            .unwrap();
        assert!(auth_url.contains("client_id=orbis-portal"));
        assert!(auth_url.contains("code_challenge=pkce456"));

        // When org turns off Google SSO policy, Google is excluded from public providers.
        settings_repo.0.lock().await.security.allow_google_sso = false;
        service.invalidate_security_cache(user.org_id).await;
        let filtered = service
            .list_public_identity_providers(Some(user.org_id))
            .await
            .unwrap();
        assert_eq!(
            filtered.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            vec!["oidc"]
        );
        drop(base_service);
    }

    #[tokio::test]
    async fn link_login_and_unlink_guard_work_via_unified_gateway() {
        let mut settings = OrganizationSettings::default();
        settings.security.allow_google_sso = true;
        let (service, _, user_repo, mut user) = build_harness(settings);

        // Configure passwordless user inside the harness
        user.password_hash = None;
        user_repo.save(&user).await.unwrap();

        let user_ctx = RequestContext {
            tenant_id: user.org_id,
            actor: Actor::User(user.id),
            request_id: "test".into(),
            source: crate::context::ActionSource::Api,
            org_unit_path: None,
        };

        // Link OIDC identity
        let linked = service
            .link_external_identity(
                &user_ctx,
                "oidc",
                IdentityAssertion::IdToken("oidc-alice".into()),
            )
            .await
            .unwrap();
        assert_eq!(linked.provider, IdentityProvider::Oidc);
        assert_eq!(
            service.list_user_identities(user.id).await.unwrap().len(),
            1
        );

        // Unlinking sole auth method on passwordless user must be rejected
        let unlink_err = service
            .unlink_user_identity(&user_ctx, "oidc")
            .await
            .unwrap_err();
        assert!(matches!(unlink_err, DomainError::Validation(_)));

        // Login via linked OIDC external subject creates session
        let login = service
            .login_external_identity(
                "oidc",
                Some(user.org_id),
                IdentityAssertion::IdToken("oidc-alice".into()),
                &SessionClientMetadata::default(),
                true,
            )
            .await
            .unwrap();
        assert!(login.token.is_some());
        assert!(login.session.is_some());

        // Link second identity (Google), then unlinking OIDC succeeds
        service
            .link_external_identity(
                &user_ctx,
                "google",
                IdentityAssertion::IdToken("google-alice".into()),
            )
            .await
            .unwrap();
        assert!(
            service
                .unlink_user_identity(&user_ctx, "oidc")
                .await
                .unwrap()
        );
        assert_eq!(
            service.list_user_identities(user.id).await.unwrap().len(),
            1
        );
    }
}
