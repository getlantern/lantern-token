package lanterntoken

import (
	"encoding/hex"
	"encoding/json"
	"fmt"
)

// BandwidthReceipt is a signed attestation that a peer contributed bandwidth
// through an egress server during a specific time window.
type BandwidthReceipt struct {
	PeerID         string `json:"peer_id"`
	Bytes          uint64 `json:"bytes"`
	StartTime      int64  `json:"start_time"`
	EndTime        int64  `json:"end_time"`
	EgressServerID string `json:"egress_server_id"`
	Signature      string `json:"signature"`
}

// signingPayload returns the canonical JSON bytes used for signing. The
// Signature field is always empty in the payload that gets signed.
func signingPayload(r *BandwidthReceipt) ([]byte, error) {
	cp := *r
	cp.Signature = ""
	return json.Marshal(cp)
}

// SignReceipt signs the receipt with the given identity and sets r.Signature
// to the hex-encoded Ed25519 signature.
func SignReceipt(r *BandwidthReceipt, identity *PeerIdentity) error {
	r.EgressServerID = identity.PeerID()
	payload, err := signingPayload(r)
	if err != nil {
		return fmt.Errorf("marshaling receipt for signing: %w", err)
	}
	sig := identity.Sign(payload)
	r.Signature = hex.EncodeToString(sig)
	return nil
}

// VerifyReceipt verifies the receipt's signature against its EgressServerID
// public key.
func VerifyReceipt(r *BandwidthReceipt) (bool, error) {
	payload, err := signingPayload(r)
	if err != nil {
		return false, fmt.Errorf("marshaling receipt for verification: %w", err)
	}
	sig, err := hex.DecodeString(r.Signature)
	if err != nil {
		return false, fmt.Errorf("decoding signature hex: %w", err)
	}
	return VerifySignature(r.EgressServerID, payload, sig)
}
