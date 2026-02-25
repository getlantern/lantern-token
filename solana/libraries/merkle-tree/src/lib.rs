use solana_sha256_hasher::hashv;

pub const LEAF_PREFIX: &[u8] = &[0x00];
pub const INTERNAL_PREFIX: &[u8] = &[0x01];

pub fn compute_leaf(claimant: &[u8; 32], amount: u64) -> [u8; 32] {
    hashv(&[LEAF_PREFIX, claimant, &amount.to_le_bytes()])
        .to_bytes()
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

pub struct MerkleTree {
    leaf_nodes: Vec<[u8; 32]>,
    layers: Vec<Vec<[u8; 32]>>,
}

impl MerkleTree {
    pub fn new(mut leaves: Vec<[u8; 32]>) -> Self {
        assert!(!leaves.is_empty(), "cannot create empty merkle tree");

        leaves.sort();

        let mut layers: Vec<Vec<[u8; 32]>> = Vec::new();
        layers.push(leaves.clone());

        let mut current_layer = leaves.clone();
        while current_layer.len() > 1 {
            let mut next_layer = Vec::new();
            for chunk in current_layer.chunks(2) {
                if chunk.len() == 2 {
                    let (left, right) = if chunk[0] <= chunk[1] {
                        (chunk[0], chunk[1])
                    } else {
                        (chunk[1], chunk[0])
                    };
                    let parent = hashv(&[INTERNAL_PREFIX, &left, &right]).to_bytes();
                    next_layer.push(parent);
                } else {
                    next_layer.push(chunk[0]);
                }
            }
            layers.push(next_layer.clone());
            current_layer = next_layer;
        }

        MerkleTree {
            leaf_nodes: leaves,
            layers,
        }
    }

    pub fn root(&self) -> [u8; 32] {
        self.layers
            .last()
            .expect("tree must have at least one layer")[0]
    }

    pub fn proof(&self, index: usize) -> Vec<[u8; 32]> {
        assert!(index < self.leaf_nodes.len(), "index out of bounds");

        let leaf = self.leaf_nodes[index];
        let mut proof = Vec::new();
        let mut current_index = self.layers[0]
            .iter()
            .position(|&x| x == leaf)
            .expect("leaf not found in sorted leaves");

        for layer in &self.layers[..self.layers.len() - 1] {
            let sibling_index = if current_index % 2 == 0 {
                current_index + 1
            } else {
                current_index - 1
            };

            if sibling_index < layer.len() {
                proof.push(layer[sibling_index]);
            }

            current_index /= 2;
        }

        proof
    }

    pub fn num_leaves(&self) -> usize {
        self.leaf_nodes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_leaf() {
        let claimant = [1u8; 32];
        let leaf = compute_leaf(&claimant, 1000);
        let tree = MerkleTree::new(vec![leaf]);
        assert_eq!(tree.root(), leaf);
        let proof = tree.proof(0);
        assert!(proof.is_empty());
        assert!(verify_proof(&proof, tree.root(), leaf));
    }

    #[test]
    fn test_two_leaves() {
        let leaf_a = compute_leaf(&[1u8; 32], 1000);
        let leaf_b = compute_leaf(&[2u8; 32], 2000);
        let tree = MerkleTree::new(vec![leaf_a, leaf_b]);

        let proof_0 = tree.proof(0);
        assert_eq!(proof_0.len(), 1);
        assert!(verify_proof(&proof_0, tree.root(), tree.leaf_nodes[0]));

        let proof_1 = tree.proof(1);
        assert!(verify_proof(&proof_1, tree.root(), tree.leaf_nodes[1]));
    }

    #[test]
    fn test_three_leaves() {
        let leaf_a = compute_leaf(&[1u8; 32], 100);
        let leaf_b = compute_leaf(&[2u8; 32], 200);
        let leaf_c = compute_leaf(&[3u8; 32], 300);
        let tree = MerkleTree::new(vec![leaf_a, leaf_b, leaf_c]);

        for i in 0..3 {
            let proof = tree.proof(i);
            assert!(verify_proof(&proof, tree.root(), tree.leaf_nodes[i]));
        }
    }

    #[test]
    fn test_invalid_proof() {
        let leaf_a = compute_leaf(&[1u8; 32], 100);
        let leaf_b = compute_leaf(&[2u8; 32], 200);
        let tree = MerkleTree::new(vec![leaf_a, leaf_b]);

        let fake_leaf = compute_leaf(&[99u8; 32], 9999);
        let proof = tree.proof(0);
        assert!(!verify_proof(&proof, tree.root(), fake_leaf));
    }
}
