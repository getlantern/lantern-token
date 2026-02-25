import * as anchor from "@coral-xyz/anchor";
import { PublicKey, Keypair, SystemProgram } from "@solana/web3.js";
import {
  TOKEN_2022_PROGRAM_ID,
  ASSOCIATED_TOKEN_PROGRAM_ID,
  getAssociatedTokenAddressSync,
} from "@solana/spl-token";

export const TOKEN_PROGRAM_ID = TOKEN_2022_PROGRAM_ID;

export function findMintPda(programId: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("lantern_mint")],
    programId
  );
}

export function findTokenConfigPda(programId: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("token_config")],
    programId
  );
}

export function findPeerRecordPda(
  programId: PublicKey,
  peerPubkey: Buffer
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("peer"), peerPubkey],
    programId
  );
}

export function findRegistryConfigPda(programId: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("registry_config")],
    programId
  );
}

export function findVaultConfigPda(programId: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [Buffer.from("vault_config")],
    programId
  );
}

export function findEpochDistributorPda(
  programId: PublicKey,
  epoch: bigint
): [PublicKey, number] {
  const epochBuf = Buffer.alloc(8);
  epochBuf.writeBigUInt64LE(epoch);
  return PublicKey.findProgramAddressSync(
    [Buffer.from("epoch"), epochBuf],
    programId
  );
}

export function findClaimStatusPda(
  programId: PublicKey,
  claimant: PublicKey,
  epochDistributor: PublicKey
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [
      Buffer.from("claim"),
      claimant.toBuffer(),
      epochDistributor.toBuffer(),
    ],
    programId
  );
}

const BPF_LOADER_UPGRADEABLE = new PublicKey(
  "BPFLoaderUpgradeab1e11111111111111111111111"
);

export function findProgramDataPda(programId: PublicKey): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [programId.toBuffer()],
    BPF_LOADER_UPGRADEABLE
  );
}

export function getVaultAta(
  mint: PublicKey,
  vaultConfig: PublicKey
): PublicKey {
  return getAssociatedTokenAddressSync(
    mint,
    vaultConfig,
    true,
    TOKEN_2022_PROGRAM_ID
  );
}

export async function airdrop(
  connection: anchor.web3.Connection,
  pubkey: PublicKey,
  lamports: number = 10 * anchor.web3.LAMPORTS_PER_SOL
) {
  const sig = await connection.requestAirdrop(pubkey, lamports);
  await connection.confirmTransaction(sig, "confirmed");
}
