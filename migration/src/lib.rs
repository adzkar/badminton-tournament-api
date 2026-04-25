pub use sea_orm_migration::prelude::*;

mod m20260424_031215_create_roles_table;
mod m20260424_031314_create_users_table;
mod m20260424_031334_create_user_roles_table;
mod m20260425_095819_create_tournaments_table;
mod m20260425_115216_add_test_users;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260424_031215_create_roles_table::Migration),
            Box::new(m20260424_031314_create_users_table::Migration),
            Box::new(m20260424_031334_create_user_roles_table::Migration),
            Box::new(m20260425_095819_create_tournaments_table::Migration),
            Box::new(m20260425_115216_add_test_users::Migration),
        ]
    }
}
