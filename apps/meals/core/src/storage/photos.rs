//! Photos of dishes: how this app names them in the data repository. The rest is in `recipes::photos`.

pub use recipes::photos::*;

pub const PHOTOS: PhotoFormat = PhotoFormat {
    name: "meal-plan-photo",
    public_name: "meal-plan-public-photo",
    space_field: "householdId",
    space_label: "Haushalt",
};
