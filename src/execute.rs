use cosmwasm_std::{BankMsg, Coin, CosmosMsg, DepsMut, Env, MessageInfo, Response, Uint128};

use crate::error::ContractError;
use crate::state::{NameRecord, CONFIG, NAMES, RECORDS, REVERSE};

pub const DEFAULT_GRACE_PERIOD: u64 = 30 * 24 * 60 * 60; // 30 days
// Names never expire — 0 means no expiry
pub const NO_EXPIRY: u64 = u64::MAX;

const MAX_RECORDS: usize = 20;
const MAX_KEY_LEN: usize = 64;
const MAX_VALUE_LEN: usize = 256;

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Validates a name segment (without the .gnk suffix).
/// Rules: 3-63 chars, lowercase alphanumeric + hyphens, no leading/trailing hyphen.
pub fn validate_name(name: &str) -> Result<(), ContractError> {
    // Check charset first (guarantees ASCII, so byte-len == char-len)
    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(ContractError::InvalidName {});
    }
    let n = name.len();
    if n < 3 || n > 63 {
        return Err(ContractError::InvalidName {});
    }
    if name.starts_with('-') || name.ends_with('-') {
        return Err(ContractError::InvalidName {});
    }
    Ok(())
}

/// Strips the ".gnk" suffix if the user typed the full name, otherwise uses it as-is.
pub fn normalize_name(input: &str) -> &str {
    input.strip_suffix(".gnk").unwrap_or(input)
}

/// Returns true if the name is past the grace period and can be re-registered.
pub fn is_claimable_pub(record: &NameRecord, now: u64, grace_period: u64) -> bool {
    if record.expires_at == NO_EXPIRY {
        return false; // never expires
    }
    now >= record.expires_at.saturating_add(grace_period)
}

/// Builds a bank send message, returns None if amount is zero.
fn bank_send(to: &str, amount: Uint128, denom: &str) -> Option<CosmosMsg> {
    if amount.is_zero() {
        return None;
    }
    Some(CosmosMsg::Bank(BankMsg::Send {
        to_address: to.to_string(),
        amount: vec![Coin { denom: denom.to_string(), amount }],
    }))
}

// ── Execute handlers ──────────────────────────────────────────────────────────

/// Register a new <name>.gnk.
/// Requires exactly `config.registration_fee` in `config.denom`.
/// Any overpayment is refunded. Fee is forwarded to admin.
pub fn register(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    address: Option<String>,
) -> Result<Response, ContractError> {
    let name = normalize_name(&name).to_string();
    validate_name(&name)?;

    let config = CONFIG.load(deps.storage)?;
    if !config.registration_open {
        return Err(ContractError::RegistrationClosed {});
    }

    // ── Payment validation ──────────────────────────────────────────────────
    // Reject any foreign denoms
    for coin in &info.funds {
        if coin.denom != config.denom {
            return Err(ContractError::WrongDenom {
                expected: config.denom.clone(),
                got: coin.denom.clone(),
            });
        }
    }

    let sent = info
        .funds
        .iter()
        .find(|c| c.denom == config.denom)
        .map(|c| c.amount)
        .unwrap_or(Uint128::zero());

    if sent < config.registration_fee {
        return Err(ContractError::InsufficientFunds {
            required: config.registration_fee.to_string(),
            sent: sent.to_string(),
            denom: config.denom.clone(),
        });
    }

    let overpayment = sent - config.registration_fee;

    // ── Availability check ──────────────────────────────────────────────────
    if let Some(existing) = NAMES.may_load(deps.storage, &name)? {
        if existing.expires_at == NO_EXPIRY || existing.expires_at > env.block.time.seconds() {
            return Err(ContractError::NameTaken {});
        }
        if !is_claimable_pub(&existing, env.block.time.seconds(), config.grace_period) {
            return Err(ContractError::InGracePeriod {});
        }
        REVERSE.remove(deps.storage, existing.owner.as_str());
    }

    let resolved = match address {
        Some(a) => deps.api.addr_validate(&a)?,
        None => info.sender.clone(),
    };

    let record = NameRecord {
        address: resolved.clone(),
        owner: info.sender.clone(),
        expires_at: NO_EXPIRY,
        sale_price: None,
    };

    NAMES.save(deps.storage, &name, &record)?;

    // Auto-set as primary reverse if sender has none
    if REVERSE.may_load(deps.storage, info.sender.as_str())?.is_none() {
        REVERSE.save(deps.storage, info.sender.as_str(), &name)?;
    }

    let mut resp = Response::new()
        .add_attribute("action", "register")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("address", resolved)
        .add_attribute("owner", &info.sender)
        .add_attribute("fee", config.registration_fee);

    // Forward fee to admin
    if let Some(msg) = bank_send(config.admin.as_str(), config.registration_fee, &config.denom) {
        resp = resp.add_message(msg);
    }
    // Refund overpayment to sender
    if let Some(msg) = bank_send(info.sender.as_str(), overpayment, &config.denom) {
        resp = resp.add_message(msg).add_attribute("refund", overpayment);
    }

    Ok(resp)
}

pub fn set_address(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    address: String,
) -> Result<Response, ContractError> {
    let name = normalize_name(&name).to_string();
    let mut record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    if record.owner != info.sender {
        return Err(ContractError::Unauthorized {});
    }
    if record.expires_at != NO_EXPIRY && record.expires_at <= env.block.time.seconds() {
        return Err(ContractError::NameExpired {});
    }

    // Clean reverse for old address if it was pointing to this name
    if REVERSE.may_load(deps.storage, record.address.as_str())?.as_deref() == Some(name.as_str()) {
        REVERSE.remove(deps.storage, record.address.as_str());
    }

    record.address = deps.api.addr_validate(&address)?;
    NAMES.save(deps.storage, &name, &record)?;

    Ok(Response::new()
        .add_attribute("action", "set_address")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("address", record.address))
}

pub fn set_record(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    key: String,
    value: String,
) -> Result<Response, ContractError> {
    if key.is_empty() || key.len() > MAX_KEY_LEN {
        return Err(ContractError::InvalidRecord {});
    }
    if value.len() > MAX_VALUE_LEN {
        return Err(ContractError::InvalidRecord {});
    }

    let name = normalize_name(&name).to_string();
    let record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    if record.owner != info.sender {
        return Err(ContractError::Unauthorized {});
    }
    if record.expires_at != NO_EXPIRY && record.expires_at <= env.block.time.seconds() {
        return Err(ContractError::NameExpired {});
    }

    let exists = RECORDS.may_load(deps.storage, (&name, &key))?.is_some();
    if !exists {
        let count = RECORDS
            .prefix(&name as &str)
            .keys(deps.storage, None, None, cosmwasm_std::Order::Ascending)
            .count();
        if count >= MAX_RECORDS {
            return Err(ContractError::TooManyRecords { max: MAX_RECORDS });
        }
    }

    RECORDS.save(deps.storage, (&name, &key), &value)?;

    Ok(Response::new()
        .add_attribute("action", "set_record")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("key", key))
}

pub fn delete_record(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    key: String,
) -> Result<Response, ContractError> {
    let name = normalize_name(&name).to_string();
    let record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    if record.owner != info.sender {
        return Err(ContractError::Unauthorized {});
    }
    if record.expires_at != NO_EXPIRY && record.expires_at <= env.block.time.seconds() {
        return Err(ContractError::NameExpired {});
    }

    RECORDS.remove(deps.storage, (&name, &key));

    Ok(Response::new()
        .add_attribute("action", "delete_record")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("key", key))
}

/// Free transfer (gifting a name) — bypasses the marketplace.
pub fn transfer(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    new_owner: String,
) -> Result<Response, ContractError> {
    if !info.funds.is_empty() {
        return Err(ContractError::NoFundsExpected {});
    }

    let name = normalize_name(&name).to_string();
    let mut record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    if record.owner != info.sender {
        return Err(ContractError::Unauthorized {});
    }
    if record.expires_at != NO_EXPIRY && record.expires_at <= env.block.time.seconds() {
        return Err(ContractError::NameExpired {});
    }

    let new_owner_addr = deps.api.addr_validate(&new_owner)?;

    // Remove primary reverse for old owner if pointing to this name
    if REVERSE.may_load(deps.storage, info.sender.as_str())?.as_deref() == Some(name.as_str()) {
        REVERSE.remove(deps.storage, info.sender.as_str());
    }

    record.owner = new_owner_addr.clone();
    record.sale_price = None; // delist on transfer
    NAMES.save(deps.storage, &name, &record)?;

    Ok(Response::new()
        .add_attribute("action", "transfer")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("from", &info.sender)
        .add_attribute("to", new_owner_addr))
}

pub fn set_primary(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
) -> Result<Response, ContractError> {
    let name = normalize_name(&name).to_string();
    let record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    if record.owner != info.sender {
        return Err(ContractError::Unauthorized {});
    }
    if record.expires_at != NO_EXPIRY && record.expires_at <= env.block.time.seconds() {
        return Err(ContractError::NameExpired {});
    }

    REVERSE.save(deps.storage, info.sender.as_str(), &name)?;

    Ok(Response::new()
        .add_attribute("action", "set_primary")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("owner", &info.sender))
}

/// List a name for sale at `price` in the contract denom.
pub fn list_for_sale(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    name: String,
    price: Uint128,
) -> Result<Response, ContractError> {
    if !info.funds.is_empty() {
        return Err(ContractError::NoFundsExpected {});
    }
    if price.is_zero() {
        return Err(ContractError::InvalidPrice {});
    }

    let name = normalize_name(&name).to_string();
    let mut record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    if record.owner != info.sender {
        return Err(ContractError::Unauthorized {});
    }
    if record.expires_at != NO_EXPIRY && record.expires_at <= env.block.time.seconds() {
        return Err(ContractError::NameExpired {});
    }

    record.sale_price = Some(price);
    NAMES.save(deps.storage, &name, &record)?;

    Ok(Response::new()
        .add_attribute("action", "list_for_sale")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("price", price))
}

/// Remove a name from the marketplace.
pub fn delist_from_sale(
    deps: DepsMut,
    _env: Env,
    info: MessageInfo,
    name: String,
) -> Result<Response, ContractError> {
    if !info.funds.is_empty() {
        return Err(ContractError::NoFundsExpected {});
    }

    let name = normalize_name(&name).to_string();
    let mut record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    if record.owner != info.sender {
        return Err(ContractError::Unauthorized {});
    }

    record.sale_price = None;
    NAMES.save(deps.storage, &name, &record)?;

    Ok(Response::new()
        .add_attribute("action", "delist_from_sale")
        .add_attribute("name", format!("{}.gnk", name)))
}

/// Buy a name listed for sale. Buyer sends the exact asking price; overpayment refunded.
/// Seller receives full sale price — no protocol fee for now.
pub fn buy(
    deps: DepsMut,
    _env: Env,
    info: MessageInfo,
    name: String,
) -> Result<Response, ContractError> {
    let name = normalize_name(&name).to_string();
    let mut record = NAMES
        .load(deps.storage, &name)
        .map_err(|_| ContractError::NameNotFound {})?;

    let price = record.sale_price.ok_or(ContractError::NotForSale {})?;

    if record.owner == info.sender {
        return Err(ContractError::CannotBuyOwnName {});
    }

    let config = CONFIG.load(deps.storage)?;

    // Reject foreign denoms
    for coin in &info.funds {
        if coin.denom != config.denom {
            return Err(ContractError::WrongDenom {
                expected: config.denom.clone(),
                got: coin.denom.clone(),
            });
        }
    }

    let sent = info
        .funds
        .iter()
        .find(|c| c.denom == config.denom)
        .map(|c| c.amount)
        .unwrap_or(Uint128::zero());

    if sent < price {
        return Err(ContractError::InsufficientFunds {
            required: price.to_string(),
            sent: sent.to_string(),
            denom: config.denom.clone(),
        });
    }

    let overpayment = sent - price;
    let seller = record.owner.clone();

    // Remove old owner's primary reverse if it pointed to this name
    if REVERSE.may_load(deps.storage, seller.as_str())?.as_deref() == Some(name.as_str()) {
        REVERSE.remove(deps.storage, seller.as_str());
    }

    record.owner = info.sender.clone();
    record.sale_price = None;
    NAMES.save(deps.storage, &name, &record)?;

    // Auto-set as primary for buyer if they have none
    if REVERSE.may_load(deps.storage, info.sender.as_str())?.is_none() {
        REVERSE.save(deps.storage, info.sender.as_str(), &name)?;
    }

    let mut resp = Response::new()
        .add_attribute("action", "buy")
        .add_attribute("name", format!("{}.gnk", name))
        .add_attribute("buyer", &info.sender)
        .add_attribute("seller", &seller)
        .add_attribute("price", price);

    // Pay seller
    if let Some(msg) = bank_send(seller.as_str(), price, &config.denom) {
        resp = resp.add_message(msg);
    }
    // Refund overpayment
    if let Some(msg) = bank_send(info.sender.as_str(), overpayment, &config.denom) {
        resp = resp.add_message(msg).add_attribute("refund", overpayment);
    }

    Ok(resp)
}

pub fn update_config(
    deps: DepsMut,
    info: MessageInfo,
    admin: Option<String>,
    registration_fee: Option<Uint128>,
    grace_period: Option<u64>,
    registration_open: Option<bool>,
) -> Result<Response, ContractError> {
    let mut config = CONFIG.load(deps.storage)?;

    if config.admin != info.sender {
        return Err(ContractError::Unauthorized {});
    }

    if let Some(a) = admin {
        config.admin = deps.api.addr_validate(&a)?;
    }
    if let Some(f) = registration_fee {
        config.registration_fee = f;
    }
    if let Some(g) = grace_period {
        config.grace_period = g;
    }
    if let Some(r) = registration_open {
        config.registration_open = r;
    }

    CONFIG.save(deps.storage, &config)?;

    Ok(Response::new()
        .add_attribute("action", "update_config")
        .add_attribute("registration_fee", config.registration_fee))
}
