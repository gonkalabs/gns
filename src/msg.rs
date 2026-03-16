use cosmwasm_schema::{cw_serde, QueryResponses};
use cosmwasm_std::Uint128;
use crate::state::{Config, NameRecord};

#[cw_serde]
pub struct InstantiateMsg {
    /// Admin address; defaults to sender if omitted
    pub admin: Option<String>,
    /// Base denom for fees, e.g. "ngonka"
    pub denom: String,
    /// Flat fee to register any name (in `denom`). Defaults to 1_000_000_000 ngonka (1 GNK).
    pub registration_fee: Option<Uint128>,
    /// Grace period in seconds after expiry (default: 30 days)
    pub grace_period: Option<u64>,
}

#[cw_serde]
pub enum ExecuteMsg {
    /// Register a new <name>.gnk for free (only gas). Resolves to `address`.
    /// Anyone can register any available name.
    Register {
        name: String,
        /// Address this name resolves to (defaults to sender if omitted)
        address: Option<String>,
    },

    /// Change the resolved address for a name you own
    SetAddress {
        name: String,
        address: String,
    },

    /// Set a text record (e.g. key="twitter", value="@mike")
    SetRecord {
        name: String,
        key: String,
        value: String,
    },

    /// Remove a text record
    DeleteRecord {
        name: String,
        key: String,
    },

    /// Transfer name ownership to another address (free, no marketplace)
    Transfer {
        name: String,
        new_owner: String,
    },

    /// Set this name as your primary reverse-lookup
    SetPrimary {
        name: String,
    },

    /// List your name for sale at a given price in `denom`
    ListForSale {
        name: String,
        price: Uint128,
    },

    /// Remove your name from sale
    DelistFromSale {
        name: String,
    },

    /// Buy a name that is listed for sale. Send exact `sale_price` in `denom`.
    /// Overpayment is refunded. Seller receives the sale price.
    Buy {
        name: String,
    },

    /// Admin: update config
    UpdateConfig {
        admin: Option<String>,
        registration_fee: Option<Uint128>,
        grace_period: Option<u64>,
        registration_open: Option<bool>,
    },
}

#[cw_serde]
#[derive(QueryResponses)]
pub enum QueryMsg {
    /// Resolve a name to its record
    #[returns(ResolveResponse)]
    Resolve { name: String },

    /// Reverse lookup: owner address -> primary name
    #[returns(ReverseResponse)]
    ReverseLookup { address: String },

    /// Check if a name is available (not registered, or past grace period)
    #[returns(AvailabilityResponse)]
    IsAvailable { name: String },

    /// Get a single text record
    #[returns(RecordResponse)]
    GetRecord { name: String, key: String },

    /// List all names listed for sale (paginated)
    #[returns(MarketplaceResponse)]
    Marketplace {
        start_after: Option<String>,
        limit: Option<u32>,
    },

    /// Get contract config
    #[returns(Config)]
    Config {},
}

#[cw_serde]
pub struct ResolveResponse {
    /// The full name with suffix, e.g. "mike.gnk"
    pub full_name: String,
    pub record: NameRecord,
}

#[cw_serde]
pub struct ReverseResponse {
    /// e.g. "mike.gnk", or None if no primary set
    pub name: Option<String>,
}

#[cw_serde]
pub struct AvailabilityResponse {
    pub available: bool,
    pub expires_at: Option<u64>,
    pub in_grace_period: bool,
}

#[cw_serde]
pub struct RecordResponse {
    pub value: Option<String>,
}

#[cw_serde]
pub struct MarketplaceListing {
    pub name: String,
    pub full_name: String,
    pub owner: String,
    pub price: Uint128,
    pub address: String,
}

#[cw_serde]
pub struct MarketplaceResponse {
    pub listings: Vec<MarketplaceListing>,
}
