use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Correct the ledger transaction type reference and enforce baseline ledger invariants.
///
/// The preflight blocks fail the migration with explicit remediation messages when existing
/// rows would violate the foreign key or checks. Sign enforcement follows the documented
/// legacy ledger semantics: registration fees and shuttle deposits are positive, refunds and
/// prize payouts are negative, and legacy `other` rows may use either non-zero sign.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let connection = manager.get_connection();

        connection
            .execute_unprepared(
                r#"
                DO $$
                BEGIN
                    IF EXISTS (
                        SELECT 1
                        FROM "transaction" t
                        LEFT JOIN transaction_type tt ON tt.id::integer = t.transaction_type
                        WHERE tt.id IS NULL
                    ) THEN
                        RAISE EXCEPTION 'transaction preflight failed: invalid transaction_type values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM "transaction"
                        WHERE payment_method NOT IN ('transfer', 'cash')
                    ) THEN
                        RAISE EXCEPTION 'transaction preflight failed: invalid payment_method values exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM "transaction"
                        WHERE amount = 0
                    ) THEN
                        RAISE EXCEPTION 'transaction preflight failed: zero-amount rows exist';
                    END IF;

                    IF EXISTS (
                        SELECT 1 FROM "transaction"
                        WHERE NOT (
                            (transaction_type IN (1, 2) AND amount > 0) OR
                            (transaction_type IN (3, 4) AND amount < 0) OR
                            (transaction_type = 5 AND amount <> 0)
                        )
                    ) THEN
                        RAISE EXCEPTION 'transaction preflight failed: amount signs conflict with transaction types';
                    END IF;
                END $$;
                "#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"
                ALTER TABLE "transaction"
                    ALTER COLUMN transaction_type TYPE smallint
                    USING transaction_type::smallint
                "#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"
                ALTER TABLE "transaction"
                    ADD CONSTRAINT fk_transaction_transaction_type
                    FOREIGN KEY (transaction_type)
                    REFERENCES transaction_type(id)
                    ON UPDATE NO ACTION
                    ON DELETE RESTRICT
                    NOT VALID
                "#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"ALTER TABLE "transaction" VALIDATE CONSTRAINT fk_transaction_transaction_type"#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"
                ALTER TABLE "transaction"
                    ADD CONSTRAINT ck_transaction_payment_method
                    CHECK (payment_method IN ('transfer', 'cash'))
                    NOT VALID
                "#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"ALTER TABLE "transaction" VALIDATE CONSTRAINT ck_transaction_payment_method"#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"
                ALTER TABLE "transaction"
                    ADD CONSTRAINT ck_transaction_amount_nonzero
                    CHECK (amount <> 0)
                    NOT VALID
                "#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"ALTER TABLE "transaction" VALIDATE CONSTRAINT ck_transaction_amount_nonzero"#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"
                ALTER TABLE "transaction"
                    ADD CONSTRAINT ck_transaction_type_sign
                    CHECK (
                        (transaction_type IN (1, 2) AND amount > 0) OR
                        (transaction_type IN (3, 4) AND amount < 0) OR
                        (transaction_type = 5 AND amount <> 0)
                    )
                    NOT VALID
                "#,
            )
            .await?;

        connection
            .execute_unprepared(
                r#"ALTER TABLE "transaction" VALIDATE CONSTRAINT ck_transaction_type_sign"#,
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let connection = manager.get_connection();

        for statement in [
            r#"ALTER TABLE "transaction" DROP CONSTRAINT IF EXISTS ck_transaction_type_sign"#,
            r#"ALTER TABLE "transaction" DROP CONSTRAINT IF EXISTS ck_transaction_amount_nonzero"#,
            r#"ALTER TABLE "transaction" DROP CONSTRAINT IF EXISTS ck_transaction_payment_method"#,
            r#"ALTER TABLE "transaction" DROP CONSTRAINT IF EXISTS fk_transaction_transaction_type"#,
            r#"
            ALTER TABLE "transaction"
                ALTER COLUMN transaction_type TYPE integer
                USING transaction_type::integer
            "#,
        ] {
            connection.execute_unprepared(statement).await?;
        }

        Ok(())
    }
}
