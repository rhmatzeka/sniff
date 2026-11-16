// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {Script} from "forge-std/Script.sol";
import {ReportRegistry} from "../src/ReportRegistry.sol";

contract Deploy is Script {
    function run() external returns (ReportRegistry reg) {
        vm.startBroadcast(vm.envUint("WRITER_PRIVATE_KEY"));
        reg = new ReportRegistry();
        vm.stopBroadcast();
    }
}
