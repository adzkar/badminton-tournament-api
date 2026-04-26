use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct GroupMember {
    pub id: Uuid,
    pub group_id: Uuid,
    pub pair_id: Uuid,
}
