use cosmwasm_std::{entry_point, Binary, Deps, DepsMut, Empty, Env, MessageInfo, Response, StdResult, Uint128};
use cw2::set_contract_version;

use crate::error::ContractError;
use crate::execute;
use crate::execute::DEFAULT_GRACE_PERIOD;
use crate::msg::{ExecuteMsg, InstantiateMsg, QueryMsg};
use crate::query;
use crate::state::{Config, CONFIG};

const CONTRACT_NAME: &str = "gns-contract";
const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[entry_point]
pub fn instantiate(
    deps: DepsMut,
    _env: Env,
    info: MessageInfo,
    msg: InstantiateMsg,
) -> Result<Response, ContractError> {
    set_contract_version(deps.storage, CONTRACT_NAME, CONTRACT_VERSION)?;

    let admin = match msg.admin {
        Some(a) => deps.api.addr_validate(&a)?,
        None => info.sender.clone(),
    };

    // Default: 1 GNK = 1_000_000_000 ngonka
    let default_fee = Uint128::new(1_000_000_000);

    CONFIG.save(deps.storage, &Config {
        admin: admin.clone(),
        denom: msg.denom,
        registration_fee: msg.registration_fee.unwrap_or(default_fee),
        grace_period: msg.grace_period.unwrap_or(DEFAULT_GRACE_PERIOD),
        registration_open: true,
    })?;

    Ok(Response::new()
        .add_attribute("action", "instantiate")
        .add_attribute("contract", CONTRACT_NAME)
        .add_attribute("version", CONTRACT_VERSION)
        .add_attribute("admin", admin))
}

#[entry_point]
pub fn execute(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: ExecuteMsg,
) -> Result<Response, ContractError> {
    match msg {
        ExecuteMsg::Register { name, address } => {
            execute::register(deps, env, info, name, address)
        }
        ExecuteMsg::SetAddress { name, address } => {
            execute::set_address(deps, env, info, name, address)
        }
        ExecuteMsg::SetRecord { name, key, value } => {
            execute::set_record(deps, env, info, name, key, value)
        }
        ExecuteMsg::DeleteRecord { name, key } => {
            execute::delete_record(deps, env, info, name, key)
        }
        ExecuteMsg::Transfer { name, new_owner } => {
            execute::transfer(deps, env, info, name, new_owner)
        }
        ExecuteMsg::SetPrimary { name } => {
            execute::set_primary(deps, env, info, name)
        }
        ExecuteMsg::ListForSale { name, price } => {
            execute::list_for_sale(deps, env, info, name, price)
        }
        ExecuteMsg::DelistFromSale { name } => {
            execute::delist_from_sale(deps, env, info, name)
        }
        ExecuteMsg::Buy { name } => {
            execute::buy(deps, env, info, name)
        }
        ExecuteMsg::UpdateConfig { admin, registration_fee, grace_period, registration_open } => {
            execute::update_config(deps, info, admin, registration_fee, grace_period, registration_open)
        }
    }
}

#[entry_point]
pub fn query(deps: Deps, env: Env, msg: QueryMsg) -> StdResult<Binary> {
    match msg {
        QueryMsg::Resolve { name } => query::resolve(deps, env, name),
        QueryMsg::ReverseLookup { address } => query::reverse_lookup(deps, address),
        QueryMsg::IsAvailable { name } => query::is_available(deps, env, name),
        QueryMsg::GetRecord { name, key } => query::get_record(deps, name, key),
        QueryMsg::Marketplace { start_after, limit } => query::marketplace(deps, start_after, limit),
        QueryMsg::Config {} => query::config(deps),
    }
}

#[entry_point]
pub fn migrate(deps: DepsMut, _env: Env, _msg: Empty) -> Result<Response, ContractError> {
    let ver = cw2::get_contract_version(deps.storage)?;
    if ver.contract != CONTRACT_NAME {
        return Err(ContractError::Std(cosmwasm_std::StdError::generic_err(
            "Cannot migrate: different contract",
        )));
    }
    set_contract_version(deps.storage, CONTRACT_NAME, CONTRACT_VERSION)?;
    Ok(Response::new()
        .add_attribute("action", "migrate")
        .add_attribute("from_version", ver.version)
        .add_attribute("to_version", CONTRACT_VERSION))
}
