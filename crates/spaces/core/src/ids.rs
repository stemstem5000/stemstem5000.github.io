//! Ids of new entries in the documents.

/// A new random id, e.g. `recipe-3f9c2a71b04e8d56`. Counted ids would be given out
/// again after an entry is deleted; if someone still edits the deleted one on another
/// device, merging would take the two for the same entry.
pub fn new_id(prefix: &str) -> String {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).expect("random numbers");
    format!("{prefix}-{}", crate::encoding::hex(&bytes))
}

#[cfg(test)]
mod tests {
    #[test]
    fn ids_keep_the_prefix_and_never_repeat() {
        let ids: std::collections::HashSet<String> = (0..1000).map(|_| super::new_id("recipe")).collect();
        assert_eq!(ids.len(), 1000);
        assert!(ids.iter().all(|id| id.starts_with("recipe-") && id.len() == 23));
    }
}
