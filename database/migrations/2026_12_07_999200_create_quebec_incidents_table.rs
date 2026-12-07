use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("quebec_incidents", |table| {
            table.id();
            table.string("title");
            // The register (Regulation respecting confidentiality incidents, s. 6).
            table.text("description").nullable();
            table.text("circumstances").nullable();
            table.timestamp("occurred_at").nullable();
            table.timestamp("discovered_at");
            table.json("data_categories").nullable();
            table.big_integer("affected_persons").nullable();
            // Risk of serious injury (s. 3.7). Null while under assessment.
            table.string("risk").length(12).nullable();
            table.text("sensitivity").nullable();
            table.text("consequences").nullable();
            table.text("likelihood").nullable();
            table.text("measures").nullable();
            table.timestamp("notice_due_at").nullable().index();
            table.timestamp("cai_notified_at").nullable();
            table.string("cai_reference").nullable();
            table.timestamp("persons_notified_at").nullable();
            table.text("persons_notice_delay_reason").nullable();
            table.timestamp("public_notice_at").nullable();
            table.text("public_notice_reason").nullable();
            table.timestamp("closed_at").nullable();
            table.timestamp("keep_until").index();
            table.timestamp("created_at");
            table.timestamp("updated_at");
        })
        .await
}
