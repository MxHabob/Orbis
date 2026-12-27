use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder, Set, sea_query::Expr,
};
use uuid::Uuid;

use crate::models::user_session::{self, Entity as SessionEntity};
use orbis_app::ports::repositories::SessionRepository;
use orbis_domain::entities::session::{ClientPlatform, Session};
use orbis_domain::errors::DomainError;

pub struct SessionRepoImpl {
    pub db: DatabaseConnection,
}

fn map_model(m: user_session::Model) -> Session {
    let absolute_expires_at = m
        .absolute_expires_at
        .or(m.refresh_expires_at)
        .unwrap_or(m.expires_at);
    Session {
        id: m.id,
        user_id: m.user_id,
        device_id: m.device_id,
        token: m.token,
        refresh_token: m.refresh_token,
        previous_refresh_token: m.previous_refresh_token,
        family_id: m.family_id,
        platform: ClientPlatform::from(m.platform.as_str()),
        is_revoked: m.is_revoked,
        revoked_reason: m.revoked_reason,
        is_current: m.is_current,
        is_trusted: m.is_trusted,
        is_mfa_verified: m.is_mfa_verified,
        expires_at: m.expires_at,
        refresh_expires_at: m.refresh_expires_at,
        absolute_expires_at,
        last_active_at: m.last_active_at,
        rotated_at: m.rotated_at,
        client_ip: m.client_ip,
        user_agent: m.user_agent,
        device_name: m.device_name,
        device_os: m.device_os,
        device_browser: m.device_browser,
        created_at: m.created_at,
    }
}

#[async_trait]
impl SessionRepository for SessionRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Session>, DomainError> {
        let model = SessionEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_model))
    }

    async fn find_by_token(&self, token_hash: &str) -> Result<Option<Session>, DomainError> {
        let model = SessionEntity::find()
            .filter(user_session::Column::Token.eq(token_hash))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(map_model))
    }

    async fn find_by_refresh_token(
        &self,
        refresh_token_hash: &str,
    ) -> Result<Option<Session>, DomainError> {
        let model = SessionEntity::find()
            .filter(
                Condition::any()
                    .add(user_session::Column::RefreshToken.eq(refresh_token_hash))
                    .add(user_session::Column::PreviousRefreshToken.eq(refresh_token_hash)),
            )
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(map_model))
    }

    async fn find_active_by_user(&self, user_id: Uuid) -> Result<Vec<Session>, DomainError> {
        let now = Utc::now();
        let models = SessionEntity::find()
            .filter(user_session::Column::UserId.eq(user_id))
            .filter(user_session::Column::IsRevoked.eq(false))
            .filter(user_session::Column::RefreshToken.is_not_null())
            .filter(
                Condition::any()
                    .add(user_session::Column::RefreshExpiresAt.is_null())
                    .add(user_session::Column::RefreshExpiresAt.gt(now)),
            )
            .filter(
                Condition::any()
                    .add(user_session::Column::AbsoluteExpiresAt.gt(now))
                    .add(
                        Condition::all()
                            .add(user_session::Column::AbsoluteExpiresAt.is_null())
                            .add(user_session::Column::ExpiresAt.gt(now)),
                    ),
            )
            .order_by_asc(user_session::Column::CreatedAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(map_model).collect())
    }

    async fn save(&self, session: &Session) -> Result<(), DomainError> {
        let active_model = user_session::ActiveModel {
            id: Set(session.id),
            user_id: Set(session.user_id),
            token: Set(session.token.clone()),
            refresh_token: Set(session.refresh_token.clone()),
            previous_refresh_token: Set(session.previous_refresh_token.clone()),
            device_id: Set(session.device_id),
            family_id: Set(session.family_id.clone()),
            platform: Set(session.platform.as_str().to_string()),
            is_revoked: Set(session.is_revoked),
            revoked_reason: Set(session.revoked_reason.clone()),
            is_current: Set(session.is_current),
            is_trusted: Set(session.is_trusted),
            is_mfa_verified: Set(session.is_mfa_verified),
            expires_at: Set(session.expires_at),
            refresh_expires_at: Set(session.refresh_expires_at),
            absolute_expires_at: Set(Some(session.absolute_expires_at)),
            last_active_at: Set(session.last_active_at),
            rotated_at: Set(session.rotated_at),
            client_ip: Set(session.client_ip.clone()),
            user_agent: Set(session.user_agent.clone()),
            device_name: Set(session.device_name.clone()),
            device_os: Set(session.device_os.clone()),
            device_browser: Set(session.device_browser.clone()),
            created_at: Set(session.created_at),
        };

        if SessionEntity::find_by_id(session.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
            // A refresh racing a remote sign-out must never reactivate a revoked session.
            let result = SessionEntity::update_many()
                .set(active_model)
                .filter(user_session::Column::Id.eq(session.id))
                .filter(user_session::Column::IsRevoked.eq(false))
                .exec(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            if result.rows_affected == 0 {
                return Err(DomainError::Unauthorized("Session revoked".into()));
            }
        } else {
            active_model
                .insert(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }

        Ok(())
    }

    async fn touch_last_active(
        &self,
        session_id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        let min_gap = at - chrono::Duration::seconds(5);
        SessionEntity::update_many()
            .col_expr(user_session::Column::LastActiveAt, Expr::value(at))
            .filter(user_session::Column::Id.eq(session_id))
            .filter(user_session::Column::IsRevoked.eq(false))
            .filter(
                Condition::any()
                    .add(user_session::Column::LastActiveAt.is_null())
                    .add(user_session::Column::LastActiveAt.lt(min_gap)),
            )
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }

    async fn revoke_by_id(&self, session_id: Uuid, reason: &str) -> Result<bool, DomainError> {
        let res = SessionEntity::update_many()
            .col_expr(user_session::Column::IsRevoked, Expr::value(true))
            .col_expr(user_session::Column::IsCurrent, Expr::value(false))
            .col_expr(
                user_session::Column::RevokedReason,
                Expr::value(reason.to_string()),
            )
            .filter(user_session::Column::Id.eq(session_id))
            .filter(user_session::Column::IsRevoked.eq(false))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(res.rows_affected > 0)
    }

    async fn revoke_family(&self, family_id: &str, reason: &str) -> Result<u64, DomainError> {
        let res = SessionEntity::update_many()
            .col_expr(user_session::Column::IsRevoked, Expr::value(true))
            .col_expr(user_session::Column::IsCurrent, Expr::value(false))
            .col_expr(
                user_session::Column::RevokedReason,
                Expr::value(reason.to_string()),
            )
            .filter(user_session::Column::FamilyId.eq(family_id))
            .filter(user_session::Column::IsRevoked.eq(false))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(res.rows_affected)
    }

    async fn revoke_all_for_user(
        &self,
        user_id: Uuid,
        except_session_id: Option<Uuid>,
        reason: &str,
    ) -> Result<u64, DomainError> {
        let mut query = SessionEntity::update_many()
            .col_expr(user_session::Column::IsRevoked, Expr::value(true))
            .col_expr(user_session::Column::IsCurrent, Expr::value(false))
            .col_expr(
                user_session::Column::RevokedReason,
                Expr::value(reason.to_string()),
            )
            .filter(user_session::Column::UserId.eq(user_id))
            .filter(user_session::Column::IsRevoked.eq(false));
        if let Some(keep_id) = except_session_id {
            query = query.filter(user_session::Column::Id.ne(keep_id));
        }
        let res = query
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(res.rows_affected)
    }

    async fn invalidate(&self, token_hash: &str) -> Result<(), DomainError> {
        SessionEntity::update_many()
            .col_expr(user_session::Column::IsRevoked, Expr::value(true))
            .col_expr(user_session::Column::IsCurrent, Expr::value(false))
            .col_expr(
                user_session::Column::RevokedReason,
                Expr::value("logout".to_string()),
            )
            .filter(user_session::Column::Token.eq(token_hash))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }

    async fn consume_mfa_challenge(&self, token_hash: &str) -> Result<bool, DomainError> {
        let result = SessionEntity::delete_many()
            .filter(user_session::Column::Token.eq(token_hash))
            .filter(user_session::Column::IsMfaVerified.eq(false))
            .filter(user_session::Column::ExpiresAt.gt(Utc::now()))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(result.rows_affected == 1)
    }

    async fn cleanup_expired(&self, before: DateTime<Utc>) -> Result<u64, DomainError> {
        let res = SessionEntity::delete_many()
            .filter(
                Condition::any()
                    .add(user_session::Column::AbsoluteExpiresAt.lt(before))
                    .add(
                        Condition::all()
                            .add(user_session::Column::IsRevoked.eq(true))
                            .add(user_session::Column::CreatedAt.lt(before)),
                    ),
            )
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(res.rows_affected)
    }
}
