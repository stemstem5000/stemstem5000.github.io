//! Photos of recipes: how this app names them in the data repository. The rest is in `recipes::photos`.

pub use recipes::photos::*;

pub const PHOTOS: PhotoFormat = PhotoFormat {
    name: "baking-photo",
    public_name: "baking-public-photo",
    space_field: "spaceId",
    space_label: "Rezeptbuch",
};
