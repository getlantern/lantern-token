import { createHash } from "crypto";

const LEAF_PREFIX = Buffer.from([0x00]);
const INTERNAL_PREFIX = Buffer.from([0x01]);

function sha256(...buffers: Buffer[]): Buffer {
  const hash = createHash("sha256");
  for (const buf of buffers) {
    hash.update(buf);
  }
  return hash.digest();
}

export function computeLeaf(claimant: Buffer, amount: bigint): Buffer {
  const amountBuf = Buffer.alloc(8);
  amountBuf.writeBigUInt64LE(amount);
  return sha256(LEAF_PREFIX, claimant, amountBuf);
}

function hashInternal(left: Buffer, right: Buffer): Buffer {
  if (Buffer.compare(left, right) <= 0) {
    return sha256(INTERNAL_PREFIX, left, right);
  } else {
    return sha256(INTERNAL_PREFIX, right, left);
  }
}

export class MerkleTree {
  private leafNodes: Buffer[];
  private layers: Buffer[][];

  constructor(leaves: Buffer[]) {
    if (leaves.length === 0) throw new Error("cannot create empty merkle tree");

    this.leafNodes = [...leaves].sort(Buffer.compare);
    this.layers = [this.leafNodes];

    let currentLayer = [...this.leafNodes];
    while (currentLayer.length > 1) {
      const nextLayer: Buffer[] = [];
      for (let i = 0; i < currentLayer.length; i += 2) {
        if (i + 1 < currentLayer.length) {
          nextLayer.push(hashInternal(currentLayer[i], currentLayer[i + 1]));
        } else {
          nextLayer.push(currentLayer[i]);
        }
      }
      this.layers.push(nextLayer);
      currentLayer = nextLayer;
    }
  }

  get root(): Buffer {
    return this.layers[this.layers.length - 1][0];
  }

  proof(index: number): Buffer[] {
    if (index >= this.leafNodes.length) throw new Error("index out of bounds");

    const leaf = this.leafNodes[index];
    const proof: Buffer[] = [];
    let currentIndex = this.layers[0].findIndex(
      (l) => Buffer.compare(l, leaf) === 0
    );

    for (let layerIdx = 0; layerIdx < this.layers.length - 1; layerIdx++) {
      const layer = this.layers[layerIdx];
      const siblingIndex =
        currentIndex % 2 === 0 ? currentIndex + 1 : currentIndex - 1;

      if (siblingIndex < layer.length) {
        proof.push(layer[siblingIndex]);
      }

      currentIndex = Math.floor(currentIndex / 2);
    }

    return proof;
  }

  get numLeaves(): number {
    return this.leafNodes.length;
  }
}
