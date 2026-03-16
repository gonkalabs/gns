use cosmwasm_std::StdError;
use thiserror::Error;

#[derive(Error, Debug, PartialEq)]
pub enum ContractError {
    #[error("{0}")]
    Std(#[from] StdError),

    #[error("Name already registered")]
    NameTaken {},

    #[error("Name not found")]
    NameNotFound {},

    #[error("Unauthorized")]
    Unauthorized {},

    #[error("Name is expired")]
    NameExpired {},

    #[error("Name is in grace period and cannot be re-registered yet")]
    InGracePeriod {},

    #[error("Insufficient funds: required {required}, sent {sent} {denom}")]
    InsufficientFunds { required: String, sent: String, denom: String },

    #[error("Wrong denom: expected {expected}, got {got}")]
    WrongDenom { expected: String, got: String },

    #[error("Invalid name: 3-63 lowercase alphanumeric chars or hyphens, no leading/trailing hyphen")]
    InvalidName {},

    #[error("Invalid record: key must be 1-64 chars, value must be <=256 chars")]
    InvalidRecord {},

    #[error("Maximum of {max} text records per name")]
    TooManyRecords { max: usize },

    #[error("Name is not listed for sale")]
    NotForSale {},

    #[error("Cannot buy your own name")]
    CannotBuyOwnName {},

    #[error("Registration is currently closed")]
    RegistrationClosed {},

    #[error("Do not send funds for this operation")]
    NoFundsExpected {},

    #[error("Price must be greater than zero")]
    InvalidPrice {},

    #[error("Arithmetic overflow")]
    Overflow {},
}
