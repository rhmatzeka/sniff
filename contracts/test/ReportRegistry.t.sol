// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {Test} from "forge-std/Test.sol";
import {ReportRegistry} from "../src/ReportRegistry.sol";

contract ReportRegistryTest is Test {
    event Recorded(bytes32 indexed targetId, bytes32 indexed reportHash, uint8 verdict, uint256 at);

    ReportRegistry reg;
    bytes32 constant T = keccak256("target");
    bytes32 constant H = keccak256("report");

    function setUp() public {
        reg = new ReportRegistry();
    }

    function test_writerCanRecord() public {
        reg.record(T, 1, H);
        assertTrue(reg.isRecorded(H));
        assertFalse(reg.isRecorded(T));
    }

    function test_nonWriterReverts() public {
        vm.prank(address(0xBEEF));
        vm.expectRevert(ReportRegistry.NotWriter.selector);
        reg.record(T, 1, H);
    }

    function test_duplicateHashReverts() public {
        reg.record(T, 1, H);
        vm.expectRevert(ReportRegistry.AlreadyRecorded.selector);
        reg.record(T, 2, H);
    }

    function test_badVerdictReverts() public {
        vm.expectRevert(ReportRegistry.BadVerdict.selector);
        reg.record(T, 4, H);
        reg.record(T, 3, H);
    }

    function test_emitsEvent() public {
        vm.warp(1234);
        vm.expectEmit(true, true, false, true);
        emit Recorded(T, H, 3, 1234);
        reg.record(T, 3, H);
    }
}
