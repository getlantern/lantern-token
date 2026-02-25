import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { RewardsVault } from "../target/types/rewards_vault";
import { LanternToken } from "../target/types/lantern_token";
import { Keypair, PublicKey, SystemProgram } from "@solana/web3.js";
import {
  TOKEN_2022_PROGRAM_ID,
  ASSOCIATED_TOKEN_PROGRAM_ID,
  getAssociatedTokenAddressSync,
  createAssociatedTokenAccountInstruction,
  getAccount,
} from "@solana/spl-token";
import { expect } from "chai";
import { MerkleTree, computeLeaf } from "./helpers/merkle";
import {
  findMintPda,
  findVaultConfigPda,
  findEpochDistributorPda,
  findClaimStatusPda,
  airdrop,
} from "./helpers/setup";

describe("rewards-vault", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const rewardsProgram = anchor.workspace.RewardsVault as Program<RewardsVault>;
  const tokenProgram = anchor.workspace.LanternToken as Program<LanternToken>;
  const admin = provider.wallet as anchor.Wallet;

  let mintPda: PublicKey;
  let vaultConfigPda: PublicKey;
  let tokenVaultAta: PublicKey;

  // 3 peer claimants
  const peers = [Keypair.generate(), Keypair.generate(), Keypair.generate()];
  const peerAmounts = [
    BigInt(1_000_000_000), // 1 token
    BigInt(2_000_000_000), // 2 tokens
    BigInt(3_000_000_000), // 3 tokens
  ];
  const totalReward =
    peerAmounts[0] + peerAmounts[1] + peerAmounts[2]; // 6 tokens

  let tree: MerkleTree;
  let epochDistributorPda: PublicKey;

  // Emission params: 100 tokens/day, 365 epoch halving, 1 day epochs, 10 epoch claim window
  const baseEmissionPerDay = new anchor.BN(100_000_000_000); // 100 tokens
  const halvingIntervalEpochs = new anchor.BN(365);
  const epochDurationSeconds = new anchor.BN(86400); // 1 day
  const claimWindowEpochs = new anchor.BN(10);

  before(async () => {
    // Fund peer accounts
    for (const peer of peers) {
      await airdrop(provider.connection, peer.publicKey);
    }

    // Set up the mint (should have been done by lantern-token test, but ensure it exists)
    [mintPda] = findMintPda(tokenProgram.programId);
    [vaultConfigPda] = findVaultConfigPda(rewardsProgram.programId);

    const mintAccount = await provider.connection.getAccountInfo(mintPda);
    if (!mintAccount) {
      // Initialize mint if not already done
      await tokenProgram.methods
        .initializeMint(rewardsProgram.programId)
        .accounts({
          admin: admin.publicKey,
          mint: mintPda,
          vaultAuthority: vaultConfigPda,
          tokenProgram: TOKEN_2022_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();
    }

    tokenVaultAta = getAssociatedTokenAddressSync(
      mintPda,
      vaultConfigPda,
      true,
      TOKEN_2022_PROGRAM_ID
    );
  });

  it("initializes the rewards vault", async () => {
    await rewardsProgram.methods
      .initializeVault(
        baseEmissionPerDay,
        halvingIntervalEpochs,
        epochDurationSeconds,
        claimWindowEpochs
      )
      .accounts({
        vaultConfig: vaultConfigPda,
        mint: mintPda,
        tokenVault: tokenVaultAta,
        admin: admin.publicKey,
        tokenProgram: TOKEN_2022_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .rpc();

    const config = await rewardsProgram.account.vaultConfig.fetch(
      vaultConfigPda
    );
    expect(config.admin.toBase58()).to.equal(admin.publicKey.toBase58());
    expect(config.mint.toBase58()).to.equal(mintPda.toBase58());
    expect(config.currentEpoch.toNumber()).to.equal(0);
    expect(config.paused).to.be.false;
  });

  it("submits epoch 0 with merkle root", async () => {
    // Build merkle tree for 3 peers
    const leaves = peers.map((peer, i) =>
      computeLeaf(peer.publicKey.toBuffer(), peerAmounts[i])
    );
    tree = new MerkleTree(leaves);

    [epochDistributorPda] = findEpochDistributorPda(
      rewardsProgram.programId,
      BigInt(0)
    );

    await rewardsProgram.methods
      .submitEpoch(
        new anchor.BN(0),
        [...tree.root],
        new anchor.BN(totalReward.toString()),
        new anchor.BN(3)
      )
      .accounts({
        vaultConfig: vaultConfigPda,
        epochDistributor: epochDistributorPda,
        mint: mintPda,
        tokenVault: tokenVaultAta,
        admin: admin.publicKey,
        tokenProgram: TOKEN_2022_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .rpc();

    const distributor = await rewardsProgram.account.epochDistributor.fetch(
      epochDistributorPda
    );
    expect(distributor.epoch.toNumber()).to.equal(0);
    expect(distributor.totalReward.toString()).to.equal(totalReward.toString());
    expect(distributor.maxNumNodes.toNumber()).to.equal(3);
    expect(distributor.totalAmountClaimed.toNumber()).to.equal(0);
    expect(distributor.numNodesClaimed.toNumber()).to.equal(0);
    expect(distributor.reclaimed).to.be.false;

    // Verify vault epoch advanced
    const config = await rewardsProgram.account.vaultConfig.fetch(
      vaultConfigPda
    );
    expect(config.currentEpoch.toNumber()).to.equal(1);
  });

  it("peers claim their rewards", async () => {
    for (let i = 0; i < peers.length; i++) {
      const peer = peers[i];
      const amount = peerAmounts[i];

      // Create ATA for peer
      const peerAta = getAssociatedTokenAddressSync(
        mintPda,
        peer.publicKey,
        false,
        TOKEN_2022_PROGRAM_ID
      );

      const createAtaIx = createAssociatedTokenAccountInstruction(
        peer.publicKey,
        peerAta,
        peer.publicKey,
        mintPda,
        TOKEN_2022_PROGRAM_ID
      );

      // Find the leaf index in the sorted tree
      const leaf = computeLeaf(peer.publicKey.toBuffer(), amount);
      // Find index by comparing with sorted leaves
      const sortedLeaves = peers
        .map((p, idx) => ({
          leaf: computeLeaf(p.publicKey.toBuffer(), peerAmounts[idx]),
          originalIdx: idx,
        }))
        .sort((a, b) => Buffer.compare(a.leaf, b.leaf));

      const sortedIdx = sortedLeaves.findIndex(
        (s) => Buffer.compare(s.leaf, leaf) === 0
      );

      const proof = tree.proof(sortedIdx);

      const [claimStatusPda] = findClaimStatusPda(
        rewardsProgram.programId,
        peer.publicKey,
        epochDistributorPda
      );

      const tx = new anchor.web3.Transaction().add(createAtaIx);
      tx.add(
        await rewardsProgram.methods
          .claimRewards(
            new anchor.BN(amount.toString()),
            proof.map((p) => [...p])
          )
          .accounts({
            vaultConfig: vaultConfigPda,
            epochDistributor: epochDistributorPda,
            claimStatus: claimStatusPda,
            tokenVault: tokenVaultAta,
            claimantTokenAccount: peerAta,
            mint: mintPda,
            claimant: peer.publicKey,
            tokenProgram: TOKEN_2022_PROGRAM_ID,
            systemProgram: SystemProgram.programId,
          })
          .instruction()
      );

      const sig = await provider.sendAndConfirm(tx, [peer]);

      // Wait for transaction to be finalized
      await provider.connection.confirmTransaction(sig, "confirmed");

      // Verify token balance
      const acctInfo = await provider.connection.getAccountInfo(peerAta, "confirmed");
      expect(acctInfo).to.not.be.null;
      const tokenAccount = await getAccount(
        provider.connection,
        peerAta,
        "confirmed",
        TOKEN_2022_PROGRAM_ID
      );
      expect(tokenAccount.amount.toString()).to.equal(amount.toString());
    }

    // Verify distributor state
    const distributor = await rewardsProgram.account.epochDistributor.fetch(
      epochDistributorPda
    );
    expect(distributor.numNodesClaimed.toNumber()).to.equal(3);
    expect(distributor.totalAmountClaimed.toString()).to.equal(
      totalReward.toString()
    );
  });

  it("rejects double claim", async () => {
    const peer = peers[0];
    const amount = peerAmounts[0];
    const leaf = computeLeaf(peer.publicKey.toBuffer(), amount);

    const sortedLeaves = peers
      .map((p, idx) => ({
        leaf: computeLeaf(p.publicKey.toBuffer(), peerAmounts[idx]),
        originalIdx: idx,
      }))
      .sort((a, b) => Buffer.compare(a.leaf, b.leaf));

    const sortedIdx = sortedLeaves.findIndex(
      (s) => Buffer.compare(s.leaf, leaf) === 0
    );

    const proof = tree.proof(sortedIdx);

    const peerAta = getAssociatedTokenAddressSync(
      mintPda,
      peer.publicKey,
      false,
      TOKEN_2022_PROGRAM_ID
    );

    const [claimStatusPda] = findClaimStatusPda(
      rewardsProgram.programId,
      peer.publicKey,
      epochDistributorPda
    );

    try {
      await rewardsProgram.methods
        .claimRewards(
          new anchor.BN(amount.toString()),
          proof.map((p) => [...p])
        )
        .accounts({
          vaultConfig: vaultConfigPda,
          epochDistributor: epochDistributorPda,
          claimStatus: claimStatusPda,
          tokenVault: tokenVaultAta,
          claimantTokenAccount: peerAta,
          mint: mintPda,
          claimant: peer.publicKey,
          tokenProgram: TOKEN_2022_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .signers([peer])
        .rpc();
      expect.fail("should have failed");
    } catch (e: any) {
      // ClaimStatus PDA already exists, so init will fail
      expect(e.toString()).to.contain("already in use");
    }
  });

  it("rejects invalid merkle proof", async () => {
    const fakePeer = Keypair.generate();
    await airdrop(provider.connection, fakePeer.publicKey);

    const fakeAta = getAssociatedTokenAddressSync(
      mintPda,
      fakePeer.publicKey,
      false,
      TOKEN_2022_PROGRAM_ID
    );

    const createAtaIx = createAssociatedTokenAccountInstruction(
      fakePeer.publicKey,
      fakeAta,
      fakePeer.publicKey,
      mintPda,
      TOKEN_2022_PROGRAM_ID
    );

    const [claimStatusPda] = findClaimStatusPda(
      rewardsProgram.programId,
      fakePeer.publicKey,
      epochDistributorPda
    );

    // Use a valid proof from peer 0 but with the fake peer as claimant
    const proof = tree.proof(0);

    const tx = new anchor.web3.Transaction().add(createAtaIx);
    tx.add(
      await rewardsProgram.methods
        .claimRewards(
          new anchor.BN(peerAmounts[0].toString()),
          proof.map((p) => [...p])
        )
        .accounts({
          vaultConfig: vaultConfigPda,
          epochDistributor: epochDistributorPda,
          claimStatus: claimStatusPda,
          tokenVault: tokenVaultAta,
          claimantTokenAccount: fakeAta,
          mint: mintPda,
          claimant: fakePeer.publicKey,
          tokenProgram: TOKEN_2022_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .instruction()
    );

    try {
      await provider.sendAndConfirm(tx, [fakePeer]);
      expect.fail("should have failed");
    } catch (e: any) {
      expect(e.toString()).to.contain("InvalidMerkleProof");
    }
  });

  it("rejects emission cap exceeded", async () => {
    // Try to submit epoch 1 with more than the max emission
    const [epochPda] = findEpochDistributorPda(
      rewardsProgram.programId,
      BigInt(1)
    );

    // Max emission = base_emission_per_day * epoch_seconds / 86400 = 100 tokens for 1 day epoch
    const tooMuch = new anchor.BN("200000000000"); // 200 tokens > 100 cap

    try {
      await rewardsProgram.methods
        .submitEpoch(
          new anchor.BN(1),
          [...Buffer.alloc(32, 0xff)],
          tooMuch,
          new anchor.BN(1)
        )
        .accounts({
          vaultConfig: vaultConfigPda,
          epochDistributor: epochPda,
          mint: mintPda,
          tokenVault: tokenVaultAta,
          admin: admin.publicKey,
          tokenProgram: TOKEN_2022_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .rpc();
      expect.fail("should have failed");
    } catch (e: any) {
      expect(e.error.errorCode.code).to.equal("EmissionCapExceeded");
    }
  });
});
