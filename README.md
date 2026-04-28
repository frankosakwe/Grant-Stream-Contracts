# Grant Stream Contracts

A smart contract system for creating grant streams with built-in clawback functionality. This implementation allows donors to create time-locked vesting streams for grantees while maintaining the ability to recover unearned funds if milestones are not met or terms are violated.

## Features

- **Grant Streaming**: Create time-locked vesting streams with linear vesting schedules
- **Clawback Mechanism**: Donors or authorized DAO can reclaim unearned funds
- **Precise Proration**: Mathematical guarantee of payment for time units lived before clawback
- **Dispute Escrow**: Contested clawbacks can be moved to escrow instead of direct return
- **Access Control**: Only original donor or authorized DAO multi-sig can trigger clawbacks
- **Security**: Reentrancy protection and pauseable emergency controls
- **Events**: Comprehensive event logging for off-chain tracking

## Core Functions

### `createGrant(address _grantee, IERC20 _token, uint256 _totalAmount, uint256 _startTime, uint256 _endTime)`

Creates a new grant stream with the specified parameters.

### `triggerGrantClawback(uint256 _grantId, string calldata _reason, bool _contested)`

Triggers clawback of unearned funds from an active grant. Can be called by:
- The original donor
- An authorized DAO multi-sig wallet

### `withdrawVestedFunds(uint256 _grantId)`

Allows the grantee to withdraw funds that have vested up to the current time.

## Key Security Features

### Checkpoint System
Each clawback operation includes a precise checkpoint update to prevent double-spending and ensure accurate proration calculations.

### Mathematical Precision
The vesting calculation uses precise time-based proration:
```
vested_amount = (current_time - start_time) / (end_time - start_time) * total_amount
```

### Balance Invariants
The contract maintains perfect balance invariants between:
- Treasury (contract balance)
- Donor (original funder)
- Grantee (recipient)

## Acceptance Criteria

✅ **Acceptance 1**: Donors can recover unearned capital if a project is abandoned or fails to meet legal requirements.

✅ **Acceptance 2**: Grantees are mathematically guaranteed payment for all time-units lived before the clawback trigger.

✅ **Acceptance 3**: The protocol maintains a perfect balance invariant between the treasury, the donor, and the grantee.

## Installation

### Using Hardhat

```bash
npm install
npm run compile
npm test
```

### Using Foundry

```bash
forge install
forge build
forge test
```

## Testing

The contract includes comprehensive tests covering:

- Basic grant creation and streaming
- Donor and DAO clawback scenarios
- Contested clawback handling
- Precise proration mathematics
- Balance invariant verification
- Edge cases and error conditions

Run tests:
```bash
npm test  # Hardhat
forge test  # Foundry
```

## Usage Example

```javascript
// 1. Deploy contract
const grantStream = await GrantStream.deploy();

// 2. Create a grant
await grantStream.createGrant(
  granteeAddress,
  tokenContract,
  ethers.utils.parseEther("1000"), // 1000 tokens
  startTime,
  endTime
);

// 3. Later, trigger clawback if needed
await grantStream.triggerGrantClawback(
  grantId,
  "Project failed to meet milestones",
  false // not contested
);
```

## Events

### `GrantClawbackExecuted`
Emitted when a clawback is executed, containing:
- Grant ID
- Donor address
- Grantee address
- Reclaimed amount
- Vested amount (paid to grantee)
- Reason for clawback

### `DisputeInitiated`
Emitted when a clawback is contested, moving funds to dispute escrow.

## Security Considerations

- **Reentrancy Protection**: All external calls are protected against reentrancy attacks
- **Access Control**: Only authorized parties can trigger clawbacks
- **Pause Function**: Emergency pause capability for critical situations
- **Mathematical Safety**: All calculations use safe math operations

## License

MIT License
