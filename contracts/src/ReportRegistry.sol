// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Pencatat rapor Cek Agent. Hanya wallet penulis yang bisa mencatat; tiap rapor hanya sekali.
contract ReportRegistry {
    error NotWriter();
    error AlreadyRecorded();
    error BadVerdict();

    event Recorded(bytes32 indexed targetId, bytes32 indexed reportHash, uint8 verdict, uint256 at);

    address public immutable writer;
    mapping(bytes32 => bool) private recorded;

    constructor() {
        writer = msg.sender;
    }

    /// verdict: 0 tidak bisa dites, 1 aman, 2 hati-hati, 3 bahaya
    function record(bytes32 targetId, uint8 verdict, bytes32 reportHash) external {
        if (msg.sender != writer) revert NotWriter();
        if (verdict > 3) revert BadVerdict();
        if (recorded[reportHash]) revert AlreadyRecorded();
        recorded[reportHash] = true;
        emit Recorded(targetId, reportHash, verdict, block.timestamp);
    }

    function isRecorded(bytes32 reportHash) external view returns (bool) {
        return recorded[reportHash];
    }
}
