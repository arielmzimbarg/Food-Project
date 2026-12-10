//! Markets, stores, products, packages and promotions. All made up.
//!
//! Types for the next steps; nothing uses them yet.

use super::city::NodeId;
use super::money::Centavos;
use super::quantity::BaseQty;

/// A market chain, for example `mercado-exemplo`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarketId(pub String);

/// One physical store of a chain.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StoreId(pub String);

/// One product as sold, for example `sal-refinado-1kg`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProductId(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Market {
    pub id: MarketId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub id: StoreId,
    pub market: MarketId,
    pub name: String,
    /// Where the store is on the city map.
    pub node: NodeId,
}

/// How much one package holds, in a base unit: 1 kg of salt is 1000 g,
/// a dozen eggs is 12 pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PackageSize {
    pub quantity: BaseQty,
}

/// A product in a market's catalog.
///
/// It deliberately has no link to an ingredient. Working out which
/// ingredient a product is, from its name and package, is the job of
/// product matching, which is a later step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: ProductId,
    /// Name as printed on the shelf label.
    pub name: String,
    pub brand: String,
    pub package: PackageSize,
}

/// A product on sale in a store, with its regular price for one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub store: StoreId,
    pub product: ProductId,
    pub price: Centavos,
    pub in_stock: bool,
}

/// The kinds of promotion a store can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromotionKind {
    /// The package costs this instead of the regular price.
    SalePrice { price: Centavos },
    /// Parts per thousand off the regular price; 150 is 15% off.
    PercentOff { permille: u16 },
    /// Take `take` packages, pay for `pay` of them ("leve 3, pague 2").
    TakeXPayY { take: u32, pay: u32 },
    /// From `min_packages` packages on, each one costs `price`.
    BulkPrice { min_packages: u32, price: Centavos },
}

/// A promotion on one product in one store, valid on a range of days.
///
/// Days are numbered from the start of the made-up calendar (day 1 is the
/// first day), so nothing depends on the real date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promotion {
    pub store: StoreId,
    pub product: ProductId,
    pub kind: PromotionKind,
    /// First day the promotion is valid, inclusive.
    pub first_day: u32,
    /// Last day the promotion is valid, inclusive.
    pub last_day: u32,
}
