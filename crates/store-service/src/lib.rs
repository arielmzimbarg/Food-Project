//! The store service (made-up markets, products, prices). Placeholder:
//! nothing is built here yet.

/// Name of this crate, used by the placeholder test.
pub const CRATE_NAME: &str = "food-store-service";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_crate_builds() {
        assert_eq!(CRATE_NAME, "food-store-service");
    }
}
