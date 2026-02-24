use anchor_lang::prelude::*;

pub mod instructions;
pub mod merkle_verify;

pub use instructions::*;

declare_id!("H9SQ3f2v4LjtrwudT9irf46gR8ga1QMnkHXZbB8VQjgf");

#[program]
pub mod rewards_vault {
    use super::*;

    pub fn initialize_vault(
        ctx: Context<InitializeVault>,
        base_emission_per_day: u64,
        halving_interval_epochs: u64,
        epoch_duration_seconds: u64,
        claim_window_epochs: u64,
    ) -> Result<()> {
        instructions::initialize_vault::handler(
            ctx,
            base_emission_per_day,
            halving_interval_epochs,
            epoch_duration_seconds,
            claim_window_epochs,
        )
    }

    pub fn submit_epoch(
        ctx: Context<SubmitEpoch>,
        epoch: u64,
        root: [u8; 32],
        total_reward: u64,
        max_num_nodes: u64,
    ) -> Result<()> {
        instructions::submit_epoch::handler(ctx, epoch, root, total_reward, max_num_nodes)
    }

    pub fn claim_rewards(
        ctx: Context<ClaimRewards>,
        amount: u64,
        proof: Vec<[u8; 32]>,
    ) -> Result<()> {
        instructions::claim_rewards::handler(ctx, amount, proof)
    }

    pub fn reclaim_unclaimed(ctx: Context<ReclaimUnclaimed>) -> Result<()> {
        instructions::reclaim_unclaimed::handler(ctx)
    }
}

#[account]
#[derive(InitSpace)]
pub struct VaultConfig {
    pub bump: u8,
    pub admin: Pubkey,
    pub mint: Pubkey,
    pub token_vault: Pubkey,
    pub current_epoch: u64,
    pub total_distributed: u128,
    pub base_emission_per_day: u64,
    pub halving_interval_epochs: u64,
    pub epoch_duration_seconds: u64,
    pub claim_window_epochs: u64,
    pub genesis_timestamp: i64,
    pub paused: bool,
}

#[account]
#[derive(InitSpace)]
pub struct EpochDistributor {
    pub bump: u8,
    pub epoch: u64,
    pub root: [u8; 32],
    pub mint: Pubkey,
    pub total_reward: u64,
    pub max_num_nodes: u64,
    pub total_amount_claimed: u64,
    pub num_nodes_claimed: u64,
    pub submitted_at: i64,
    pub claim_deadline: i64,
    pub admin: Pubkey,
    pub reclaimed: bool,
}

#[account]
#[derive(InitSpace)]
pub struct ClaimStatus {
    pub bump: u8,
    pub claimant: Pubkey,
    pub amount: u64,
    pub claimed_at: i64,
    pub epoch: u64,
}

#[error_code]
pub enum VaultError {
    #[msg("Only the admin can perform this action")]
    UnauthorizedAdmin,
    #[msg("Epoch number does not match expected next epoch")]
    InvalidEpoch,
    #[msg("Emission cap exceeded for this epoch")]
    EmissionCapExceeded,
    #[msg("Invalid Merkle proof")]
    InvalidMerkleProof,
    #[msg("Rewards already claimed for this epoch")]
    AlreadyClaimed,
    #[msg("Claim window has expired")]
    ClaimWindowExpired,
    #[msg("Claim window has not expired yet")]
    ClaimWindowNotExpired,
    #[msg("Epoch already reclaimed")]
    AlreadyReclaimed,
    #[msg("Vault is paused")]
    VaultPaused,
    #[msg("Arithmetic overflow")]
    ArithmeticOverflow,
}
