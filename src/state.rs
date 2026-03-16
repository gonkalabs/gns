use cosmwasm_schema::cw_serde;
use cosmwasm_std::{Addr, Uint128};
use cw_storage_plus::{Item, Map};

#[cw_serde]
pub struct Config {
    pub admin: Addr,
    /// Native denom used for registration fees and marketplace sales (e.g. "ngonka")
    pub denom: String,
    /// Flat fee to register any name (in `denom`). 0 = free.
    pub registration_fee: Uint128,
    /// Grace period in seconds after expiry before name can be re-registered
    pub grace_period: u64,
    /// Whether new registrations are accepted
    pub registration_open: bool,
}

#[cw_serde]
pub struct NameRecord {
    /// The gonka1... address this name resolves to
    pub address: Addr,
    /// Who owns this name (can transfer/renew/sell)
    pub owner: Addr,
    /// Unix timestamp (seconds) when registration expires (0 = never expires)
    pub expires_at: u64,
    /// If listed for sale, the asking price in `denom`
    pub sale_price: Option<Uint128>,
}

pub const CONFIG: Item<Config> = Item::new("config");

/// name (without suffix) -> NameRecord
pub const NAMES: Map<&str, NameRecord> = Map::new("names");

/// gonka1... owner address -> their primary .gnk name
pub const REVERSE: Map<&str, String> = Map::new("reverse");

/// (name, key) -> value — separate map so we don't deserialize all records on every write
pub const RECORDS: Map<(&str, &str), String> = Map::new("records");
