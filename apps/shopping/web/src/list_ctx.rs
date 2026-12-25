//! What every part of the editor shares, whichever mode the list is kept in:
//! the list being edited, and its validation.

use einkaufen_core::{ShoppingList, ValidationIssue, ValidationResult, finish_shopping};
use leptos::prelude::*;

use crate::browser::{load_setting, local_today, store_setting};

const SHOP_KEY: &str = "einkaufen-app:shop:";

#[derive(Clone, Copy)]
pub struct ListCtx {
    /// The draft of the open list; changing it is editing.
    pub list: RwSignal<ShoppingList>,
    pub validation: Memo<ValidationResult>,
    /// The shop whose order is shown. Not part of the list: the other person may be in another shop.
    shop: RwSignal<Option<String>>,
    shop_key: StoredValue<String>,
}

impl ListCtx {
    pub fn new(
        list: RwSignal<ShoppingList>,
        validation: Memo<ValidationResult>,
        // Tells the lists of this device apart.
        id: &str,
    ) -> Self {
        let shop_key = format!("{SHOP_KEY}{id}");
        let shop = load_setting(&shop_key).filter(|s| !s.is_empty());
        ListCtx { list, validation, shop: RwSignal::new(shop), shop_key: StoredValue::new(shop_key) }
    }

    /// The shop chosen on this device, if the list (still) has it.
    pub fn shop(&self) -> Option<String> {
        let list = self.list;
        self.shop.get().filter(|id| list.with(|l| l.shops.iter().any(|s| s.id == *id)))
    }

    /// The same, but only a supermarket: it has an order of the departments.
    pub fn supermarket(&self) -> Option<String> {
        let list = self.list;
        self.shop().filter(|id| list.with(|l| l.shops.iter().any(|s| s.id == *id && !s.special)))
    }

    pub fn choose_shop(&self, id: Option<String>) {
        self.shop_key.with_value(|key| store_setting(key, id.as_deref().unwrap_or_default()));
        self.shop.set(id);
    }

    /// The shopping is done today.
    pub fn finish_shopping(&self) {
        self.edit(|list| finish_shopping(list, &local_today()));
    }

    pub fn edit(&self, change: impl FnOnce(&mut ShoppingList)) {
        self.list.update(change);
    }

    pub fn issues(&self) -> Vec<ValidationIssue> {
        self.validation.with(|v| v.as_ref().err().cloned().unwrap_or_default())
    }
}

pub fn use_list() -> ListCtx {
    expect_context::<ListCtx>()
}
