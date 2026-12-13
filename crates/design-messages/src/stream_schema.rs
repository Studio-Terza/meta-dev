use store_derive::Schema;

#[derive(Schema, Clone, Copy, Debug)]
#[schema("schema.sql")]
pub struct StreamSchema;
