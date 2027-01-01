use radishaxiom_ir::surface::composition::{FromField, Mapping};

pub const TALLY_ID: &str =
    "sha256:ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283";
pub const FIELDS: Mapping<'_> = &[
    ("bucket", FromField::Same("bucket")),
    ("calls", FromField::Same("calls")),
    ("first", FromField::Constant("1")),
    ("minimum", FromField::Constant("2")),
    ("normal", FromField::Same("normal")),
];
