use anchor_lang::prelude::*;

pub mod instructions;

pub use instructions::*;

declare_id!("ucAuaEqohRYht9XSWcQa3KrhMXBEmTdKzZ4i7zBMtvG");

#[program]
pub mod peer_registry {
    use super::*;

    pub fn initialize_registry(ctx: Context<InitializeRegistry>) -> Result<()> {
        instructions::initialize_registry::handler(ctx)
    }

    pub fn register_peer(
        ctx: Context<RegisterPeer>,
        peer_pubkey: [u8; 32],
        wallet: Pubkey,
    ) -> Result<()> {
        instructions::register_peer::handler(ctx, peer_pubkey, wallet)
    }

    pub fn update_wallet(ctx: Context<UpdateWallet>, new_wallet: Pubkey) -> Result<()> {
        instructions::update_wallet::handler(ctx, new_wallet)
    }

    pub fn update_trust_tier(ctx: Context<UpdateTrustTier>, new_tier: u8) -> Result<()> {
        instructions::update_trust_tier::handler(ctx, new_tier)
    }
}

#[account]
#[derive(InitSpace)]
pub struct RegistryConfig {
    pub bump: u8,
    pub admin: Pubkey,
}

#[account]
#[derive(InitSpace)]
pub struct PeerRecord {
    pub bump: u8,
    pub peer_pubkey: [u8; 32],
    pub wallet: Pubkey,
    pub registered_at: i64,
    pub cumulative_bandwidth: u64,
    pub trust_tier: u8,
    pub is_active: bool,
    pub admin: Pubkey,
}

#[error_code]
pub enum PeerError {
    #[msg("Only the admin can perform this action")]
    UnauthorizedAdmin,
    #[msg("Only the current wallet owner can update the wallet")]
    UnauthorizedWallet,
    #[msg("Trust tier must be between 0 and 4")]
    InvalidTrustTier,
    #[msg("Peer is already registered")]
    AlreadyRegistered,
}
