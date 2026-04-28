use soroban_sdk::{contractimpl, Address, Env, Map, Vec, BigInt, BytesN, Symbol, symbol_short};
use soroban_sdk::token::{TokenClient, Interface as _};
use std::time::{SystemTime, UNIX_EPOCH};

// Grant state structure
pub struct GrantState {
    pub donor: Address,
    pub grantee: Address,
    pub total_amount: BigInt,
    pub start_time: u64,
    pub end_time: u64,
    pub amount_withdrawn: BigInt,
    pub is_active: bool,
    pub last_checkpoint: u64,
    pub dao_multisig: Address,
    pub dispute_escrow: Address,
}

// Clawback reason enum
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClawbackReason {
    MilestoneNotMet,
    TermsViolation,
    ProjectAbandoned,
    LegalRequirements,
    Other(Symbol),
}

// Event for clawback execution
#[derive(Clone, Debug)]
pub struct GrantClawbackExecuted {
    pub grant_id: BytesN<32>,
    pub donor: Address,
    pub grantee: Address,
    pub clawback_amount: BigInt,
    pub vested_amount: BigInt,
    pub reason: ClawbackReason,
    pub timestamp: u64,
    pub to_escrow: bool,
}

pub struct GrantClawbackContract;

#[contractimpl]
impl GrantClawbackContract {
    // Initialize a new grant with clawback capabilities
    pub fn initialize_grant(
        env: Env,
        grant_id: BytesN<32>,
        donor: Address,
        grantee: Address,
        total_amount: BigInt,
        start_time: u64,
        end_time: u64,
        token_address: Address,
        dao_multisig: Address,
        dispute_escrow: Address,
    ) {
        // Verify donor authorization
        donor.require_auth();
        
        // Validate time parameters
        if start_time >= end_time {
            panic!("Start time must be before end time");
        }
        
        if total_amount <= 0.into() {
            panic!("Total amount must be positive");
        }
        
        // Create grant state
        let grant_state = GrantState {
            donor: donor.clone(),
            grantee: grantee.clone(),
            total_amount: total_amount.clone(),
            start_time,
            end_time,
            amount_withdrawn: 0.into(),
            is_active: true,
            last_checkpoint: start_time,
            dao_multisig,
            dispute_escrow,
        };
        
        // Store grant state
        env.storage().persistent().set(&symbol_short!("grant_state"), &grant_state);
        env.storage().persistent().set(&symbol_short!("token_address"), &token_address);
        env.storage().persistent().set(&symbol_short!("grant_id"), &grant_id);
    }
    
    // Calculate vested amount up to a specific timestamp
    fn calculate_vested_amount(
        env: &Env,
        grant_state: &GrantState,
        current_time: u64,
    ) -> BigInt {
        if current_time <= grant_state.start_time {
            return 0.into();
        }
        
        if current_time >= grant_state.end_time {
            return grant_state.total_amount.clone();
        }
        
        // Calculate elapsed time in seconds
        let elapsed_seconds = current_time - grant_state.start_time;
        let total_seconds = grant_state.end_time - grant_state.start_time;
        
        // Calculate vested amount with high precision
        let vested_amount = (grant_state.total_amount.clone() * elapsed_seconds.into()) / total_seconds.into();
        
        vested_amount
    }
    
    // Calculate unearned balance (total - vested)
    fn calculate_unearned_balance(
        env: &Env,
        grant_state: &GrantState,
        current_time: u64,
    ) -> BigInt {
        let vested_amount = Self::calculate_vested_amount(env, grant_state, current_time);
        grant_state.total_amount.clone() - vested_amount
    }
    
    // Update checkpoint to prevent double-spending
    fn update_checkpoint(env: &Env, grant_id: &BytesN<32>, new_checkpoint: u64) {
        let mut grant_state: GrantState = env.storage().persistent()
            .get(&symbol_short!("grant_state"))
            .unwrap_or_else(|| panic!("Grant not found"));
            
        if new_checkpoint <= grant_state.last_checkpoint {
            panic!("Checkpoint must be greater than last checkpoint");
        }
        
        grant_state.last_checkpoint = new_checkpoint;
        env.storage().persistent().set(&symbol_short!("grant_state"), &grant_state);
    }
    
    // Main clawback function
    pub fn trigger_grant_clawback(
        env: Env,
        grant_id: BytesN<32>,
        reason: ClawbackReason,
        contested: bool,
    ) {
        // Get grant state
        let grant_state: GrantState = env.storage().persistent()
            .get(&symbol_short!("grant_state"))
            .unwrap_or_else(|| panic!("Grant not found"));
            
        // Verify authorization (donor or DAO multisig)
        let caller = env.authenticator().address();
        if caller != grant_state.donor && caller != grant_state.dao_multisig {
            panic!("Only donor or DAO multisig can trigger clawback");
        }
        
        if !grant_state.is_active {
            panic!("Grant is already inactive");
        }
        
        // Get current timestamp
        let current_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
            
        // Calculate vested and unearned amounts
        let vested_amount = Self::calculate_vested_amount(&env, &grant_state, current_time);
        let unearned_amount = Self::calculate_unearned_balance(&env, &grant_state, current_time);
        
        // Update checkpoint to prevent double-spending
        Self::update_checkpoint(&env, &grant_id, current_time);
        
        // Get token client
        let token_address: Address = env.storage().persistent()
            .get(&symbol_short!("token_address"))
            .unwrap_or_else(|| panic!("Token address not found"));
        let token = TokenClient::new(&env, &token_address);
        
        // Determine destination for unearned funds
        let destination = if contested {
            grant_state.dispute_escrow.clone()
        } else {
            grant_state.donor.clone()
        };
        
        // Transfer unearned amount to destination
        if unearned_amount > 0.into() {
            // This assumes the contract holds the funds
            // In a real implementation, you'd need to handle the token transfer properly
            token.transfer(&env.current_contract_address(), &destination, &unearned_amount);
        }
        
        // Mark grant as inactive
        let mut updated_grant_state = grant_state.clone();
        updated_grant_state.is_active = false;
        updated_grant_state.amount_withdrawn = vested_amount.clone();
        env.storage().persistent().set(&symbol_short!("grant_state"), &updated_grant_state);
        
        // Emit clawback event
        let event = GrantClawbackExecuted {
            grant_id: grant_id.clone(),
            donor: grant_state.donor.clone(),
            grantee: grant_state.grantee.clone(),
            clawback_amount: unearned_amount.clone(),
            vested_amount: vested_amount.clone(),
            reason: reason.clone(),
            timestamp: current_time,
            to_escrow: contested,
        };
        
        env.events().publish(
            (symbol_short!("clawback"), grant_id.clone()),
            (
                event.donor,
                event.grantee,
                event.clawback_amount,
                event.vested_amount,
                match event.reason {
                    ClawbackReason::MilestoneNotMet => symbol_short!("milestone"),
                    ClawbackReason::TermsViolation => symbol_short!("violation"),
                    ClawbackReason::ProjectAbandoned => symbol_short!("abandoned"),
                    ClawbackReason::LegalRequirements => symbol_short!("legal"),
                    ClawbackReason::Other(sym) => sym,
                },
                event.timestamp,
                if event.to_escrow { 1u32 } else { 0u32 }
            )
        );
    }
    
    // Allow grantee to claim vested funds up to clawback time
    pub fn claim_vested_funds(env: Env, grant_id: BytesN<32>) {
        // Get grant state
        let grant_state: GrantState = env.storage().persistent()
            .get(&symbol_short!("grant_state"))
            .unwrap_or_else(|| panic!("Grant not found"));
            
        // Verify grantee authorization
        grant_state.grantee.require_auth();
        
        // Get current timestamp
        let current_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
            
        // Calculate vested amount
        let vested_amount = Self::calculate_vested_amount(&env, &grant_state, current_time);
        let already_withdrawn = grant_state.amount_withdrawn.clone();
        let claimable_amount = vested_amount - already_withdrawn;
        
        if claimable_amount <= 0.into() {
            panic!("No vested funds available to claim");
        }
        
        // Get token client and transfer
        let token_address: Address = env.storage().persistent()
            .get(&symbol_short!("token_address"))
            .unwrap_or_else(|| panic!("Token address not found"));
        let token = TokenClient::new(&env, &token_address);
        
        token.transfer(&env.current_contract_address(), &grant_state.grantee, &claimable_amount);
        
        // Update withdrawn amount
        let mut updated_grant_state = grant_state.clone();
        updated_grant_state.amount_withdrawn = vested_amount;
        env.storage().persistent().set(&symbol_short!("grant_state"), &updated_grant_state);
    }
    
    // Get grant status for verification
    pub fn get_grant_status(env: Env, grant_id: BytesN<32>) -> (bool, BigInt, BigInt, u64) {
        let grant_state: GrantState = env.storage().persistent()
            .get(&symbol_short!("grant_state"))
            .unwrap_or_else(|| panic!("Grant not found"));
            
        let current_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
            
        let vested_amount = Self::calculate_vested_amount(&env, &grant_state, current_time);
        let unearned_amount = Self::calculate_unearned_balance(&env, &grant_state, current_time);
        
        (grant_state.is_active, vested_amount, unearned_amount, current_time)
    }
}
