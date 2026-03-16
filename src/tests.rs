#[cfg(test)]
mod tests {
    use cosmwasm_std::{
        coins,
        testing::{mock_dependencies, mock_env, MockApi},
        Uint128,
    };
    use cosmwasm_std::testing::message_info;

    use crate::contract::{execute, instantiate, query};
    use crate::msg::{
        AvailabilityResponse, ExecuteMsg, InstantiateMsg, MarketplaceResponse,
        QueryMsg, ResolveResponse, ReverseResponse,
    };

    // 1 GNK = 1_000_000_000 ngonka
    const REG_FEE: u128 = 1_000_000_000;

    fn default_init(deps: &mut cosmwasm_std::OwnedDeps<
        cosmwasm_std::MemoryStorage,
        cosmwasm_std::testing::MockApi,
        cosmwasm_std::testing::MockQuerier,
    >) -> (String, String, String) {
        let api = MockApi::default();
        let (alice, bob, admin) = (
            api.addr_make("alice").to_string(),
            api.addr_make("bob").to_string(),
            api.addr_make("admin").to_string(),
        );
        let admin_info = message_info(&api.addr_make("admin"), &[]);
        instantiate(
            deps.as_mut(),
            mock_env(),
            admin_info,
            InstantiateMsg {
                admin: None,
                denom: "ngonka".to_string(),
                registration_fee: Some(Uint128::new(REG_FEE)),
                grace_period: Some(0),
            },
        )
        .unwrap();
        (alice, bob, admin)
    }

    // ── Name validation ────────────────────────────────────────────────────────

    #[test]
    fn test_valid_names() {
        use crate::execute::validate_name;
        assert!(validate_name("mike").is_ok());
        assert!(validate_name("gonka").is_ok());
        assert!(validate_name("my-name").is_ok());
        assert!(validate_name("abc").is_ok());
        assert!(validate_name(&"a".repeat(63)).is_ok());
    }

    #[test]
    fn test_invalid_names() {
        use crate::execute::validate_name;
        assert!(validate_name("ab").is_err());
        assert!(validate_name(&"a".repeat(64)).is_err());
        assert!(validate_name("-mike").is_err());
        assert!(validate_name("mike-").is_err());
        assert!(validate_name("Mike").is_err());
        assert!(validate_name("mïke").is_err());
        assert!(validate_name("mike.gnk").is_err());
        assert!(validate_name("").is_err());
    }

    #[test]
    fn test_suffix_stripped() {
        use crate::execute::normalize_name;
        assert_eq!(normalize_name("mike.gnk"), "mike");
        assert_eq!(normalize_name("mike"), "mike");
        assert_eq!(normalize_name("mike.eth"), "mike.eth");
    }

    // ── Registration ───────────────────────────────────────────────────────────

    #[test]
    fn test_register_with_fee() {
        let mut deps = mock_dependencies();
        let (alice, _, _) = default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        let info = message_info(&alice_addr, &coins(REG_FEE, "ngonka"));
        execute(
            deps.as_mut(),
            mock_env(),
            info,
            ExecuteMsg::Register { name: "alice".to_string(), address: None },
        )
        .unwrap();

        let res: ResolveResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Resolve { name: "alice".to_string() }).unwrap(),
        ).unwrap();
        assert_eq!(res.full_name, "alice.gnk");
        assert_eq!(res.record.owner.as_str(), alice.as_str());
    }

    #[test]
    fn test_register_with_suffix() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        let info = message_info(&alice_addr, &coins(REG_FEE, "ngonka"));
        execute(
            deps.as_mut(),
            mock_env(),
            info,
            ExecuteMsg::Register { name: "alice.gnk".to_string(), address: None },
        )
        .unwrap();

        let res: ResolveResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Resolve { name: "alice.gnk".to_string() }).unwrap(),
        ).unwrap();
        assert_eq!(res.full_name, "alice.gnk");
    }

    #[test]
    fn test_register_insufficient_fee() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        let info = message_info(&alice_addr, &coins(REG_FEE - 1, "ngonka"));
        let err = execute(
            deps.as_mut(),
            mock_env(),
            info,
            ExecuteMsg::Register { name: "alice".to_string(), address: None },
        )
        .unwrap_err();

        assert!(matches!(err, crate::error::ContractError::InsufficientFunds { .. }));
    }

    #[test]
    fn test_register_no_fee_fails() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        let info = message_info(&alice_addr, &[]);
        let err = execute(
            deps.as_mut(),
            mock_env(),
            info,
            ExecuteMsg::Register { name: "alice".to_string(), address: None },
        )
        .unwrap_err();

        assert!(matches!(err, crate::error::ContractError::InsufficientFunds { .. }));
    }

    #[test]
    fn test_register_overpayment_refunded() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        // Send 2x the fee
        let info = message_info(&alice_addr, &coins(REG_FEE * 2, "ngonka"));
        let res = execute(
            deps.as_mut(),
            mock_env(),
            info,
            ExecuteMsg::Register { name: "alice".to_string(), address: None },
        )
        .unwrap();

        // Should have 2 messages: fee to admin + refund to sender
        assert_eq!(res.messages.len(), 2);
        assert!(res.attributes.iter().any(|a| a.key == "refund"));
    }

    #[test]
    fn test_register_exact_fee_no_refund() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        let info = message_info(&alice_addr, &coins(REG_FEE, "ngonka"));
        let res = execute(
            deps.as_mut(),
            mock_env(),
            info,
            ExecuteMsg::Register { name: "alice".to_string(), address: None },
        )
        .unwrap();

        // Only 1 message: fee forwarded to admin, no refund
        assert_eq!(res.messages.len(), 1);
        assert!(!res.attributes.iter().any(|a| a.key == "refund"));
    }

    #[test]
    fn test_register_wrong_denom() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        let info = message_info(&alice_addr, &coins(REG_FEE, "uatom"));
        let err = execute(
            deps.as_mut(),
            mock_env(),
            info,
            ExecuteMsg::Register { name: "alice".to_string(), address: None },
        )
        .unwrap_err();

        assert!(matches!(err, crate::error::ContractError::WrongDenom { .. }));
    }

    #[test]
    fn test_register_name_taken() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");
        let bob_addr = MockApi::default().addr_make("bob");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "gonka".to_string(), address: None }).unwrap();

        let err = execute(deps.as_mut(), mock_env(), message_info(&bob_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "gonka".to_string(), address: None }).unwrap_err();

        assert_eq!(err, crate::error::ContractError::NameTaken {});
    }

    #[test]
    fn test_register_custom_address() {
        let mut deps = mock_dependencies();
        let (alice, bob, _) = default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: Some(bob.clone()) }).unwrap();

        let res: ResolveResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Resolve { name: "alice".to_string() }).unwrap(),
        ).unwrap();
        assert_eq!(res.record.address.as_str(), bob.as_str());
        assert_eq!(res.record.owner.as_str(), alice.as_str());
    }

    // ── Reverse lookup ─────────────────────────────────────────────────────────

    #[test]
    fn test_reverse_auto_set() {
        let mut deps = mock_dependencies();
        let (alice, _, _) = default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();

        let res: ReverseResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::ReverseLookup { address: alice.clone() }).unwrap(),
        ).unwrap();
        assert_eq!(res.name, Some("alice.gnk".to_string()));
    }

    #[test]
    fn test_reverse_second_name_doesnt_overwrite() {
        let mut deps = mock_dependencies();
        let (alice, _, _) = default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();
        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "ali".to_string(), address: None }).unwrap();

        let res: ReverseResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::ReverseLookup { address: alice }).unwrap(),
        ).unwrap();
        assert_eq!(res.name, Some("alice.gnk".to_string()));
    }

    // ── Availability ───────────────────────────────────────────────────────────

    #[test]
    fn test_available_unregistered() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);

        let res: AvailabilityResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::IsAvailable { name: "free".to_string() }).unwrap(),
        ).unwrap();
        assert!(res.available);
        assert!(!res.in_grace_period);
    }

    #[test]
    fn test_not_available_registered() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "taken".to_string(), address: None }).unwrap();

        let res: AvailabilityResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::IsAvailable { name: "taken".to_string() }).unwrap(),
        ).unwrap();
        assert!(!res.available);
    }

    // ── Transfer ───────────────────────────────────────────────────────────────

    #[test]
    fn test_transfer() {
        let mut deps = mock_dependencies();
        let (_, bob, _) = default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();
        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &[]),
            ExecuteMsg::Transfer { name: "alice".to_string(), new_owner: bob.clone() }).unwrap();

        let res: ResolveResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Resolve { name: "alice".to_string() }).unwrap(),
        ).unwrap();
        assert_eq!(res.record.owner.as_str(), bob.as_str());
        assert!(res.record.sale_price.is_none());
    }

    #[test]
    fn test_transfer_unauthorized() {
        let mut deps = mock_dependencies();
        let (_, bob, _) = default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");
        let bob_addr = MockApi::default().addr_make("bob");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();

        let err = execute(deps.as_mut(), mock_env(), message_info(&bob_addr, &[]),
            ExecuteMsg::Transfer { name: "alice".to_string(), new_owner: bob }).unwrap_err();

        assert_eq!(err, crate::error::ContractError::Unauthorized {});
    }

    // ── Marketplace ────────────────────────────────────────────────────────────

    #[test]
    fn test_list_and_buy() {
        let mut deps = mock_dependencies();
        let (alice, bob, _) = default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");
        let bob_addr = MockApi::default().addr_make("bob");
        let sale_price = Uint128::new(5_000_000_000);

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();
        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &[]),
            ExecuteMsg::ListForSale { name: "alice".to_string(), price: sale_price }).unwrap();

        let market: MarketplaceResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Marketplace { start_after: None, limit: None }).unwrap(),
        ).unwrap();
        assert_eq!(market.listings.len(), 1);
        assert_eq!(market.listings[0].full_name, "alice.gnk");
        assert_eq!(market.listings[0].price, sale_price);

        execute(deps.as_mut(), mock_env(),
            message_info(&bob_addr, &coins(5_000_000_000, "ngonka")),
            ExecuteMsg::Buy { name: "alice".to_string() }).unwrap();

        let res: ResolveResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Resolve { name: "alice".to_string() }).unwrap(),
        ).unwrap();
        assert_eq!(res.record.owner.as_str(), bob.as_str());
        assert!(res.record.sale_price.is_none());

        let market: MarketplaceResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Marketplace { start_after: None, limit: None }).unwrap(),
        ).unwrap();
        assert!(market.listings.is_empty());
    }

    #[test]
    fn test_buy_own_name_fails() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();
        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &[]),
            ExecuteMsg::ListForSale { name: "alice".to_string(), price: Uint128::new(1000) }).unwrap();

        let err = execute(deps.as_mut(), mock_env(),
            message_info(&alice_addr, &coins(1000, "ngonka")),
            ExecuteMsg::Buy { name: "alice".to_string() }).unwrap_err();

        assert_eq!(err, crate::error::ContractError::CannotBuyOwnName {});
    }

    #[test]
    fn test_buy_not_listed_fails() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");
        let bob_addr = MockApi::default().addr_make("bob");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();

        let err = execute(deps.as_mut(), mock_env(),
            message_info(&bob_addr, &coins(1000, "ngonka")),
            ExecuteMsg::Buy { name: "alice".to_string() }).unwrap_err();

        assert_eq!(err, crate::error::ContractError::NotForSale {});
    }

    #[test]
    fn test_delist() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();
        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &[]),
            ExecuteMsg::ListForSale { name: "alice".to_string(), price: Uint128::new(1000) }).unwrap();
        execute(deps.as_mut(), mock_env(), message_info(&alice_addr, &[]),
            ExecuteMsg::DelistFromSale { name: "alice".to_string() }).unwrap();

        let market: MarketplaceResponse = cosmwasm_std::from_json(
            query(deps.as_ref(), mock_env(), QueryMsg::Marketplace { start_after: None, limit: None }).unwrap(),
        ).unwrap();
        assert!(market.listings.is_empty());
    }

    // ── Admin ──────────────────────────────────────────────────────────────────

    #[test]
    fn test_update_config_fee() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let admin_addr = MockApi::default().addr_make("admin");
        let alice_addr = MockApi::default().addr_make("alice");

        // Admin raises fee to 5 GNK
        let new_fee = 5_000_000_000u128;
        execute(deps.as_mut(), mock_env(), message_info(&admin_addr, &[]),
            ExecuteMsg::UpdateConfig {
                admin: None,
                registration_fee: Some(Uint128::new(new_fee)),
                grace_period: None,
                registration_open: None,
            }).unwrap();

        // Old fee (1 GNK) should now fail
        let err = execute(deps.as_mut(), mock_env(),
            message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap_err();
        assert!(matches!(err, crate::error::ContractError::InsufficientFunds { .. }));

        // New fee (5 GNK) should work
        execute(deps.as_mut(), mock_env(),
            message_info(&alice_addr, &coins(new_fee, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap();
    }

    #[test]
    fn test_update_config_unauthorized() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let hacker_addr = MockApi::default().addr_make("hacker");

        let err = execute(deps.as_mut(), mock_env(), message_info(&hacker_addr, &[]),
            ExecuteMsg::UpdateConfig {
                admin: Some(hacker_addr.to_string()),
                registration_fee: None,
                grace_period: None,
                registration_open: None,
            }).unwrap_err();

        assert_eq!(err, crate::error::ContractError::Unauthorized {});
    }

    #[test]
    fn test_registration_closed() {
        let mut deps = mock_dependencies();
        default_init(&mut deps);
        let admin_addr = MockApi::default().addr_make("admin");
        let alice_addr = MockApi::default().addr_make("alice");

        execute(deps.as_mut(), mock_env(), message_info(&admin_addr, &[]),
            ExecuteMsg::UpdateConfig {
                admin: None,
                registration_fee: None,
                grace_period: None,
                registration_open: Some(false),
            }).unwrap();

        let err = execute(deps.as_mut(), mock_env(),
            message_info(&alice_addr, &coins(REG_FEE, "ngonka")),
            ExecuteMsg::Register { name: "alice".to_string(), address: None }).unwrap_err();

        assert_eq!(err, crate::error::ContractError::RegistrationClosed {});
    }
}
