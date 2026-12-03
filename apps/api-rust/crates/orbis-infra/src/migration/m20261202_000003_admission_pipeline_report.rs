use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"UPDATE report_definitions
                   SET name = 'Draft Registrations & Pending Enrollment Approvals',
                       name_ar = 'مسودات تسجيل الطلاب والتسجيلات بانتظار الاعتماد',
                       description = 'Existing inactive student drafts and enrollment records awaiting approval; interview outcomes are not stored by this system',
                       description_ar = 'مسودات الطلاب غير النشطة وطلبات التسجيل التي تنتظر الاعتماد؛ لا يتضمن مقابلات غير مسجلة في النظام',
                       parameters_json = '[{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":0},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":1}]',
                       data_provider_key = 'students.admission_pipeline',
                       version = version + 1,
                       updated_at = CURRENT_TIMESTAMP
                   WHERE code = 'rep.admission.new-applicants-pipeline'
                     AND is_system = TRUE"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"UPDATE report_definitions
                   SET name = 'Admissions Applications & Interview Pipeline',
                       name_ar = 'تقرير طلبات القبول والتسجيل والمقابلات الشخصية',
                       description = 'Status of new enrollment applications through assessment and approval stages',
                       description_ar = 'متابعة طلبات التسجيل الجديدة ونتائج المقابلات واختبارات القبول',
                       parameters_json = '[]',
                       data_provider_key = 'students.student_list',
                       version = version + 1,
                       updated_at = CURRENT_TIMESTAMP
                   WHERE code = 'rep.admission.new-applicants-pipeline'
                     AND is_system = TRUE"#,
            )
            .await?;
        Ok(())
    }
}
