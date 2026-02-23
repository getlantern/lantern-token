# Lantern Token: Bandwidth Compensation for Unbounded

## Overview

This document describes the architecture for compensating volunteer peers in Lantern's [unbounded](https://github.com/getlantern/unbounded) network. Peers in uncensored regions donate their IP address, CPU, memory, and bandwidth to help censored users access the open internet. This system introduces cryptocurrency-based compensation to incentivize participation and scale the network.

## Design Principles

1. **Stablecoins first, governance token later.** Pay peers in USDC to avoid the cold-start valuation problem that killed Orchid. Introduce a LANTERN governance token only after the compensation economics are proven.
2. **The censored user is the primary verifier.** They have no incentive to lie about bandwidth received -- they want real service. Leverage this asymmetry.
3. **Spot-check sampling, not universal proof.** Route a random fraction of traffic through the egress server for ground-truth measurement. The peer can't predict which connections are sampled.
4. **Progressive decentralization.** Start with Lantern-operated infrastructure (oracle, egress verifiers) and decentralize over time.
5. **Make cheating economically irrational.** Staking + slashing + graduated trust make Sybil attacks unprofitable.

## Current Architecture (Unbounded Today)

```
                        ┌──────────────┐
                        │   Freddie    │
                        │  (Discovery/ │
                        │  Signaling)  │
                        └──────┬───────┘
                          HTTP │ signaling
                    ┌──────────┴──────────┐
                    │                     │
             ┌──────┴──────┐       ┌──────┴──────┐
             │  Censored   │       │   Widget    │
             │   User      │       │   Peer      │
             │  (Desktop)  │       │ (Uncensored)│
             └──────┬──────┘       └──────┬──────┘
                    │                     │
                    │    WebRTC           │  WebSocket
                    │    DataChannel      │
                    └─────────────────────┘
                                          │
                                   ┌──────┴──────┐
                                   │   Egress    │
                                   │   Server    │
                                   └──────┬──────┘
                                          │
                                          │  QUIC / TCP
                                          ▼
                                   ┌─────────────┐
                                   │ Destination  │
                                   │    Site      │
                                   └─────────────┘
```

**Key properties of the current system:**
- Freddie is a stateless signaling relay that matches censored users with volunteer peers
- All traffic flows through a Lantern-operated egress server, which already meters `ingress-bytes` per session via OpenTelemetry
- Peers are identified only by session UUID -- no cryptographic identity
- No incentive, reputation, or accounting system exists
- QUIC connection migration (Turbo Tunnel) maintains state across ephemeral WebSocket paths

## Proposed Architecture

### Phase 1: Egress-Verified Compensation

Ship first. Works with the existing architecture, no direct-to-destination routing needed.

```
                        ┌──────────────┐
                        │   Freddie    │
                        │  + Wallet    │
                        │  Registration│
                        └──────┬───────┘
                               │
                    ┌──────────┴──────────┐
                    │                     │
             ┌──────┴──────┐       ┌──────┴──────┐
             │  Censored   │       │   Widget    │
             │   User      │       │   Peer      │
             │             │       │  + Ed25519  │
             │             │       │  + Wallet   │
             └──────┬──────┘       └──────┬──────┘
                    │    WebRTC           │  WebSocket
                    └─────────────────────┘
                                          │
                                   ┌──────┴──────┐
                                   │   Egress    │
                                   │   Server    │
                                   │ + Per-Peer  │
                                   │  Bandwidth  │
                                   │  Accounting │
                                   └──────┬──────┘
                                          │
                         ┌────────────────┤
                         │                │
                         ▼                ▼
                  ┌─────────────┐  ┌─────────────┐
                  │   Reward    │  │ Destination  │
                  │   Oracle    │  │    Site      │
                  └──────┬──────┘  └─────────────┘
                         │
                         ▼
                  ┌─────────────┐
                  │  Base L2    │
                  │  (USDC      │
                  │  Settlement)│
                  └─────────────┘
```

**What changes from today:**
1. **Peer cryptographic identity**: Peers generate Ed25519 key pairs and register a Base L2 wallet address during Freddie signaling
2. **Per-peer bandwidth attribution**: Egress server attributes `ingress-bytes` to the forwarding peer (not just the consumer session)
3. **Reward oracle**: Reads egress telemetry, tallies bandwidth per peer per epoch, distributes USDC on Base
4. **Epoch-based settlement**: Every hour (or day), the oracle submits a batch settlement transaction to the payment contract on Base

**Reward calculation:**
```
peer_reward = base_rate_per_GB
            * bytes_relayed
            * uptime_multiplier        (0.0 - 1.0, based on availability)
            * geo_diversity_multiplier  (1.0 - 3.0, higher for underserved regions)
            * connection_quality_factor (0.5 - 1.0, penalizes excessive drops)
```

### Phase 2: Hybrid Direct + Spot-Check Verification

When direct-to-destination routing is implemented in unbounded.

```
                        ┌──────────────┐
                        │   Freddie    │
                        │  + Routing   │
                        │  Directives  │
                        └──────┬───────┘
                               │
                    ┌──────────┴──────────┐
                    │                     │
             ┌──────┴──────┐       ┌──────┴──────┐
             │  Censored   │       │   Widget    │
             │   User      │       │   Peer      │
             │  + Receipt  │       │  + Ed25519  │
             │    Signing  │       │  + Staking  │
             └──────┬──────┘       └──────┬──────┘
                    │    WebRTC           │
                    └─────────────────────┤
                                          │
                         ┌────────────────┼────────────────┐
                         │                │                │
                    (sampled)        (direct)         (direct)
                         │                │                │
                         ▼                ▼                ▼
                  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐
                  │   Egress    │  │ Destination  │  │ Destination  │
                  │   Server    │  │   Site A     │  │   Site B     │
                  │ (Verifier)  │  └─────────────┘  └─────────────┘
                  └──────┬──────┘
                         │
                  ┌──────┴──────┐
                  │   Reward    │◄─── Signed bandwidth receipts
                  │   Oracle    │     from censored clients
                  └──────┬──────┘
                         │
                  ┌──────┴──────┐
                  │  Base L2    │
                  │  Payment    │
                  │  Contract   │
                  └─────────────┘
```

**The spot-check sampling protocol:**

1. Freddie includes a **routing directive** with each connection assignment. The directive specifies whether this connection should be routed through the egress server (sampled) or directly (unsampled). The sampling decision is made server-side and is opaque to the peer.

2. For **sampled connections**, the egress server independently measures bandwidth and reports to the oracle. This provides ground truth.

3. For **direct connections**, the censored client sends **signed bandwidth receipts** to the oracle, attesting to bytes received from the peer.

4. The oracle **cross-validates**: if sampled traffic shows the peer relays 5 MB/hr but the peer claims 500 MB/hr of direct traffic, the discrepancy triggers investigation.

5. **The peer cannot distinguish sampled from direct connections** because:
   - The censored client initiates all connections identically via WebRTC
   - Sampled connections use end-to-end encryption to the egress server -- the peer sees opaque bytes regardless of destination
   - The sampling decision is made by Freddie and communicated only to the client

**Graduated trust model:**

```
┌─────────────────────────────────────────────────────────┐
│                    TRUST TIERS                           │
├──────────┬──────────────┬──────────────┬────────────────┤
│  Tier    │ Sample Rate  │ Requirement  │ Stake Required │
├──────────┼──────────────┼──────────────┼────────────────┤
│  New     │    100%      │ Registration │     None       │
│  Bronze  │     50%      │ 7+ days      │     None       │
│  Silver  │     20%      │ 30+ days     │   100 LANTERN  │
│  Gold    │     10%      │ 90+ days     │   500 LANTERN  │
│  Platinum│      5%      │ 180+ days    │  1000 LANTERN  │
└──────────┴──────────────┴──────────────┴────────────────┘

Lower sampling = less overhead for the peer = higher effective earnings.
Cheating resets trust tier to New and slashes stake.
```

### Phase 3: Decentralized Verification

Long-term architecture with multiple verifiers and on-chain governance.

```
                        ┌──────────────┐
                        │   Freddie    │
                        │  (Multiple   │
                        │  Instances)  │
                        └──────┬───────┘
                               │
                    ┌──────────┴──────────┐
                    │                     │
             ┌──────┴──────┐       ┌──────┴──────┐
             │  Censored   │       │   Widget    │
             │   Users     │       │   Peers     │
             └──────┬──────┘       └──────┬──────┘
                    │    WebRTC           │
                    └─────────────────────┤
                                          │
                    ┌─────────────────────┼─────────────────────┐
                    │                     │                     │
                    ▼                     ▼                     ▼
             ┌─────────────┐       ┌─────────────┐      ┌─────────────┐
             │  Verifier   │       │  Verifier   │      │ Destination  │
             │  Node 1     │       │  Node 2     │      │    Sites     │
             │ (Egress)    │       │ (Egress)    │      └─────────────┘
             └──────┬──────┘       └──────┬──────┘
                    │                     │
                    └──────────┬──────────┘
                               │
                        ┌──────┴──────┐
                        │  On-Chain   │
                        │  Oracle     │
                        │  Contract   │
                        └──────┬──────┘
                               │
                    ┌──────────┴──────────┐
                    │                     │
             ┌──────┴──────┐       ┌──────┴──────┐
             │  LANTERN    │       │  USDC       │
             │  Governance │       │  Payment    │
             │  Contract   │       │  Contract   │
             └─────────────┘       └─────────────┘
```

**Phase 3 additions:**
- Multiple independent verifier nodes (replacing single egress server) run by different operators
- On-chain oracle aggregates reports from multiple verifiers using median/threshold consensus
- LANTERN token governs: emission rates, geographic multipliers, trust tier parameters, verifier set
- Cross-peer verification: peers spot-check each other (similar to Helium's witness model but for bandwidth throughput)

## Anti-Gaming Architecture

### Threat Model

| Attack | Description | Severity |
|--------|-------------|----------|
| **Sybil peers** | Attacker runs many fake peer identities to multiply rewards | High |
| **Fake clients** | Attacker creates fake "censored users" to generate fabricated bandwidth receipts | High |
| **Peer-client collusion** | A peer and a fake client cooperate to inflate bandwidth claims | High |
| **Bandwidth inflation** | Peer claims more bandwidth than actually relayed | Medium |
| **Free-riding** | Peer registers but provides minimal/degraded service | Medium |
| **Exit scam** | Peer builds trust then exploits it to claim unearned rewards | Medium |

### Defense Layers

```
┌─────────────────────────────────────────────────────────────┐
│                    DEFENSE IN DEPTH                          │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│  Layer 1: IDENTITY                                          │
│  ├── Ed25519 peer identity keys                             │
│  ├── Lantern account authentication for censored users      │
│  ├── Geolocation verification (Freddie sees client IP)      │
│  └── Residential IP scoring (MaxMind/IP2Location)           │
│                                                             │
│  Layer 2: MEASUREMENT                                       │
│  ├── Egress server bandwidth metering (ground truth)        │
│  ├── Signed client bandwidth receipts                       │
│  ├── Random spot-check sampling (unpredictable to peer)     │
│  └── Cross-validation of sampled vs. claimed bandwidth      │
│                                                             │
│  Layer 3: ECONOMICS                                         │
│  ├── Staking requirement for higher trust tiers             │
│  ├── Slashing for detected fraud                            │
│  ├── Graduated trust (months to build, instant to lose)     │
│  └── Per-client rate limiting on attestable bandwidth       │
│                                                             │
│  Layer 4: PLAUSIBILITY                                      │
│  ├── Bandwidth plausibility model (connection type/region)  │
│  ├── Traffic pattern analysis (real browsing is bursty)     │
│  ├── Temporal consistency checks (24/7 claims from          │
│  │   residential IPs are suspicious)                        │
│  └── Multi-client cross-referencing per peer                │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### Slashing Economics

For cheating to be irrational, the expected loss must exceed the expected gain:

```
P_detect * slash_penalty > (1 - P_detect) * reward_from_cheating

With 10% sampling rate and 20x slashing multiplier:
  0.10 * 20R > 0.90 * R
  2.0R > 0.9R   ← cheating is clearly irrational

With 5% sampling rate and 40x slashing multiplier:
  0.05 * 40R > 0.95 * R
  2.0R > 0.95R  ← still irrational
```

The sampling rate can decrease as trust increases, as long as the slashing multiplier compensates.

## Payment Architecture

### Off-Chain Payment Channels

No blockchain is cheap enough for per-megabyte payments. The system uses off-chain accounting with periodic on-chain settlement.

```
┌──────────────────────────────────────────────────────┐
│                 PAYMENT FLOW                          │
│                                                      │
│  1. Client sends bandwidth receipts to oracle        │
│     (off-chain, signed, batched)                     │
│                                                      │
│  2. Egress server sends verification reports         │
│     (off-chain, from OTel metrics)                   │
│                                                      │
│  3. Oracle reconciles and computes rewards per epoch  │
│     (off-chain computation)                          │
│                                                      │
│  4. Oracle submits batch settlement to Base L2       │
│     (single on-chain tx per epoch, Merkle root       │
│      of all peer rewards)                            │
│                                                      │
│  5. Peers claim rewards from payment contract        │
│     (on-chain, Merkle proof)                         │
│                                                      │
│  Settlement frequency: hourly or daily               │
│  On-chain cost: ~$0.01-0.05 per settlement batch     │
│  Peer claim cost: ~$0.001 per claim                  │
│                                                      │
└──────────────────────────────────────────────────────┘
```

### Smart Contract Design (Base L2)

```
┌─────────────────────┐     ┌─────────────────────┐
│  PaymentPool.sol    │     │  LanternToken.sol   │
│                     │     │  (Phase 2+)         │
│  - deposit(USDC)    │     │                     │
│  - submitEpoch(     │     │  - ERC-20           │
│      merkleRoot,    │     │  - stake(amount)    │
│      totalReward)   │     │  - unstake(amount)  │
│  - claim(proof,     │     │  - slash(peer,      │
│      amount)        │     │      amount,        │
│  - getEpoch(id)     │     │      evidence)      │
│                     │     │  - delegate(to)     │
└─────────────────────┘     └─────────────────────┘
          │                           │
          └───────────┬───────────────┘
                      │
               ┌──────┴──────┐
               │  Registry   │
               │  .sol       │
               │             │
               │  - register(│
               │    pubkey,  │
               │    wallet)  │
               │  - trustTier│
               │    (peer)   │
               │  - sampling │
               │    Rate     │
               │    (peer)   │
               └─────────────┘
```

### Merkle-Based Batch Settlement

Each epoch, the oracle computes a Merkle tree of rewards:

```
                    Root Hash
                   /         \
              H(AB)           H(CD)
             /     \         /     \
          H(A)    H(B)    H(C)    H(D)
           │       │       │       │
        Peer A  Peer B  Peer C  Peer D
        0.50    1.20    0.03    0.75
        USDC    USDC    USDC    USDC
```

- Oracle submits only the root hash on-chain (one tx per epoch)
- Each peer submits a Merkle proof to claim their specific reward
- This scales to thousands of peers per epoch with minimal on-chain cost

## Signed Bandwidth Receipts

### Receipt Format

```
BandwidthReceipt {
    version:      uint8           // Protocol version
    peer_id:      [32]byte        // Peer's Ed25519 public key
    session_id:   [16]byte        // Connection session UUID
    client_id:    [32]byte        // Client's Ed25519 public key
    bytes_down:   uint64          // Bytes received by client from peer
    bytes_up:     uint64          // Bytes sent by client through peer
    timestamp:    uint64          // Unix timestamp (seconds)
    window:       uint32          // Measurement window (seconds)
    signature:    [64]byte        // Client's Ed25519 signature over all above fields
}
```

### Receipt Flow

```
Censored Client                    Widget Peer                    Oracle
      │                                │                            │
      │◄────── data (N bytes) ────────│                            │
      │                                │                            │
      │  [every 60s or 1MB]            │                            │
      │                                │                            │
      ├── sign(receipt{N bytes}) ─────►│                            │
      │                                │── forward(receipt) ───────►│
      │                                │                            │
      │   ... more data transfer ...   │                            │
      │                                │                            │
      ├── sign(receipt{M bytes}) ─────►│                            │
      │                                │── forward(receipt) ───────►│
      │                                │                            │
      │                                │                     ┌──────┴──────┐
      │                                │                     │ Reconcile   │
      │                                │                     │ with egress │
      │                                │                     │ spot-check  │
      │                                │                     │ data        │
      │                                │                     └──────┬──────┘
      │                                │                            │
      │                                │                     Settlement
```

## Chain Selection Rationale

### Why Base (Coinbase L2)

| Requirement | How Base Meets It |
|-------------|-------------------|
| **Peers can cash out to fiat** | Coinbase native integration -- USDC on Base to bank account with minimal friction |
| **Low settlement cost** | ~$0.001 per transaction post-EIP-4844 |
| **Smart contract capability** | Full EVM -- Solidity, Foundry, OpenZeppelin |
| **Bridge ecosystem** | Largest in crypto -- Across, Stargate, LayerZero all support Base |
| **DeFi composability** | Uniswap, Aave, etc. deployed on Base for future LANTERN token liquidity |
| **Developer tooling** | Best-in-class -- Hardhat, Foundry, Tenderly, etc. |

### Why Not Other Chains

| Chain | Reason Against |
|-------|---------------|
| **Ethereum L1** | $1-50+ per tx -- far too expensive for bandwidth micropayments |
| **Solana** | Fast and cheap but Rust programming model mismatches Go codebase; no Coinbase-native fiat off-ramp |
| **Cosmos app-chain** | Go-native (great language match) but severe cash-out problem -- hard for peers to convert to fiat |
| **Polygon** | Technically viable but losing ecosystem momentum vs Base/Arbitrum |
| **Arbitrum** | Strong alternative to Base; lacks the Coinbase fiat integration advantage |

## Token Economics

### Phase 1: USDC Only

```
Lantern Treasury ──► PaymentPool contract ──► Peer wallets (USDC)

No token. No speculation. Pure utility payments.
Peers earn USDC proportional to verified bandwidth.
```

### Phase 2: LANTERN Governance Token

Introduced after Phase 1 economics are proven:

```
LANTERN Token Uses:
├── Staking: Required for Silver/Gold/Platinum trust tiers
│   └── Higher tiers = lower sampling overhead = higher effective earnings
├── Slashing: Stake destroyed if fraud detected
├── Governance: Vote on emission rates, geo multipliers, trust parameters
└── Delegation: Token holders delegate to trusted peers (like Nym's model)
```

**Supply and distribution (illustrative):**

```
Total Supply: 1,000,000,000 LANTERN
├── 40% Peer Rewards Pool     (vested over 10 years, decreasing emission)
├── 20% Lantern Foundation    (4-year vest, 1-year cliff)
├── 15% Development Fund      (governed by token holders)
├── 15% Early Contributors    (4-year vest, 1-year cliff)
└── 10% Ecosystem Grants      (for verifier operators, tooling, integrations)
```

## Lessons from Prior Art

| Project | What Worked | What Failed | Lesson for Lantern |
|---------|-------------|-------------|-------------------|
| **Filecoin** | zk-SNARK proofs are unforgeable | Junk data problem; sealing too expensive for small operators | Cryptographic proofs work for static resources (storage) but bandwidth is ephemeral |
| **Orchid** | Probabilistic nanopayments are elegant and cheap | Cold-start token valuation death spiral; low adoption | Start with stablecoins, not a speculative token |
| **Mysterium** | Payment channels + Quality Oracle is practical | Subsidy-dependent; centralized components | Subsidize based on verified transfer, not uptime alone |
| **Helium** | Massive deployment; novel PoC concept | 30-50% of rewards went to gamers; GPS/RF spoofing rampant | Physical-world proofs are inherently weak; spot-checking via trusted infrastructure is stronger |
| **Nym** | Coconut credentials separate payment from usage identity | Network monitor is partially centralized; can be gamed | Active probing works but sophisticated operators can detect test traffic |
| **Tor** | Volunteer model avoids economic attack surface | Perpetual bandwidth shortage; geographic concentration | Compensation changes who participates -- design for economically rational operators |

## Implementation Roadmap

### Phase 1: Egress-Verified Compensation (Months 1-3)

- [ ] Add Ed25519 peer identity keys to widget/peer signaling
- [ ] Instrument per-peer bandwidth attribution in egress server
- [ ] Build reward oracle (reads OTel metrics, computes rewards)
- [ ] Deploy PaymentPool contract on Base
- [ ] Add wallet registration to Freddie signaling flow
- [ ] Implement epoch-based Merkle settlement
- [ ] Build peer dashboard (earnings, bandwidth stats)

### Phase 2: Direct Routing + Spot-Check (Months 4-8)

- [ ] Implement direct-to-destination routing in unbounded (PathAssertion-based)
- [ ] Add signed bandwidth receipt protocol to client/peer
- [ ] Build spot-check sampling into Freddie routing directives
- [ ] Implement graduated trust tier system
- [ ] Deploy Registry contract with trust tier tracking
- [ ] Add residential IP scoring to peer registration
- [ ] Build plausibility checking in the oracle

### Phase 3: Token + Decentralization (Months 9-15)

- [ ] Design and audit LANTERN token contract
- [ ] Implement staking/slashing mechanism
- [ ] Deploy multiple independent verifier nodes
- [ ] Build on-chain oracle with multi-verifier consensus
- [ ] Implement governance (emission rates, parameters)
- [ ] Launch LANTERN token
- [ ] Enable delegation

## Open Questions

1. **Subsidy budget**: How much USDC per month should Lantern allocate for Phase 1 peer rewards? This determines the base rate per GB and thus the attractiveness of participating.

2. **Geographic multiplier calibration**: Which regions are most underserved? How much premium should peers in those regions earn?

3. **Privacy of bandwidth receipts**: Should receipts use blind signatures or Coconut credentials (like Nym) to prevent the oracle from linking censored user identities to their browsing patterns?

4. **Regulatory classification**: Does paying peers in USDC for bandwidth create any money transmission or securities concerns? Needs legal review.

5. **Widget vs. desktop peer**: Should browser-based widgets (ephemeral, lower bandwidth) be compensated differently than desktop peers (persistent, higher bandwidth)?

6. **Minimum payout threshold**: What's the minimum accumulated reward before a peer can claim? (To avoid dust transactions on Base.)
