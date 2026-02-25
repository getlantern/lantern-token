import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { PeerRegistry } from "../target/types/peer_registry";
import { Keypair, PublicKey } from "@solana/web3.js";
import { expect } from "chai";
import {
  findPeerRecordPda,
  findRegistryConfigPda,
  airdrop,
} from "./helpers/setup";

describe("peer-registry", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.PeerRegistry as Program<PeerRegistry>;
  const admin = provider.wallet as anchor.Wallet;

  const peerPubkey = Buffer.alloc(32);
  peerPubkey.fill(0xab);

  const walletKeypair = Keypair.generate();

  let registryConfigPda: PublicKey;

  before(async () => {
    [registryConfigPda] = findRegistryConfigPda(program.programId);
  });

  it("initializes the registry config", async () => {
    await program.methods
      .initializeRegistry()
      .accounts({
        registryConfig: registryConfigPda,
        admin: admin.publicKey,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    const config = await program.account.registryConfig.fetch(
      registryConfigPda
    );
    expect(config.admin.toBase58()).to.equal(admin.publicKey.toBase58());
  });

  it("registers a peer", async () => {
    const [peerRecordPda] = findPeerRecordPda(program.programId, peerPubkey);

    await program.methods
      .registerPeer([...peerPubkey], walletKeypair.publicKey)
      .accounts({
        peerRecord: peerRecordPda,
        registryConfig: registryConfigPda,
        admin: admin.publicKey,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    const record = await program.account.peerRecord.fetch(peerRecordPda);
    expect(Buffer.from(record.peerPubkey)).to.deep.equal(peerPubkey);
    expect(record.wallet.toBase58()).to.equal(walletKeypair.publicKey.toBase58());
    expect(record.trustTier).to.equal(0);
    expect(record.isActive).to.be.true;
    expect(record.admin.toBase58()).to.equal(admin.publicKey.toBase58());
    expect(record.cumulativeBandwidth.toNumber()).to.equal(0);
  });

  it("updates wallet (signed by current wallet owner)", async () => {
    const [peerRecordPda] = findPeerRecordPda(program.programId, peerPubkey);
    const newWallet = Keypair.generate();

    await airdrop(provider.connection, walletKeypair.publicKey, 1e9);

    await program.methods
      .updateWallet(newWallet.publicKey)
      .accounts({
        peerRecord: peerRecordPda,
        currentWallet: walletKeypair.publicKey,
      })
      .signers([walletKeypair])
      .rpc();

    const record = await program.account.peerRecord.fetch(peerRecordPda);
    expect(record.wallet.toBase58()).to.equal(newWallet.publicKey.toBase58());
  });

  it("updates trust tier (admin only)", async () => {
    const [peerRecordPda] = findPeerRecordPda(program.programId, peerPubkey);

    await program.methods
      .updateTrustTier(3)
      .accounts({
        peerRecord: peerRecordPda,
        registryConfig: registryConfigPda,
        admin: admin.publicKey,
      })
      .rpc();

    const record = await program.account.peerRecord.fetch(peerRecordPda);
    expect(record.trustTier).to.equal(3);
  });

  it("rejects invalid trust tier (>4)", async () => {
    const [peerRecordPda] = findPeerRecordPda(program.programId, peerPubkey);

    try {
      await program.methods
        .updateTrustTier(5)
        .accounts({
          peerRecord: peerRecordPda,
          registryConfig: registryConfigPda,
          admin: admin.publicKey,
        })
        .rpc();
      expect.fail("should have failed");
    } catch (e: any) {
      expect(e.error.errorCode.code).to.equal("InvalidTrustTier");
    }
  });

  it("rejects unauthorized wallet update", async () => {
    const [peerRecordPda] = findPeerRecordPda(program.programId, peerPubkey);
    const imposter = Keypair.generate();
    await airdrop(provider.connection, imposter.publicKey, 1e9);

    try {
      await program.methods
        .updateWallet(Keypair.generate().publicKey)
        .accounts({
          peerRecord: peerRecordPda,
          currentWallet: imposter.publicKey,
        })
        .signers([imposter])
        .rpc();
      expect.fail("should have failed");
    } catch (e: any) {
      expect(e.toString()).to.contain("UnauthorizedWallet");
    }
  });
});
