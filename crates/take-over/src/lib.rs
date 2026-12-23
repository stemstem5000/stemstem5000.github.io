//! Putting the ingredients of dishes and recipes on the shopping list. Einkaufen
//! does it with its open list, Kochen and Backen write to the list online
//! ([`send::ToListButton`]): so nobody has to change the app for it.

pub mod check;
pub mod parts;
pub mod send;
pub mod sources;
