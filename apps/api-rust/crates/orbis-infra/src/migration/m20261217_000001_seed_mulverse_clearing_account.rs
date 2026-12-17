use crate::models::{account, organization};
use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, Set};
use sea_orm_migration::prelude::*;
use uuid::Uuid;

#[derive(DeriveMigrationName)]
pub struct Migration;

const MULVERSE_ACCOUNT_NAME_EN: &str = "Mulverse Subscriptions Payable";
const MULVERSE_ACCOUNT_NAME_AR: &str = "مستحقات اشتراكات مالفيرس";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let now = Utc::now();

        let orgs = organization::Entity::find().all(db).await?;
        for org in orgs {
            let existing = account::Entity::find()
                .filter(account::Column::OrgId.eq(org.id))
                .all(db)
                .await?;

            let already_exists = existing.iter().any(|acc| {
                acc.name == MULVERSE_ACCOUNT_NAME_EN
                    || acc.name_ar.as_deref() == Some(MULVERSE_ACCOUNT_NAME_AR)
            });
            if already_exists {
                continue;
            }

            let find_by_code = |code: &str| existing.iter().find(|acc| acc.code == code);

            let (code, parent_id) = if let Some(parent_2104) = find_by_code("2104") {
                let chosen_code = ["210408", "210498", "210499"]
                    .into_iter()
                    .find(|candidate| find_by_code(candidate).is_none());
                match chosen_code {
                    Some(c) => (c.to_string(), Some(parent_2104.id)),
                    None => continue,
                }
            } else if let Some(parent_21) = find_by_code("21") {
                let chosen_code = ["2105", "2109", "2199"]
                    .into_iter()
                    .find(|candidate| find_by_code(candidate).is_none());
                match chosen_code {
                    Some(c) => (c.to_string(), Some(parent_21.id)),
                    None => continue,
                }
            } else {
                let fallback_parent = find_by_code("2").map(|acc| acc.id);
                let chosen_code = ["210408", "2105", "2199"]
                    .into_iter()
                    .find(|candidate| find_by_code(candidate).is_none());
                match chosen_code {
                    Some(c) => (c.to_string(), fallback_parent),
                    None => continue,
                }
            };

            account::ActiveModel {
                id: Set(Uuid::new_v4()),
                org_id: Set(org.id),
                code: Set(code),
                name: Set(MULVERSE_ACCOUNT_NAME_EN.to_string()),
                name_ar: Set(Some(MULVERSE_ACCOUNT_NAME_AR.to_string())),
                account_type: Set("liability".to_string()),
                sub_type: Set(None),
                parent_id: Set(parent_id),
                entity_type: Set(None),
                entity_id: Set(None),
                currency_code: Set(None),
                allow_multi_currency: Set(true),
                org_unit_id: Set(None),
                is_active: Set(true),
                created_by: Set(None),
                updated_by: Set(None),
                version: Set(1),
                created_at: Set(now.into()),
                updated_at: Set(now.into()),
            }
            .insert(db)
            .await?;
        }

        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
