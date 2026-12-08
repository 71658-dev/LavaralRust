use laravel::model::{create, model, row};
use laravel::time::Timestamp;

#[model]
pub struct AuditLog {
    pub id: i64,
    pub user_id: Option<i64>,
    pub action: String,
    pub subject_type: Option<String>,
    pub subject_id: Option<i64>,
    pub ip: Option<String>,
    pub detail: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AuditLog {
    /// Records a security-relevant action, such as a login, a failed login or a content change...
    pub async fn record(
        user_id: Option<i64>,
        action: &str,
        subject: Option<(&str, i64)>,
        ip: Option<String>,
        detail: Option<String>,
    ) -> laravel::Result<()> {
        let (subject_type, subject_id) = match subject {
            Some((kind, id)) => (Some(kind.to_string()), Some(id)),
            None => (None, None),
        };

        create!(AuditLog {
            user_id,
            action,
            subject_type,
            subject_id,
            ip,
            detail,
        })
        .await?;

        Ok(())
    }

    /// Records the same action on several subjects in one insert, such as a batch of uploads.
    pub async fn record_each(
        user_id: i64,
        action: &str,
        subject_type: &str,
        subject_ids: &[i64],
    ) -> laravel::Result<()> {
        if subject_ids.is_empty() {
            return Ok(());
        }

        let rows = subject_ids.iter().map(|&subject_id| {
            row!(AuditLog {
                user_id: Some(user_id),
                action,
                subject_type: Some(subject_type),
                subject_id: Some(subject_id),
                ip: None::<String>,
                detail: None::<String>,
            })
        });
        AuditLog::insert(rows).await?;

        Ok(())
    }
}
