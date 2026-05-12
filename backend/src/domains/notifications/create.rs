/// Helper functions for creating notifications from other domains.
/// Import and call these after key events (appointment created, stock low, etc.)

use sqlx::PgPool;
use uuid::Uuid;

/// Create a notification. user_id = None means broadcast to all users.
pub async fn create_notification(
    pool: &PgPool,
    user_id: Option<Uuid>,
    notification_type: &str,
    title: &str,
    body: &str,
    color: &str,
    is_urgent: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query_unchecked!(
        r#"INSERT INTO notifications (id, user_id, type, title, body, color, is_urgent)
           VALUES (gen_random_uuid(), $1, $2::notification_type, $3, $4, $5, $6)"#,
        user_id,
        notification_type,
        title,
        body,
        color,
        is_urgent,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Appointment created — notify the assigned dentist.
pub async fn notify_appointment_created(
    pool: &PgPool,
    dentist_id: Uuid,
    patient_name: &str,
    date: &str,
    time: &str,
) -> Result<(), sqlx::Error> {
    create_notification(
        pool,
        Some(dentist_id),
        "appointment_reminder",
        "New appointment booked",
        &format!("{} – {} at {}", patient_name, date, time),
        "blue",
        false,
    )
    .await
}

/// Stock hit minimum — broadcast to all staff.
pub async fn notify_low_stock(
    pool: &PgPool,
    item_name: &str,
    stock_quantity: i32,
    unit: &str,
) -> Result<(), sqlx::Error> {
    create_notification(
        pool,
        None, // broadcast
        "low_stock",
        "Low inventory alert",
        &format!("{} – {} {} remaining", item_name, stock_quantity, unit),
        "yellow",
        false,
    )
    .await
}
