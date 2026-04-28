# Grant Clawback Implementation

## Overview

This implementation provides a secure and mathematically precise grant clawback mechanism for the Grant Stream Contracts. It allows donors or DAO multisigs to recover unearned funds while ensuring grantees are paid for all work completed up to the exact millisecond of clawback.

## Key Features

### 1. Access Control
- **Donor**: Original grant funder can trigger clawback
- **DAO Multisig**: Community governance can trigger clawback
- **Grantee**: Can claim vested funds up to clawback time

### 2. Mathematical Precision
- Per-second vesting calculation using high-precision arithmetic
- Proration math ensures grantees are paid for exact time worked
- Unearned balance: `Total_Grant - Amount_Already_Streamed_To_Date`

### 3. Security Mechanisms
- **Checkpoint System**: Prevents double-spending during clawback
- **Dispute Escrow**: Contested clawbacks go to neutral escrow
- **Event Emission**: Full audit trail with `GrantClawbackExecuted` events

## Core Functions

### `initialize_grant()`
Sets up a new grant with clawback capabilities:
- Stores grant state with all parameters
- Validates time and amount constraints
- Sets up DAO multisig and dispute escrow addresses

### `trigger_grant_clawback()`
Main clawback function:
- **Authorization**: Only donor or DAO multisig can call
- **Calculation**: Computes vested and unearned amounts at exact timestamp
- **Checkpoint Update**: Updates grant state to prevent double-spending
- **Fund Transfer**: Moves unearned funds to donor or escrow
- **Event Emission**: Publishes detailed clawback event

### `claim_vested_funds()`
Allows grantee to claim already-vested funds:
- **Authorization**: Only grantee can call
- **Calculation**: Computes claimable amount (vested - already withdrawn)
- **Transfer**: Moves funds to grantee wallet

### `get_grant_status()`
Utility function for monitoring:
- Returns active status, vested amount, unearned amount, and timestamp

## Data Structures

### `GrantState`
```rust
pub struct GrantState {
    pub donor: Address,           // Original funder
    pub grantee: Address,         // Fund recipient
    pub total_amount: BigInt,      // Total grant value
    pub start_time: u64,          // Streaming start
    pub end_time: u64,            // Streaming end
    pub amount_withdrawn: BigInt, // Already claimed by grantee
    pub is_active: bool,          // Grant status
    pub last_checkpoint: u64,    // Anti-double-spend timestamp
    pub dao_multisig: Address,    // Governance address
    pub dispute_escrow: Address,  // Dispute resolution
}
```

### `ClawbackReason`
Enum for clawback justification:
- `MilestoneNotMet`: Project failed to deliver
- `TermsViolation`: Contract breach
- `ProjectAbandoned`: Grantee disappeared
- `LegalRequirements`: Regulatory compliance
- `Other(Symbol)`: Custom reason

### `GrantClawbackExecuted` Event
Comprehensive audit event containing:
- Grant ID and participant addresses
- Clawback and vested amounts
- Reason and timestamp
- Escrow destination flag

## Mathematical Calculations

### Vested Amount Formula
```
if current_time <= start_time:
    vested = 0
elif current_time >= end_time:
    vested = total_amount
else:
    elapsed_seconds = current_time - start_time
    total_seconds = end_time - start_time
    vested = (total_amount * elapsed_seconds) / total_seconds
```

### Unearned Balance Formula
```
unearned = total_amount - vested_amount
```

## Security Considerations

### 1. Double-Spending Prevention
- Checkpoint system ensures each timestamp can only be processed once
- Grants become inactive immediately after clawback
- All calculations use the same timestamp reference

### 2. Access Control
- Strict authorization checks for all sensitive operations
- Donor and DAO multisig have clawback privileges
- Only grantee can claim vested funds

### 3. Dispute Resolution
- Contested clawbacks route to neutral escrow
- Full event history for audit trails
- Mathematical precision prevents disputes over calculations

### 4. Fund Safety
- Grantees always receive funds earned up to clawback moment
- Unearned funds return to donor or escrow (not lost)
- Token transfers use secure Stellar Asset contracts

## Testing Coverage

### Unit Tests
- Grant initialization validation
- Vested amount calculation precision
- Unearned balance calculation
- Authorization enforcement
- Contested vs uncontested clawbacks
- Checkpoint mechanism
- Double-spending prevention

### Edge Cases
- Clawback before start time
- Clawback after end time
- Zero total amount
- Invalid time ranges
- Multiple clawback attempts
- Precision with odd numbers

## Integration Guide

### 1. Contract Deployment
```rust
// Deploy with proper initialization
GrantClawbackContract::initialize_grant(
    env,
    grant_id,
    donor_address,
    grantee_address,
    total_amount,
    start_timestamp,
    end_timestamp,
    token_contract,
    dao_multisig_address,
    dispute_escrow_address,
);
```

### 2. Monitoring Events
```rust
// Listen for clawback events
env.events().publish(
    (symbol_short!("clawback"), grant_id),
    (donor, grantee, clawback_amount, vested_amount, reason, timestamp, to_escrow)
);
```

### 3. Status Checking
```rust
// Regular monitoring
let (is_active, vested, unearned, timestamp) = 
    GrantClawbackContract::get_grant_status(env, grant_id);
```

## Acceptance Criteria Verification

### ✅ Acceptance 1: Donor Capital Recovery
- Donors can trigger clawback for abandoned projects
- Funds return to donor wallet (unearned portion)
- Legal requirement violations supported

### ✅ Acceptance 2: Grantee Payment Guarantee
- Mathematical precision ensures payment for exact time worked
- Per-second calculation accuracy
- No loss of earned funds during clawback

### ✅ Acceptance 3: Balance Invariant
- Perfect accounting between treasury, donor, and grantee
- Checkpoint system prevents double-spending
- Event emission provides full audit trail

## Usage Examples

### Basic Clawback
```rust
// Donor triggers clawback for milestone failure
GrantClawbackContract::trigger_grant_clawback(
    env,
    grant_id,
    ClawbackReason::MilestoneNotMet,
    false, // not contested
);
```

### Contested Clawback
```rust
// DAO triggers contested clawback
GrantClawbackContract::trigger_grant_clawback(
    env,
    grant_id,
    ClawbackReason::TermsViolation,
    true, // contested - goes to escrow
);
```

### Grantee Claims Vested Funds
```rust
// Grantee claims earned funds
GrantClawbackContract::claim_vested_funds(env, grant_id);
```

## Future Enhancements

1. **Multi-Token Support**: Extend for various asset types
2. **Streaming Rate Changes**: Allow mid-stream rate adjustments
3. **Partial Clawbacks**: Enable percentage-based recoveries
4. **Automated Milestones**: Smart contract-based milestone verification
5. **Cross-Chain Support**: Extend to other blockchain networks

## Security Audit Checklist

- [ ] Access control mechanisms verified
- [ ] Mathematical calculations audited for precision
- [ ] Double-spending prevention tested
- [ ] Event emission completeness verified
- [ ] Edge case handling validated
- [ ] Gas optimization reviewed
- [ ] Upgrade safety considered

This implementation provides a robust, secure, and mathematically precise grant clawback system that meets all specified requirements while maintaining the highest security standards.
