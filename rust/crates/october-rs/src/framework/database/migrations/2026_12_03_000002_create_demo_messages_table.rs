use laravel::db::AnyTransaction;

/// Messages stored by the contact form handler (F08).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("demo_messages", |table| {
            table.id();
            table.string("name").length(100);
            table.string("email").length(254);
            table.string("message").length(2000);
            table.timestamp("created_at").use_current();
        })
        .await
}
