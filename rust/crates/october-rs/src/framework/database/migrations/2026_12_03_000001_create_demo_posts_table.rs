use laravel::db::AnyTransaction;

/// Demo posts read by the blog components (F07) and the October v4 twin plugin (F06).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("demo_posts", |table| {
            table.id();
            table.string("title").length(200);
            table.string("slug").length(200).unique();
            table.string("excerpt").length(500);
            table.text("content_html");
            table.timestamp("published_at");

            table.index(["published_at", "id"]);
        })
        .await
}
