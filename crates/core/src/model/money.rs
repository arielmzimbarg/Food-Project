//! Money.

/// An amount of money in integer centavos (1/100 of the currency unit).
/// R$ 12,99 is `Centavos(1299)`. Never a float.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Centavos(pub i64);
