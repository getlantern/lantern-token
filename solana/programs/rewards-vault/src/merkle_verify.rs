use solana_sha256_hasher::hashv;

pub const LEAF_PREFIX: &[u8] = &[0x00];
pub const INTERNAL_PREFIX: &[u8] = &[0x01];

pub fn compute_leaf(claimant: &[u8; 32], amount: u64) -> [u8; 32] {
    hashv(&[LEAF_PREFIX, claimant, &amount.to_le_bytes()]).to_bytes()
}

pub fn verify_proof(proof: &[[u8; 32]], root: [u8; 32], leaf: [u8; 32]) -> bool {
    let mut computed = leaf;
    for node in proof {
        if computed <= *node {
            computed = hashv(&[INTERNAL_PREFIX, &computed, node]).to_bytes();
        } else {
            computed = hashv(&[INTERNAL_PREFIX, node, &computed]).to_bytes();
        }
    }
    computed == root
}
