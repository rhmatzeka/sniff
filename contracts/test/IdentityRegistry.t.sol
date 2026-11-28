// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import {Test} from "forge-std/Test.sol";
import {IdentityRegistry} from "../src/IdentityRegistry.sol";

contract IdentityRegistryTest is Test {
    IdentityRegistry reg;
    address alice = address(0xA11CE);
    address bob = address(0xB0B);

    function setUp() public {
        reg = new IdentityRegistry();
    }

    function test_register_sets_owner_and_uri() public {
        vm.prank(alice);
        uint256 id = reg.register("https://agen.test/8004/penipu.json");
        assertEq(id, 1);
        assertEq(reg.ownerOf(1), alice);
        assertEq(reg.balanceOf(alice), 1);
        assertEq(reg.tokenURI(1), "https://agen.test/8004/penipu.json");
        assertEq(reg.totalAgents(), 1);
    }

    function test_only_owner_updates_uri() public {
        vm.prank(alice);
        reg.register("a");
        vm.prank(bob);
        vm.expectRevert(IdentityRegistry.BukanPemilik.selector);
        reg.setAgentURI(1, "b");
        vm.prank(alice);
        reg.setAgentURI(1, "b");
        assertEq(reg.tokenURI(1), "b");
    }

    function test_unknown_agent_reverts() public {
        vm.expectRevert(IdentityRegistry.TidakAda.selector);
        reg.tokenURI(99);
    }

    function test_transfer_moves_identity() public {
        vm.prank(alice);
        reg.register("a");
        vm.prank(alice);
        reg.transferFrom(alice, bob, 1);
        assertEq(reg.ownerOf(1), bob);
        assertEq(reg.balanceOf(alice), 0);
    }
}
