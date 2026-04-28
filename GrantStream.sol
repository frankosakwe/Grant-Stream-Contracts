// SPDX-License-Identifier: MIT
pragma solidity ^0.8.19;

import "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import "@openzeppelin/contracts/access/Ownable.sol";
import "@openzeppelin/contracts/security/ReentrancyGuard.sol";
import "@openzeppelin/contracts/security/Pausable.sol";

/**
 * @title GrantStream
 * @dev A grant streaming contract with clawback functionality
 * @notice Allows donors to create vesting streams for grantees with the ability to clawback unearned funds
 */
contract GrantStream is Ownable, ReentrancyGuard, Pausable {
    
    // Structs
    struct GrantState {
        uint256 grantId;
        address donor;
        address grantee;
        IERC20 token;
        uint256 totalAmount;
        uint256 startTime;
        uint256 endTime;
        uint256 amountStreamed;
        uint256 lastCheckpoint;
        bool isActive;
        bool isContested;
        address disputeEscrow;
    }
    
    // Events
    event GrantCreated(
        uint256 indexed grantId,
        address indexed donor,
        address indexed grantee,
        IERC20 token,
        uint256 totalAmount,
        uint256 startTime,
        uint256 endTime
    );
    
    event GrantClawbackExecuted(
        uint256 indexed grantId,
        address indexed donor,
        address indexed grantee,
        uint256 reclaimedAmount,
        uint256 vestedAmount,
        string reason
    );
    
    event FundsWithdrawn(
        uint256 indexed grantId,
        address indexed grantee,
        uint256 amount
    );
    
    event DisputeInitiated(
        uint256 indexed grantId,
        address indexed challenger,
        string reason
    );
    
    // State variables
    uint256 public nextGrantId;
    mapping(uint256 => GrantState) public grants;
    mapping(address => bool) public authorizedDAO;
    
    // Constants
    uint256 private constant PRECISION = 1e18;
    
    constructor() {
        authorizedDAO[msg.sender] = true;
    }
    
    // Modifiers
    modifier onlyDonorOrDAO(uint256 _grantId) {
        require(
            msg.sender == grants[_grantId].donor || authorizedDAO[msg.sender],
            "GrantStream: Only donor or authorized DAO can perform this action"
        );
        _;
    }
    
    modifier grantExists(uint256 _grantId) {
        require(_grantId < nextGrantId, "GrantStream: Grant does not exist");
        _;
    }
    
    modifier grantActive(uint256 _grantId) {
        require(grants[_grantId].isActive, "GrantStream: Grant is not active");
        _;
    }
    
    /**
     * @dev Creates a new grant stream
     * @param _grantee The recipient of the grant
     * @param _token The ERC20 token to stream
     * @param _totalAmount Total amount of the grant
     * @param _startTime When the streaming starts
     * @param _endTime When the streaming ends
     */
    function createGrant(
        address _grantee,
        IERC20 _token,
        uint256 _totalAmount,
        uint256 _startTime,
        uint256 _endTime
    ) external whenNotPaused nonReentrant {
        require(_grantee != address(0), "GrantStream: Invalid grantee address");
        require(address(_token) != address(0), "GrantStream: Invalid token address");
        require(_totalAmount > 0, "GrantStream: Amount must be greater than 0");
        require(_startTime >= block.timestamp, "GrantStream: Start time must be in the future");
        require(_endTime > _startTime, "GrantStream: End time must be after start time");
        
        uint256 grantId = nextGrantId++;
        
        grants[grantId] = GrantState({
            grantId: grantId,
            donor: msg.sender,
            grantee: _grantee,
            token: _token,
            totalAmount: _totalAmount,
            startTime: _startTime,
            endTime: _endTime,
            amountStreamed: 0,
            lastCheckpoint: _startTime,
            isActive: true,
            isContested: false,
            disputeEscrow: address(0)
        });
        
        // Transfer tokens to this contract
        require(
            _token.transferFrom(msg.sender, address(this), _totalAmount),
            "GrantStream: Token transfer failed"
        );
        
        emit GrantCreated(grantId, msg.sender, _grantee, _token, _totalAmount, _startTime, _endTime);
    }
    
    /**
     * @dev Triggers clawback of unearned funds from a grant
     * @param _grantId The ID of the grant to clawback
     * @param _reason The reason for clawback
     * @param _contested Whether the clawback is contested
     */
    function triggerGrantClawback(
        uint256 _grantId,
        string calldata _reason,
        bool _contested
    ) external whenNotPaused nonReentrant grantExists(_grantId) grantActive(_grantId) onlyDonorOrDAO(_grantId) {
        GrantState storage grant = grants[_grantId];
        
        // Update checkpoint to current time
        _updateCheckpoint(_grantId);
        
        // Calculate vested amount (earned by grantee)
        uint256 vestedAmount = _calculateVestedAmount(_grantId);
        
        // Calculate unearned balance to be reclaimed
        uint256 unearnedBalance = grant.totalAmount - vestedAmount;
        
        require(unearnedBalance > 0, "GrantStream: No unearned funds to reclaim");
        
        // Mark grant as inactive
        grant.isActive = false;
        
        if (_contested) {
            // Move funds to dispute escrow
            grant.isContested = true;
            // In a real implementation, this would transfer to a dispute escrow contract
            // For now, we'll keep it in the contract marked as contested
            emit DisputeInitiated(_grantId, msg.sender, _reason);
        } else {
            // Return unearned funds to donor
            require(
                grant.token.transfer(grant.donor, unearnedBalance),
                "GrantStream: Failed to return funds to donor"
            );
        }
        
        emit GrantClawbackExecuted(
            _grantId,
            grant.donor,
            grant.grantee,
            unearnedBalance,
            vestedAmount,
            _reason
        );
    }
    
    /**
     * @dev Allows grantee to withdraw vested funds
     * @param _grantId The ID of the grant
     */
    function withdrawVestedFunds(uint256 _grantId) external whenNotPaused nonReentrant grantExists(_grantId) {
        GrantState storage grant = grants[_grantId];
        require(msg.sender == grant.grantee, "GrantStream: Only grantee can withdraw");
        
        // Update checkpoint
        _updateCheckpoint(_grantId);
        
        // Calculate available amount to withdraw
        uint256 availableAmount = _calculateVestedAmount(_grantId) - grant.amountStreamed;
        
        require(availableAmount > 0, "GrantStream: No funds available to withdraw");
        
        // Update streamed amount
        grant.amountStreamed += availableAmount;
        
        // Transfer funds to grantee
        require(
            grant.token.transfer(grant.grantee, availableAmount),
            "GrantStream: Transfer to grantee failed"
        );
        
        emit FundsWithdrawn(_grantId, grant.grantee, availableAmount);
    }
    
    /**
     * @dev Updates the checkpoint for a grant to prevent double-spending
     * @param _grantId The ID of the grant
     */
    function _updateCheckpoint(uint256 _grantId) internal {
        GrantState storage grant = grants[_grantId];
        grant.lastCheckpoint = block.timestamp;
    }
    
    /**
     * @dev Calculates the amount vested up to the current time
     * @param _grantId The ID of the grant
     * @return The vested amount
     */
    function _calculateVestedAmount(uint256 _grantId) internal view returns (uint256) {
        GrantState storage grant = grants[_grantId];
        
        if (block.timestamp <= grant.startTime) {
            return 0;
        }
        
        if (block.timestamp >= grant.endTime) {
            return grant.totalAmount;
        }
        
        // Linear vesting: (current_time - start_time) / (end_time - start_time) * total_amount
        uint256 timeElapsed = block.timestamp - grant.startTime;
        uint256 totalTime = grant.endTime - grant.startTime;
        
        return (timeElapsed * grant.totalAmount) / totalTime;
    }
    
    /**
     * @dev Gets the current state of a grant
     * @param _grantId The ID of the grant
     * @return The grant state
     */
    function getGrantState(uint256 _grantId) external view returns (GrantState memory) {
        return grants[_grantId];
    }
    
    /**
     * @dev Gets the current vested and unearned amounts for a grant
     * @param _grantId The ID of the grant
     * @return vestedAmount The amount currently vested
     * @return unearnedAmount The amount that can be clawed back
     */
    function getGrantBalances(uint256 _grantId) external view returns (uint256 vestedAmount, uint256 unearnedAmount) {
        GrantState storage grant = grants[_grantId];
        vestedAmount = _calculateVestedAmount(_grantId);
        unearnedAmount = grant.totalAmount - vestedAmount;
    }
    
    /**
     * @dev Adds or removes DAO authorization
     * @param _dao The DAO address
     * @param _authorized Whether to authorize or deauthorize
     */
    function setDAOAuthorization(address _dao, bool _authorized) external onlyOwner {
        authorizedDAO[_dao] = _authorized;
    }
    
    /**
     * @dev Emergency pause function
     */
    function pause() external onlyOwner {
        _pause();
    }
    
    /**
     * @dev Unpause function
     */
    function unpause() external onlyOwner {
        _unpause();
    }
}
