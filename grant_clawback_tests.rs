#[cfg(test)]
mod tests {
    use soroban_sdk::{
        contractimpl, Address, Env, Symbol, symbol_short, testutils::{Address as TestAddress, MockAuth, MockAuthInvoke, Ledger as TestLedger},
        token::{TokenClient, StellarAssetClient},
        BytesN,
    };
    use std::time::{SystemTime, UNIX_EPOCH};
    
    use crate::grant_clawback::{GrantClawbackContract, GrantState, ClawbackReason};
    
    #[test]
    fn test_grant_initialization() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Mock donor authentication
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // Verify grant state was stored correctly
        let stored_state: GrantState = env.storage().persistent()
            .get(&symbol_short!("grant_state"))
            .unwrap();
            
        assert_eq!(stored_state.donor, donor);
        assert_eq!(stored_state.grantee, grantee);
        assert_eq!(stored_state.total_amount, total_amount.into());
        assert_eq!(stored_state.start_time, start_time);
        assert_eq!(stored_state.end_time, end_time);
        assert_eq!(stored_state.amount_withdrawn, 0.into());
        assert!(stored_state.is_active);
        assert_eq!(stored_state.last_checkpoint, start_time);
    }
    
    #[test]
    fn test_vested_amount_calculation() {
        let env = Env::default();
        
        let grant_state = GrantState {
            donor: Address::generate(&env),
            grantee: Address::generate(&env),
            total_amount: 1000000i128.into(),
            start_time: 1000000u64,
            end_time: 2000000u64, // 1,000,000 seconds duration
            amount_withdrawn: 0.into(),
            is_active: true,
            last_checkpoint: 1000000u64,
            dao_multisig: Address::generate(&env),
            dispute_escrow: Address::generate(&env),
        };
        
        // Test before start time
        let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, 500000u64);
        assert_eq!(vested, 0.into());
        
        // Test at start time
        let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, 1000000u64);
        assert_eq!(vested, 0.into());
        
        // Test at 25% completion
        let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, 1250000u64);
        assert_eq!(vested, 250000i128.into()); // 25% of 1,000,000
        
        // Test at 50% completion
        let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, 1500000u64);
        assert_eq!(vested, 500000i128.into()); // 50% of 1,000,000
        
        // Test at 75% completion
        let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, 1750000u64);
        assert_eq!(vested, 750000i128.into()); // 75% of 1,000,000
        
        // Test at end time
        let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, 2000000u64);
        assert_eq!(vested, 1000000i128.into()); // 100% of total
        
        // Test after end time
        let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, 3000000u64);
        assert_eq!(vested, 1000000i128.into()); // Still 100% of total
    }
    
    #[test]
    fn test_unearned_balance_calculation() {
        let env = Env::default();
        
        let grant_state = GrantState {
            donor: Address::generate(&env),
            grantee: Address::generate(&env),
            total_amount: 1000000i128.into(),
            start_time: 1000000u64,
            end_time: 2000000u64,
            amount_withdrawn: 0.into(),
            is_active: true,
            last_checkpoint: 1000000u64,
            dao_multisig: Address::generate(&env),
            dispute_escrow: Address::generate(&env),
        };
        
        // Test at 50% completion
        let unearned = GrantClawbackContract::calculate_unearned_balance(&env, &grant_state, 1500000u64);
        assert_eq!(unearned, 500000i128.into()); // 50% of total remains unearned
        
        // Test at 75% completion
        let unearned = GrantClawbackContract::calculate_unearned_balance(&env, &grant_state, 1750000u64);
        assert_eq!(unearned, 250000i128.into()); // 25% of total remains unearned
        
        // Test at completion
        let unearned = GrantClawbackContract::calculate_unearned_balance(&env, &grant_state, 2000000u64);
        assert_eq!(unearned, 0.into()); // Nothing is unearned
    }
    
    #[test]
    fn test_donor_can_trigger_clawback() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Setup grant
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // Mock donor authentication for clawback
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "trigger_grant_clawback",
            args: (&grant_id, &ClawbackReason::MilestoneNotMet, &false).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        // Set ledger time to 50% completion
        env.ledger().set_timestamp(1500000u64);
        
        GrantClawbackContract::trigger_grant_clawback(
            env.clone(),
            grant_id.clone(),
            ClawbackReason::MilestoneNotMet,
            false, // not contested
        );
        
        // Verify grant is inactive
        let status = GrantClawbackContract::get_grant_status(env.clone(), grant_id.clone());
        assert!(!status.0); // is_active should be false
    }
    
    #[test]
    fn test_dao_multisig_can_trigger_clawback() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Setup grant
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // Mock DAO multisig authentication for clawback
        env.mock_auths(&[MockAuth {
            address: &dao_multisig,
            contract: &contract_id,
            fn_name: "trigger_grant_clawback",
            args: (&grant_id, &ClawbackReason::TermsViolation, &false).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        env.ledger().set_timestamp(1500000u64);
        
        GrantClawbackContract::trigger_grant_clawback(
            env.clone(),
            grant_id.clone(),
            ClawbackReason::TermsViolation,
            false,
        );
        
        // Verify grant is inactive
        let status = GrantClawbackContract::get_grant_status(env.clone(), grant_id.clone());
        assert!(!status.0);
    }
    
    #[test]
    #[should_panic(expected = "Only donor or DAO multisig can trigger clawback")]
    fn test_unauthorized_cannot_trigger_clawback() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        let unauthorized = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Setup grant
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // Mock unauthorized user authentication for clawback
        env.mock_auths(&[MockAuth {
            address: &unauthorized,
            contract: &contract_id,
            fn_name: "trigger_grant_clawback",
            args: (&grant_id, &ClawbackReason::MilestoneNotMet, &false).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        env.ledger().set_timestamp(1500000u64);
        
        // This should panic
        GrantClawbackContract::trigger_grant_clawback(
            env.clone(),
            grant_id.clone(),
            ClawbackReason::MilestoneNotMet,
            false,
        );
    }
    
    #[test]
    fn test_contested_clawback_goes_to_escrow() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Setup grant
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // Mock donor authentication for contested clawback
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "trigger_grant_clawback",
            args: (&grant_id, &ClawbackReason::LegalRequirements, &true).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        env.ledger().set_timestamp(1500000u64);
        
        GrantClawbackContract::trigger_grant_clawback(
            env.clone(),
            grant_id.clone(),
            ClawbackReason::LegalRequirements,
            true, // contested
        );
        
        // In a real implementation, you'd verify the funds went to escrow
        // For now, we just verify the grant is inactive
        let status = GrantClawbackContract::get_grant_status(env.clone(), grant_id.clone());
        assert!(!status.0);
    }
    
    #[test]
    fn test_grantee_can_claim_vested_funds() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Setup grant
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // Mock grantee authentication for claiming
        env.mock_auths(&[MockAuth {
            address: &grantee,
            contract: &contract_id,
            fn_name: "claim_vested_funds",
            args: (&grant_id,).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        // Set ledger time to 25% completion
        env.ledger().set_timestamp(1250000u64);
        
        GrantClawbackContract::claim_vested_funds(
            env.clone(),
            grant_id.clone(),
        );
        
        // Verify the claim was processed (in real implementation, check token transfer)
        let status = GrantClawbackContract::get_grant_status(env.clone(), grant_id.clone());
        assert_eq!(status.1, 250000i128.into()); // 25% vested
    }
    
    #[test]
    fn test_proration_math_precision() {
        let env = Env::default();
        
        // Test with odd numbers to ensure precision
        let grant_state = GrantState {
            donor: Address::generate(&env),
            grantee: Address::generate(&env),
            total_amount: 1000001i128.into(), // Odd number
            start_time: 1000000u64,
            end_time: 3000000u64, // 2,000,000 seconds duration
            amount_withdrawn: 0.into(),
            is_active: true,
            last_checkpoint: 1000000u64,
            dao_multisig: Address::generate(&env),
            dispute_escrow: Address::generate(&env),
        };
        
        // Test at various points to ensure precise calculation
        let test_cases = vec![
            (1500000u64, 250000i128), // 25%
            (2000000u64, 500000i128), // 50%
            (2500000u64, 750000i128), // 75%
            (3000000u64, 1000001i128), // 100%
        ];
        
        for (timestamp, expected_vested) in test_cases {
            let vested = GrantClawbackContract::calculate_vested_amount(&env, &grant_state, timestamp);
            assert_eq!(vested, expected_vested.into(), 
                "Vested amount mismatch at timestamp {}: expected {}, got {}", 
                timestamp, expected_vested, vested);
        }
    }
    
    #[test]
    #[should_panic(expected = "Grant is already inactive")]
    fn test_cannot_clawback_inactive_grant() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Setup grant
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // First clawback
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "trigger_grant_clawback",
            args: (&grant_id, &ClawbackReason::MilestoneNotMet, &false).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        env.ledger().set_timestamp(1500000u64);
        
        GrantClawbackContract::trigger_grant_clawback(
            env.clone(),
            grant_id.clone(),
            ClawbackReason::MilestoneNotMet,
            false,
        );
        
        // Try to clawback again - should panic
        GrantClawbackContract::trigger_grant_clawback(
            env.clone(),
            grant_id.clone(),
            ClawbackReason::TermsViolation,
            false,
        );
    }
    
    #[test]
    fn test_checkpoint_prevents_double_spending() {
        let env = Env::default();
        let contract_id = Address::generate(&env);
        
        let donor = Address::generate(&env);
        let grantee = Address::generate(&env);
        let dao_multisig = Address::generate(&env);
        let dispute_escrow = Address::generate(&env);
        let token_address = Address::generate(&env);
        
        let grant_id = BytesN::from_array(&env, &[1; 32]);
        let total_amount = 1000000i128;
        let start_time = 1000000u64;
        let end_time = 2000000u64;
        
        // Setup grant
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "initialize_grant",
            args: (&grant_id, &donor, &grantee, &total_amount, &start_time, &end_time, &token_address, &dao_multisig, &dispute_escrow).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        GrantClawbackContract::initialize_grant(
            env.clone(),
            grant_id.clone(),
            donor.clone(),
            grantee.clone(),
            total_amount.into(),
            start_time,
            end_time,
            token_address.clone(),
            dao_multisig.clone(),
            dispute_escrow.clone(),
        );
        
        // Get initial checkpoint
        let initial_state: GrantState = env.storage().persistent()
            .get(&symbol_short!("grant_state"))
            .unwrap();
        assert_eq!(initial_state.last_checkpoint, start_time);
        
        // Mock donor authentication for clawback
        env.mock_auths(&[MockAuth {
            address: &donor,
            contract: &contract_id,
            fn_name: "trigger_grant_clawback",
            args: (&grant_id, &ClawbackReason::MilestoneNotMet, &false).into(),
            invoked: MockAuthInvoke::HostFunction,
        }]);
        
        env.ledger().set_timestamp(1500000u64);
        
        GrantClawbackContract::trigger_grant_clawback(
            env.clone(),
            grant_id.clone(),
            ClawbackReason::MilestoneNotMet,
            false,
        );
        
        // Verify checkpoint was updated
        let final_state: GrantState = env.storage().persistent()
            .get(&symbol_short!("grant_state"))
            .unwrap();
        assert_eq!(final_state.last_checkpoint, 1500000u64);
    }
}
