use cosmwasm_std::{to_json_binary, Binary, Deps, Env, Order, StdResult};
use cw_storage_plus::Bound;

use crate::execute::{is_claimable_pub, normalize_name, NO_EXPIRY};
use crate::msg::{
    AvailabilityResponse, MarketplaceListing, MarketplaceResponse, RecordResponse,
    ResolveResponse, ReverseResponse,
};
use crate::state::{CONFIG, NAMES, RECORDS, REVERSE};

const MAX_LIMIT: u32 = 50;
const DEFAULT_LIMIT: u32 = 20;

pub fn resolve(deps: Deps, env: Env, name: String) -> StdResult<Binary> {
    let name = normalize_name(&name).to_string();
    let record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| cosmwasm_std::StdError::not_found("name"))?;

    let now = env.block.time.seconds();
    if record.expires_at != NO_EXPIRY && record.expires_at <= now {
        return Err(cosmwasm_std::StdError::generic_err("name is expired"));
    }

    to_json_binary(&ResolveResponse {
        full_name: format!("{}.gnk", name),
        record,
    })
}

pub fn reverse_lookup(deps: Deps, address: String) -> StdResult<Binary> {
    let name = REVERSE.may_load(deps.storage, &address)?;
    to_json_binary(&ReverseResponse {
        name: name.map(|n| format!("{}.gnk", n)),
    })
}

pub fn is_available(deps: Deps, env: Env, name: String) -> StdResult<Binary> {
    let name = normalize_name(&name).to_string();
    let config = CONFIG.load(deps.storage)?;
    let now = env.block.time.seconds();

    match NAMES.may_load(deps.storage, &name)? {
        None => to_json_binary(&AvailabilityResponse {
            available: true,
            expires_at: None,
            in_grace_period: false,
        }),
        Some(record) if record.expires_at == NO_EXPIRY || record.expires_at > now => {
            to_json_binary(&AvailabilityResponse {
                available: false,
                expires_at: if record.expires_at == NO_EXPIRY { None } else { Some(record.expires_at) },
                in_grace_period: false,
            })
        }
        Some(record) => {
            let claimable = is_claimable_pub(&record, now, config.grace_period);
            to_json_binary(&AvailabilityResponse {
                available: claimable,
                expires_at: Some(record.expires_at),
                in_grace_period: !claimable,
            })
        }
    }
}

pub fn get_record(deps: Deps, name: String, key: String) -> StdResult<Binary> {
    let name = normalize_name(&name).to_string();
    let value = RECORDS.may_load(deps.storage, (&name, &key))?;
    to_json_binary(&RecordResponse { value })
}

pub fn marketplace(
    deps: Deps,
    start_after: Option<String>,
    limit: Option<u32>,
) -> StdResult<Binary> {
    let limit = limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT) as usize;
    let start = start_after
        .as_deref()
        .map(|s| normalize_name(s).to_string());
    let start_bound = start.as_deref().map(Bound::exclusive);

    let listings: Vec<MarketplaceListing> = NAMES
        .range(deps.storage, start_bound, None, Order::Ascending)
        .filter_map(|item| {
            let (name, record) = item.ok()?;
            let price = record.sale_price?;
            Some(MarketplaceListing {
                name: name.clone(),
                full_name: format!("{}.gnk", name),
                owner: record.owner.to_string(),
                price,
                address: record.address.to_string(),
            })
        })
        .take(limit)
        .collect();

    to_json_binary(&MarketplaceResponse { listings })
}

pub fn config(deps: Deps) -> StdResult<Binary> {
    to_json_binary(&CONFIG.load(deps.storage)?)
}
