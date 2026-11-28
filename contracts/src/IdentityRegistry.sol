// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

/// @title IdentityRegistry (gaya ERC-8004 Trustless Agents) untuk demo Cek Agent
/// @notice Identitas agent = NFT ERC-721. `tokenURI(agentId)` menunjuk berkas pendaftaran agent (JSON:
/// name, description, endpoints A2A/MCP, agentWallet). Siapa pun boleh mendaftarkan agent-nya sendiri.
/// Implementasi ERC-721 minimal tanpa dependensi.
contract IdentityRegistry {
    string public constant name = "Cek Agent Demo Identity Registry";
    string public constant symbol = "AGENT";

    uint256 public totalAgents;
    mapping(uint256 => address) private _owner;
    mapping(address => uint256) private _balance;
    mapping(uint256 => address) private _approved;
    mapping(address => mapping(address => bool)) private _operator;
    mapping(uint256 => string) private _uri;

    event Transfer(address indexed from, address indexed to, uint256 indexed tokenId);
    event Approval(address indexed owner, address indexed approved, uint256 indexed tokenId);
    event ApprovalForAll(address indexed owner, address indexed operator, bool approved);
    /// ERC-8004: agent baru terdaftar.
    event Registered(uint256 indexed agentId, string tokenURI, address indexed owner);
    /// ERC-4906: metadata token berubah.
    event MetadataUpdate(uint256 _tokenId);

    error BukanPemilik();
    error TidakAda();
    error AlamatNol();

    /// @notice Daftarkan agent baru; `agentURI` = alamat berkas pendaftaran (https, ipfs, atau data:).
    function register(string calldata agentURI) external returns (uint256 agentId) {
        agentId = ++totalAgents;
        _owner[agentId] = msg.sender;
        _balance[msg.sender] += 1;
        _uri[agentId] = agentURI;
        emit Transfer(address(0), msg.sender, agentId);
        emit Registered(agentId, agentURI, msg.sender);
    }

    /// @notice Pemilik agent mengganti berkas pendaftarannya.
    function setAgentURI(uint256 agentId, string calldata agentURI) external {
        if (msg.sender != ownerOf(agentId)) revert BukanPemilik();
        _uri[agentId] = agentURI;
        emit MetadataUpdate(agentId);
    }

    function tokenURI(uint256 agentId) external view returns (string memory) {
        if (_owner[agentId] == address(0)) revert TidakAda();
        return _uri[agentId];
    }

    function ownerOf(uint256 tokenId) public view returns (address o) {
        o = _owner[tokenId];
        if (o == address(0)) revert TidakAda();
    }

    function balanceOf(address o) external view returns (uint256) {
        if (o == address(0)) revert AlamatNol();
        return _balance[o];
    }

    function approve(address to, uint256 tokenId) external {
        address o = ownerOf(tokenId);
        if (msg.sender != o && !_operator[o][msg.sender]) revert BukanPemilik();
        _approved[tokenId] = to;
        emit Approval(o, to, tokenId);
    }

    function getApproved(uint256 tokenId) external view returns (address) {
        ownerOf(tokenId);
        return _approved[tokenId];
    }

    function setApprovalForAll(address operator, bool ok) external {
        _operator[msg.sender][operator] = ok;
        emit ApprovalForAll(msg.sender, operator, ok);
    }

    function isApprovedForAll(address o, address operator) external view returns (bool) {
        return _operator[o][operator];
    }

    function transferFrom(address from, address to, uint256 tokenId) public {
        address o = ownerOf(tokenId);
        if (o != from) revert BukanPemilik();
        if (to == address(0)) revert AlamatNol();
        if (msg.sender != o && _approved[tokenId] != msg.sender && !_operator[o][msg.sender]) revert BukanPemilik();
        delete _approved[tokenId];
        _balance[from] -= 1;
        _balance[to] += 1;
        _owner[tokenId] = to;
        emit Transfer(from, to, tokenId);
    }

    function safeTransferFrom(address from, address to, uint256 tokenId) external {
        transferFrom(from, to, tokenId);
    }

    function safeTransferFrom(address from, address to, uint256 tokenId, bytes calldata) external {
        transferFrom(from, to, tokenId);
    }

    function supportsInterface(bytes4 id) external pure returns (bool) {
        return id == 0x01ffc9a7 // ERC-165
            || id == 0x80ac58cd // ERC-721
            || id == 0x5b5e139f // ERC-721 Metadata
            || id == 0x49064906; // ERC-4906
    }
}
