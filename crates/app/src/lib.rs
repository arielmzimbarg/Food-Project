//! The user-facing application. Placeholder: nothing is built here yet.

/// Name of this crate, used by the placeholder test.
pub const CRATE_NAME: &str = "food-app";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_crate_builds() {
        assert_eq!(CRATE_NAME, "food-app");
    }
}
