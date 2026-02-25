import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { LanternToken } from "../target/types/lantern_token";
import { PublicKey } from "@solana/web3.js";
import { TOKEN_2022_PROGRAM_ID } from "@solana/spl-token";
import { expect } from "chai";
import { findMintPda, findTokenConfigPda, findVaultConfigPda } from "./helpers/setup";

describe("lantern-token", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.LanternToken as Program<LanternToken>;
  const admin = provider.wallet as anchor.Wallet;

  // We'll use the rewards-vault program's vault_config PDA as the mint authority
  const rewardsVaultProgramId = anchor.workspace.RewardsVault.programId;
  const [vaultConfigPda] = findVaultConfigPda(rewardsVaultProgramId);

  let mintPda: PublicKey;
  let mintBump: number;

  it("initializes the Token-2022 mint", async () => {
    [mintPda, mintBump] = findMintPda(program.programId);

    await program.methods
      .initializeMint(rewardsVaultProgramId)
      .accounts({
        admin: admin.publicKey,
        mint: mintPda,
        vaultAuthority: vaultConfigPda,
        tokenProgram: TOKEN_2022_PROGRAM_ID,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    // Verify the mint exists
    const mintAccount = await provider.connection.getAccountInfo(mintPda);
    expect(mintAccount).to.not.be.null;
    expect(mintAccount!.owner.toBase58()).to.equal(TOKEN_2022_PROGRAM_ID.toBase58());
  });

  it("initializes the token config", async () => {
    const [tokenConfigPda] = findTokenConfigPda(program.programId);

    await program.methods
      .initializeConfig(rewardsVaultProgramId)
      .accounts({
        tokenConfig: tokenConfigPda,
        mint: mintPda,
        admin: admin.publicKey,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    const config = await program.account.tokenConfig.fetch(tokenConfigPda);
    expect(config.mint.toBase58()).to.equal(mintPda.toBase58());
    expect(config.admin.toBase58()).to.equal(admin.publicKey.toBase58());
    expect(config.decimals).to.equal(9);
    // 1B * 10^9 = 1_000_000_000_000_000_000
    expect(config.totalSupply.toString()).to.equal("1000000000000000000");
  });
});
