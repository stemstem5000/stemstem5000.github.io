//! Combines two people's changes to the same list (three-way merge). `base` is
//! the state both started from. Items, articles and departments are merged one
//! by one and field by field; if both changed the same field, `mine` wins.

use spaces_core::merge::{merge_keyed, pick_fields};

use crate::catalog::article_key;
use crate::model::{ShoppingList, Taken};

pub fn merge_lists(base: &ShoppingList, mine: &ShoppingList, theirs: &ShoppingList) -> ShoppingList {
    ShoppingList {
        items: merge_keyed(&base.items, &mine.items, &theirs.items, |i| i.id.clone(), pick_fields),
        articles: merge_keyed(&base.articles, &mine.articles, &theirs.articles, |a| article_key(&a.name), pick_fields),
        departments: merge_keyed(
            &base.departments,
            &mine.departments,
            &theirs.departments,
            |d| d.id.clone(),
            pick_fields,
        ),
        shops: merge_keyed(&base.shops, &mine.shops, &theirs.shops, |s| s.id.clone(), pick_fields),
        taken: merge_keyed(&base.taken, &mine.taken, &theirs.taken, Taken::clone, pick_fields),
    }
}
