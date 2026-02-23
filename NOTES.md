# Implementation Notes: Solana Programs (Workstream 1)

Research findings on frameworks, tooling, and reference implementations for building the LANTERN token programs on Solana.

## Anchor Framework

**Anchor v0.32.1** is the current stable release, with 1.0 release candidates (rc.1 Dec 2025, rc.2 Jan 2026) in progress. It remains the dominant framework for Solana program development.

What it provides:
- Account validation via declarative `#[account]` and `#[derive(Accounts)]` macros
- Borsh serialization with automatic 8-byte account discriminators
- IDL generation for automatic TypeScript/Rust client codegen
- CLI for init, build, test, deploy
- CPI helpers via `declare_program!` macro

Known gotchas:
- Account size is fixed at creation (plan PDA sizes upfront or use `realloc`)
- Anchor does NOT refresh deserialized accounts after CPI -- must manually `reload()`
- IDL system was rewritten in v0.30; migration from older versions requires `idl-build` feature
- Some compute unit overhead vs raw programs (Pinocchio claims 84% CU savings)

Alternatives:
- **Pinocchio** -- zero-dependency, zero-copy, 84% CU savings, but no guardrails. Good for optimizing hot paths later.
- **Steel** -- middle ground between Anchor and raw Solana. Individual components can be used a la carte.
- **Seahorse** -- Python-to-Anchor compiler. Prototyping only, not production.

**Recommendation:** Start with Anchor. Optimize hot paths with Pinocchio later if CU costs become an issue at scale.

Repo: https://github.com/solana-foundation/anchor

## Token Standard: Token-2022 (SPL Token Extensions)

For a new project in 2025/2026, **Token-2022 is the right choice** over classic SPL Token. Major wallets (Phantom, Backpack) and DEXs (Jupiter, Raydium) now support it.

Relevant extensions for LANTERN:

| Extension | Use Case |
|-----------|----------|
| **Permanent Delegate** | Authority can burn from any token account -- enables protocol-level slashing |
| **Transfer Hook** | CPI on every transfer for custom logic (compliance, registry validation, reward tracking) |
| **Metadata Pointer** | Embed metadata directly in mint account, no Metaplex dependency |
| **Transfer Fees** | Protocol-level fee on every transfer (burn-on-transfer or treasury) |

Docs: https://solana.com/solutions/token-extensions

## Key Reference Implementations

### Merkle Reward Distribution: Fork Jito's Distributor

**This is the single most important shortcut.** Jito's merkle distributor is a battle-tested, production program that does almost exactly what the LANTERN rewards vault needs:

- Off-chain authority computes Merkle tree of rewards
- Submits only the root hash on-chain
- Users claim with Merkle proofs
- Supports both unlocked and linearly-vesting tokens

Fork it, adapt it for epoch-based bandwidth rewards instead of airdrops.

Repo: https://github.com/jito-foundation/distributor

Other distributor implementations for reference:
- https://github.com/saber-hq/merkle-distributor (original Solana implementation)
- https://github.com/eq-lab/solana-rewards-distributor

### Staking: Reference vetoken

Vote-escrow staking with Token-2022 support. Close to what LANTERN's trust-tier staking needs (stake to unlock higher tiers, slashable).

Repo: https://github.com/me-foundation/vetoken

### Token Vesting

For team/foundation vesting schedules:
- https://github.com/Bonfida/token-vesting (classic, widely referenced)
- https://github.com/shorthusk/shorthusk-vesting (Anchor 0.31.1, linear release + cliff, batch init, pause/unpause)

### Registry / Identity

No off-the-shelf DePIN device registry exists. Build custom using Anchor PDAs keyed by Ed25519 public key. This is the simplest of the four programs. Pattern is similar to how Helium manages hotspot identities.

## Go Oracle: solana-go

The oracle service (Go) can interact with Solana via **gagliardetto/solana-go**:
- Full JSON RPC client
- WebSocket subscriptions
- Transaction building, signing, sending
- System program, SPL Token, and Associated Token Account instructions

The catch: **no automatic Go client codegen from Anchor IDLs**. TypeScript and Rust get auto-generated clients; Go requires manually constructing instructions using the IDL's discriminators and Borsh encoding. Doable but more work than the TS/Rust experience.

Codegen exists for other languages:
- **TypeScript:** automatic via `anchor build`
- **Rust:** via `declare_program!` macro
- **Go:** manual instruction construction required

Repo: https://github.com/gagliardetto/solana-go

## Testing: LiteSVM

**LiteSVM** via `anchor-litesvm` is the current best practice:
- 25x faster than the old TypeScript Anchor test setup
- Runs in-process without an external validator
- Supports time-travel testing (manipulate `Clock` sysvar -- critical for testing emission schedules, vesting, staking lockups)
- Provides `create_funded_account`, `create_token_mint` helpers

Use `solana-test-validator` only for end-to-end tests that need real RPC behavior or mainnet state forking.

Repos:
- https://github.com/LiteSVM/litesvm
- Docs: https://www.anchor-lang.com/docs/testing/litesvm

## Security

### Automated Tools

| Tool | Type | Notes |
|------|------|-------|
| **sec3 X-ray** | Static analysis | 40+ vulnerability types, GitHub CI integration, free tier |
| **Trident** (Ackee) | Fuzz testing | Anchor-compatible fuzzer |
| **cargo-audit / clippy** | Dependency audit + lint | Standard Rust, always in CI |

### Common Vulnerabilities and Anchor Mitigations

| Vulnerability | Anchor Mitigation |
|---------------|-------------------|
| Missing signer check | `Signer<'info>` type enforces automatically |
| Missing owner check | `Account<'info, T>` verifies program ownership |
| Account type confusion | 8-byte discriminator + `Account<T>` typing |
| Integer overflow | Set `overflow-checks = true` in Cargo.toml |
| Stale data after CPI | **NOT mitigated** -- must manually `reload()` |
| PDA seed collision | Use unique, specific seeds with discriminating fields |
| Reinitialization | `init` constraint checks discriminator |
| Closing accounts | `close` constraint zeros data and transfers lamports |

Critical Cargo.toml setting:
```toml
[profile.release]
overflow-checks = true
```

### Audit Firms (Solana-specialist)

| Firm | Notes |
|------|-------|
| **OtterSec** | Largest Solana auditor, $36.8B+ TVL secured |
| **Neodyme** | Deep Rust/Solana expertise, called in for Solana Foundation critical patches |
| **Sec3** | Built X-ray/Soteria, embedded in Solana governance |
| **Halborn** | Full-stack security, strong Rust team |

### Upgrade Management: Squads Multisig

Squads Protocol is the standard for program upgrade authority on Solana ($10B+ in value secured). Formally verified.

Pattern:
1. Deploy with developer wallet as authority during development
2. Transfer authority to Squads multisig (M-of-N) before mainnet
3. All upgrades require M-of-N signatures
4. Optionally make immutable after stabilization

Repo: https://github.com/Squads-Protocol/v4

## DePIN on Solana: Resources

There is no single "DePIN starter kit" but Solana provides a comprehensive guide:

**Solana DePIN Quickstart Guide:** https://solana.com/developers/guides/depin/getting-started

Covers token minting, claims-based reward distribution, staking, proof-of-contribution oracles, state compression (Helium minted 991K hotspot NFTs for ~$113 using compressed NFTs), and governance.

Reference DePIN projects on Solana:
- **Helium** -- IoT/5G, compressed NFTs for device identity, oracle rewards
- **Grass** -- Bandwidth sharing, 3M+ users, epoch-based rewards (closest analog to LANTERN)
- **Hivemapper** -- Dashcam mapping, HONEY token
- **Render** -- GPU compute

## Practical Implementation Path

1. **Fork Jito's distributor** for the rewards vault -- it's 60% of the work already done
2. **Reference vetoken** for trust-tier staking with slashing
3. **Use Token-2022** with Permanent Delegate extension for protocol-level slashing
4. **Build the peer registry custom** -- simplest program, PDAs keyed by Ed25519 pubkey
5. **Write the Go oracle** with `gagliardetto/solana-go`, manually constructing Anchor instructions from the IDL
6. **sec3 X-ray in CI** from day one, budget for OtterSec or Neodyme audit before mainnet
7. **Squads multisig** as upgrade authority before any mainnet deployment
