// SPDX-License-Identifier: MIT
pragma solidity ^0.8.19;

import "forge-std/Test.sol";
import "../GrantStream.sol";
import "@openzeppelin/contracts/token/ERC20/ERC20.sol";

contract MockERC20 is ERC20 {
    constructor() ERC20("Mock Token", "MTK") {
        _mint(msg.sender, 1000000 * 10**18);
    }
    
    function mint(address to, uint256 amount) external {
        _mint(to, amount);
    }
}

contract GrantStreamTest is Test {
    GrantStream public grantStream;
    MockERC20 public token;
    
    address public donor = address(0x1);
    address public grantee = address(0x2);
    address public dao = address(0x3);
    address public unauthorized = address(0x4);
    
    uint256 public constant GRANT_AMOUNT = 1000 * 10**18;
    uint256 public constant STREAM_DURATION = 365 days;
    
    event GrantClawbackExecuted(
        uint256 indexed grantId,
        address indexed donor,
        address indexed grantee,
        uint256 reclaimedAmount,
        uint256 vestedAmount,
        string reason
    );
    
    function setUp() public {
        token = new MockERC20();
        grantStream = new GrantStream();
        
        // Authorize DAO
        grantStream.setDAOAuthorization(dao, true);
        
        // Fund donor with tokens
        token.mint(donor, GRANT_AMOUNT * 2);
        
        // Approve grantStream to spend donor's tokens
        vm.prank(donor);
        token.approve(address(grantStream), GRANT_AMOUNT * 2);
    }
    
    function testCreateGrant() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        assertEq(grantId, 0);
        
        (uint256 vested, uint256 unearned) = grantStream.getGrantBalances(grantId);
        assertEq(vested, 0);
        assertEq(unearned, GRANT_AMOUNT);
    }
    
    function testClawbackByDonor() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Fast forward to 50% through the stream
        vm.warp(startTime + STREAM_DURATION / 2);
        
        uint256 expectedVested = GRANT_AMOUNT / 2;
        uint256 expectedUnearned = GRANT_AMOUNT / 2;
        
        (uint256 vested, uint256 unearned) = grantStream.getGrantBalances(grantId);
        assertEq(vested, expectedVested);
        assertEq(unearned, expectedUnearned);
        
        // Execute clawback
        vm.expectEmit(true, true, true, true);
        emit GrantClawbackExecuted(grantId, donor, grantee, expectedUnearned, expectedVested, "Project abandoned");
        
        vm.prank(donor);
        grantStream.triggerGrantClawback(grantId, "Project abandoned", false);
        
        // Check donor received unearned funds
        assertEq(token.balanceOf(donor), GRANT_AMOUNT / 2);
        
        // Check grant is inactive
        GrantStream.GrantState memory grant = grantStream.getGrantState(grantId);
        assertEq(grant.isActive, false);
    }
    
    function testClawbackByDAO() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Fast forward to 75% through the stream
        vm.warp(startTime + STREAM_DURATION * 3 / 4);
        
        uint256 expectedVested = GRANT_AMOUNT * 3 / 4;
        uint256 expectedUnearned = GRANT_AMOUNT / 4;
        
        // Execute clawback by DAO
        vm.prank(dao);
        grantStream.triggerGrantClawback(grantId, "Legal compliance issue", false);
        
        // Check donor received unearned funds
        assertEq(token.balanceOf(donor), GRANT_AMOUNT / 4);
    }
    
    function testContestedClawback() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Fast forward to 30% through the stream
        vm.warp(startTime + STREAM_DURATION * 3 / 10);
        
        uint256 expectedVested = GRANT_AMOUNT * 3 / 10;
        uint256 expectedUnearned = GRANT_AMOUNT * 7 / 10;
        
        // Execute contested clawback
        vm.prank(donor);
        grantStream.triggerGrantClawback(grantId, "Disputed milestone", true);
        
        // Check grant is marked as contested
        GrantStream.GrantState memory grant = grantStream.getGrantState(grantId);
        assertEq(grant.isContested, true);
        assertEq(grant.isActive, false);
        
        // Donor should not receive funds in contested case
        assertEq(token.balanceOf(donor), 0);
    }
    
    function testGranteeWithdrawalBeforeClawback() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Fast forward to 25% through the stream
        vm.warp(startTime + STREAM_DURATION / 4);
        
        uint256 expectedVested = GRANT_AMOUNT / 4;
        
        // Grantee withdraws vested funds
        vm.prank(grantee);
        grantStream.withdrawVestedFunds(grantId);
        
        assertEq(token.balanceOf(grantee), expectedVested);
        
        // Execute clawback
        vm.prank(donor);
        grantStream.triggerGrantClawback(grantId, "Project cancelled", false);
        
        // Donor should receive remaining unearned funds
        assertEq(token.balanceOf(donor), GRANT_AMOUNT * 3 / 4);
    }
    
    function testProrationMathToMillisecond() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Fast forward to a precise time (not exactly on boundaries)
        uint256 preciseTime = startTime + STREAM_DURATION * 1234567 / 10000000; // 12.34567% through
        vm.warp(preciseTime);
        
        uint256 timeElapsed = preciseTime - startTime;
        uint256 expectedVested = (timeElapsed * GRANT_AMOUNT) / STREAM_DURATION;
        
        (uint256 vested, uint256 unearned) = grantStream.getGrantBalances(grantId);
        assertEq(vested, expectedVested);
        assertEq(unearned, GRANT_AMOUNT - expectedVested);
        
        // Execute clawback
        vm.prank(donor);
        grantStream.triggerGrantClawback(grantId, "Precise timing test", false);
        
        // Verify mathematical precision
        assertEq(token.balanceOf(donor), unearned);
    }
    
    function testUnauthorizedClawback() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Try clawback by unauthorized address
        vm.prank(unauthorized);
        vm.expectRevert("GrantStream: Only donor or authorized DAO can perform this action");
        grantStream.triggerGrantClawback(grantId, "Unauthorized attempt", false);
    }
    
    function testClawbackOnCompletedGrant() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Fast forward past end time
        vm.warp(endTime + 1 days);
        
        (uint256 vested, uint256 unearned) = grantStream.getGrantBalances(grantId);
        assertEq(vested, GRANT_AMOUNT);
        assertEq(unearned, 0);
        
        // Try clawback - should fail due to no unearned funds
        vm.prank(donor);
        vm.expectRevert("GrantStream: No unearned funds to reclaim");
        grantStream.triggerGrantClawback(grantId, "Too late", false);
    }
    
    function testBalanceInvariant() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        uint256 donorInitialBalance = token.balanceOf(donor);
        uint256 granteeInitialBalance = token.balanceOf(grantee);
        uint256 contractInitialBalance = token.balanceOf(address(grantStream));
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Verify initial transfer
        assertEq(token.balanceOf(address(grantStream)), contractInitialBalance + GRANT_AMOUNT);
        assertEq(token.balanceOf(donor), donorInitialBalance - GRANT_AMOUNT);
        
        // Fast forward and partial withdrawal
        vm.warp(startTime + STREAM_DURATION / 2);
        
        vm.prank(grantee);
        grantStream.withdrawVestedFunds(grantId);
        
        // Verify partial withdrawal
        assertEq(token.balanceOf(grantee), granteeInitialBalance + GRANT_AMOUNT / 2);
        
        // Execute clawback
        vm.prank(donor);
        grantStream.triggerGrantClawback(grantId, "Balance invariant test", false);
        
        // Verify final balance invariant
        assertEq(token.balanceOf(donor), donorInitialBalance - GRANT_AMOUNT / 2);
        assertEq(token.balanceOf(grantee), granteeInitialBalance + GRANT_AMOUNT / 2);
        
        // Total should equal initial total
        uint256 finalTotal = token.balanceOf(donor) + token.balanceOf(grantee) + token.balanceOf(address(grantStream));
        uint256 initialTotal = donorInitialBalance + granteeInitialBalance + contractInitialBalance;
        assertEq(finalTotal, initialTotal);
    }
    
    function testMultipleClawbackAttempts() public {
        uint256 startTime = block.timestamp + 1 hours;
        uint256 endTime = startTime + STREAM_DURATION;
        
        vm.prank(donor);
        uint256 grantId = grantStream.createGrant(grantee, token, GRANT_AMOUNT, startTime, endTime);
        
        // Fast forward
        vm.warp(startTime + STREAM_DURATION / 2);
        
        // First clawback
        vm.prank(donor);
        grantStream.triggerGrantClawback(grantId, "First clawback", false);
        
        // Second clawback should fail
        vm.prank(donor);
        vm.expectRevert("GrantStream: Grant is not active");
        grantStream.triggerGrantClawback(grantId, "Second clawback", false);
    }
}
