use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct GroupMember {
    // TODO: Fields are used in infrastructure layer mapping (sea_group_member_repository.rs)
    #[allow(dead_code)]
    pub id: Uuid,
    #[allow(dead_code)]
    pub group_id: Uuid,
    #[allow(dead_code)]
    pub pair_id: Uuid,
}
