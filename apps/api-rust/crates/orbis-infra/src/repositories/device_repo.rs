use crate::models::user_device::{self, Entity as DeviceEntity};
use crate::models::user_session;
use async_trait::async_trait;
use orbis_app::ports::repositories::UserDeviceRepository;
use orbis_domain::entities::device::{DeviceType, UserDevice};
use orbis_domain::errors::DomainError;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
    TransactionTrait, sea_query::Expr,
};
use uuid::Uuid;

pub struct UserDeviceRepoImpl {
    pub db: DatabaseConnection,
}

#[async_trait]
impl UserDeviceRepository for UserDeviceRepoImpl {
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserDevice>, DomainError> {
        let models = DeviceEntity::find()
            .filter(user_device::Column::UserId.eq(user_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models
            .into_iter()
            .map(|m| UserDevice {
                id: m.id,
                user_id: m.user_id,
                device_id: m.device_id,
                device_name: m.device_name,
                device_type: DeviceType::from(m.device_type.as_str()),
                os: m.os,
                browser: m.browser,
                client_ip: m.client_ip,
                user_agent: m.user_agent,
                fingerprint_hash: m.fingerprint_hash,
                is_trusted: m.is_trusted,
                trusted_until: m.trusted_until,
                first_seen_at: m.first_seen_at,
                last_active_at: m.last_active_at,
            })
            .collect())
    }

    async fn find_by_device_id(
        &self,
        user_id: Uuid,
        device_id: &str,
    ) -> Result<Option<UserDevice>, DomainError> {
        let model = DeviceEntity::find()
            .filter(user_device::Column::UserId.eq(user_id))
            .filter(user_device::Column::DeviceId.eq(device_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(|m| UserDevice {
            id: m.id,
            user_id: m.user_id,
            device_id: m.device_id,
            device_name: m.device_name,
            device_type: DeviceType::from(m.device_type.as_str()),
            os: m.os,
            browser: m.browser,
            client_ip: m.client_ip,
            user_agent: m.user_agent,
            fingerprint_hash: m.fingerprint_hash,
            is_trusted: m.is_trusted,
            trusted_until: m.trusted_until,
            first_seen_at: m.first_seen_at,
            last_active_at: m.last_active_at,
        }))
    }

    async fn save(&self, device: &UserDevice) -> Result<(), DomainError> {
        let active_model = user_device::ActiveModel {
            id: Set(device.id),
            user_id: Set(device.user_id),
            device_id: Set(device.device_id.clone()),
            device_name: Set(device.device_name.clone()),
            device_type: Set(device.device_type.to_string()),
            os: Set(device.os.clone()),
            browser: Set(device.browser.clone()),
            client_ip: Set(device.client_ip.clone()),
            user_agent: Set(device.user_agent.clone()),
            fingerprint_hash: Set(device.fingerprint_hash.clone()),
            is_trusted: Set(device.is_trusted),
            trusted_until: Set(device.trusted_until),
            first_seen_at: Set(device.first_seen_at),
            last_active_at: Set(device.last_active_at),
        };

        if DeviceEntity::find_by_id(device.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
            active_model
                .update(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        } else {
            active_model
                .insert(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }

        Ok(())
    }

    async fn revoke_for_user(&self, user_id: Uuid, device_id: Uuid) -> Result<(), DomainError> {
        let internal = |error: sea_orm::DbErr| DomainError::Internal(error.to_string());
        let tx = self.db.begin().await.map_err(internal)?;
        user_session::Entity::update_many()
            .col_expr(user_session::Column::IsRevoked, Expr::value(true))
            .col_expr(user_session::Column::IsCurrent, Expr::value(false))
            .col_expr(
                user_session::Column::RevokedReason,
                Expr::value("device_revoked"),
            )
            .filter(user_session::Column::UserId.eq(user_id))
            .filter(user_session::Column::DeviceId.eq(device_id))
            .filter(user_session::Column::IsRevoked.eq(false))
            .exec(&tx)
            .await
            .map_err(internal)?;
        let deleted = DeviceEntity::delete_by_id(device_id)
            .filter(user_device::Column::UserId.eq(user_id))
            .exec(&tx)
            .await
            .map_err(internal)?;
        if deleted.rows_affected == 0 {
            tx.rollback().await.map_err(internal)?;
            return Err(DomainError::NotFound("Device not found".into()));
        }
        tx.commit().await.map_err(internal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repositories::session_repo::SessionRepoImpl;
    use chrono::{Duration, Utc};
    use orbis_app::ports::repositories::SessionRepository;
    use orbis_domain::entities::session::{ClientPlatform, Session};
    use sea_orm::{ConnectionTrait, Database, Schema};

    #[tokio::test]
    async fn revocation_is_owner_scoped_and_a_stale_refresh_cannot_restore_access() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("CREATE TABLE users (id BLOB PRIMARY KEY)")
            .await
            .unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(DeviceEntity),
            schema.create_table_from_entity(user_session::Entity),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let devices = UserDeviceRepoImpl { db: db.clone() };
        let sessions = SessionRepoImpl { db: db.clone() };
        let user_id = Uuid::new_v4();
        db.execute(sea_orm::Statement::from_sql_and_values(
            backend,
            "INSERT INTO users (id) VALUES ($1)",
            [user_id.into()],
        ))
        .await
        .unwrap();
        let now = Utc::now();
        let create_session = |device_id| Session {
            id: Uuid::new_v4(),
            user_id,
            device_id: Some(device_id),
            token: Uuid::new_v4().to_string(),
            refresh_token: Some(Uuid::new_v4().to_string()),
            previous_refresh_token: None,
            family_id: None,
            platform: ClientPlatform::Mobile,
            is_revoked: false,
            revoked_reason: None,
            is_current: true,
            is_trusted: false,
            is_mfa_verified: false,
            expires_at: now + Duration::minutes(15),
            refresh_expires_at: Some(now + Duration::days(1)),
            absolute_expires_at: now + Duration::days(1),
            last_active_at: Some(now),
            rotated_at: None,
            client_ip: None,
            user_agent: None,
            device_name: None,
            device_os: None,
            device_browser: None,
            created_at: now,
        };
        let device_id = Uuid::new_v4();
        devices
            .save(&UserDevice {
                id: device_id,
                user_id,
                device_id: "mobile".into(),
                device_name: "Phone".into(),
                device_type: DeviceType::Mobile,
                os: None,
                browser: None,
                client_ip: None,
                user_agent: None,
                fingerprint_hash: "mobile".into(),
                is_trusted: false,
                trusted_until: None,
                first_seen_at: now,
                last_active_at: now,
            })
            .await
            .unwrap();
        let first = create_session(device_id);
        let second = create_session(device_id);
        let desktop = create_session(Uuid::new_v4());
        for session in [&first, &second, &desktop] {
            sessions.save(session).await.unwrap();
        }
        assert!(
            devices
                .revoke_for_user(Uuid::new_v4(), device_id)
                .await
                .is_err()
        );
        assert_eq!(
            sessions.find_active_by_user(user_id).await.unwrap().len(),
            3
        );
        devices.revoke_for_user(user_id, device_id).await.unwrap();
        assert!(devices.find_by_user(user_id).await.unwrap().is_empty());
        assert!(sessions.save(&first).await.is_err());
        let active = sessions.find_active_by_user(user_id).await.unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, desktop.id);
    }
}
