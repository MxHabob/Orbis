use async_trait::async_trait;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QuerySelect, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::models::user::{self, Entity as UserEntity};
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::UserRepository;
use orbis_domain::entities::person::Person;
use orbis_domain::entities::user::User;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;

fn user_to_active_model(user: &User) -> user::ActiveModel {
    user::ActiveModel {
        id: Set(user.id),
        person_id: Set(user.person_id),
        org_id: Set(user.org_id),
        email: Set(user.email.clone()),
        is_email_verified: Set(user.is_email_verified),
        phone: Set(user.phone.clone()),
        is_phone_verified: Set(user.is_phone_verified),
        password_hash: Set(user.password_hash.clone()),
        is_mfa_enabled: Set(user.is_mfa_enabled),
        status: Set(user.status.clone()),
        login_count: Set(user.login_count),
        failed_login_attempts: Set(user.failed_login_attempts),
        locked_until: Set(user.locked_until),
        is_deleted: Set(user.is_deleted),
        created_by: Set(user.created_by),
        updated_by: Set(user.updated_by),
        created_at: Set(user.created_at),
        updated_at: Set(user.updated_at),
    }
}

pub struct UserRepoImpl {
    pub db: DatabaseConnection,
}

#[async_trait]
impl UserRepository for UserRepoImpl {
    async fn active_ids_by_person(
        &self,
        org_id: Uuid,
        person_id: Uuid,
    ) -> Result<Vec<Uuid>, DomainError> {
        UserEntity::find()
            .select_only()
            .column(user::Column::Id)
            .filter(user::Column::OrgId.eq(org_id))
            .filter(user::Column::PersonId.eq(person_id))
            .filter(user::Column::Status.eq("active"))
            .filter(user::Column::IsDeleted.eq(false))
            .limit(2)
            .into_tuple::<Uuid>()
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, DomainError> {
        let model = UserEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(|m| User {
            id: m.id,
            person_id: m.person_id,
            org_id: m.org_id,
            email: m.email,
            is_email_verified: m.is_email_verified,
            phone: m.phone,
            is_phone_verified: m.is_phone_verified,
            password_hash: m.password_hash,
            is_mfa_enabled: m.is_mfa_enabled,
            status: m.status,
            login_count: m.login_count,
            failed_login_attempts: m.failed_login_attempts,
            locked_until: m.locked_until,
            is_deleted: m.is_deleted,
            created_by: m.created_by,
            updated_by: m.updated_by,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_email(&self, email: &str) -> Result<Option<User>, DomainError> {
        let model = UserEntity::find()
            .filter(user::Column::Email.eq(email))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(|m| User {
            id: m.id,
            person_id: m.person_id,
            org_id: m.org_id,
            email: m.email,
            is_email_verified: m.is_email_verified,
            phone: m.phone,
            is_phone_verified: m.is_phone_verified,
            password_hash: m.password_hash,
            is_mfa_enabled: m.is_mfa_enabled,
            status: m.status,
            login_count: m.login_count,
            failed_login_attempts: m.failed_login_attempts,
            locked_until: m.locked_until,
            is_deleted: m.is_deleted,
            created_by: m.created_by,
            updated_by: m.updated_by,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<User>, DomainError> {
        let models = UserEntity::find()
            .filter(user::Column::OrgId.eq(org_id))
            .filter(user::Column::IsDeleted.eq(false))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models
            .into_iter()
            .map(|m| User {
                id: m.id,
                person_id: m.person_id,
                org_id: m.org_id,
                email: m.email,
                is_email_verified: m.is_email_verified,
                phone: m.phone,
                is_phone_verified: m.is_phone_verified,
                password_hash: m.password_hash,
                is_mfa_enabled: m.is_mfa_enabled,
                status: m.status,
                login_count: m.login_count,
                failed_login_attempts: m.failed_login_attempts,
                locked_until: m.locked_until,
                is_deleted: m.is_deleted,
                created_by: m.created_by,
                updated_by: m.updated_by,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn save(&self, user: &User) -> Result<(), DomainError> {
        let active_model = user_to_active_model(user);

        if UserEntity::find_by_id(user.id)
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

    async fn create_with_person(
        &self,
        ctx: &RequestContext,
        person: &Person,
        user: &User,
    ) -> Result<(), DomainError> {
        if user.org_id != ctx.tenant_id
            || person.org_id != Some(ctx.tenant_id)
            || user.person_id != person.id
        {
            return Err(DomainError::Validation(
                "User and person must belong to the request organization".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::person_repo::person_to_active_model(person)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        user_to_active_model(user)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::UserCreated {
                user_id: user.id,
                person_id: person.id,
                org_id: user.org_id,
                timestamp: user.created_at,
            },
            user.org_id,
            "user",
            Some(user.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_app::context::ActionSource;
    use orbis_domain::iam::actor::Actor;
    use sea_orm::{ConnectionTrait, Database, Schema, Statement};

    #[tokio::test]
    async fn person_user_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        db.execute(Statement::from_string(
            backend,
            "CREATE TABLE organizations (id TEXT PRIMARY KEY)",
        ))
        .await
        .unwrap();
        for table in [
            schema
                .create_table_from_entity(crate::models::person::Entity)
                .to_owned(),
            schema.create_table_from_entity(UserEntity).to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let org_id = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO organizations (id) VALUES (?)",
            [org_id.into()],
        ))
        .await
        .unwrap();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: Actor::System,
            request_id: "user-create-audit".into(),
            source: ActionSource::System,
            org_unit_path: None,
        };
        let now = chrono::Utc::now();
        let person = Person {
            id: Uuid::new_v4(),
            org_id: Some(org_id),
            first_name: "New".into(),
            middle_name: None,
            last_name: "User".into(),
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
            email: Some("new@orbis.test".into()),
            address: None,
            avatar_url: None,
            created_at: now,
            updated_at: now,
        };
        let user = User {
            id: Uuid::new_v4(),
            person_id: person.id,
            org_id,
            email: person.email.clone(),
            is_email_verified: false,
            phone: None,
            is_phone_verified: false,
            password_hash: None,
            is_mfa_enabled: false,
            status: "active".into(),
            login_count: 0,
            failed_login_attempts: 0,
            locked_until: None,
            is_deleted: false,
            created_by: None,
            updated_by: None,
            created_at: now,
            updated_at: now,
        };
        let repo = UserRepoImpl { db };
        assert!(repo.create_with_person(&ctx, &person, &user).await.is_err());
        assert!(repo.find_by_id(user.id).await.unwrap().is_none());
        assert!(
            crate::models::person::Entity::find_by_id(person.id)
                .one(&repo.db)
                .await
                .unwrap()
                .is_none()
        );
        repo.db
            .execute(
                backend.build(
                    &schema
                        .create_table_from_entity(crate::models::audit_event::Entity)
                        .to_owned(),
                ),
            )
            .await
            .unwrap();
        repo.create_with_person(&ctx, &person, &user).await.unwrap();
        assert!(repo.find_by_id(user.id).await.unwrap().is_some());
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .all(&repo.db)
                .await
                .unwrap()
                .len(),
            1
        );
    }
}
