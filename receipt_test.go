package lanterntoken

import (
	"testing"
)

func TestSignAndVerifyReceipt(t *testing.T) {
	id, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}

	r := &BandwidthReceipt{
		PeerID:    "abc123",
		Bytes:     1024,
		StartTime: 1000,
		EndTime:   2000,
	}

	if err := SignReceipt(r, id); err != nil {
		t.Fatalf("SignReceipt() error: %v", err)
	}

	if r.EgressServerID != id.PeerID() {
		t.Errorf("EgressServerID = %s, want %s", r.EgressServerID, id.PeerID())
	}
	if r.Signature == "" {
		t.Fatal("Signature is empty after signing")
	}

	ok, err := VerifyReceipt(r)
	if err != nil {
		t.Fatalf("VerifyReceipt() error: %v", err)
	}
	if !ok {
		t.Error("VerifyReceipt() returned false for valid receipt")
	}
}

func TestVerifyReceipt_TamperedBytes(t *testing.T) {
	id, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}

	r := &BandwidthReceipt{
		PeerID:    "abc123",
		Bytes:     1024,
		StartTime: 1000,
		EndTime:   2000,
	}

	if err := SignReceipt(r, id); err != nil {
		t.Fatalf("SignReceipt() error: %v", err)
	}

	r.Bytes = 9999

	ok, err := VerifyReceipt(r)
	if err != nil {
		t.Fatalf("VerifyReceipt() error: %v", err)
	}
	if ok {
		t.Error("VerifyReceipt() returned true for tampered receipt")
	}
}

func TestVerifyReceipt_TamperedPeerID(t *testing.T) {
	id, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}

	r := &BandwidthReceipt{
		PeerID:    "abc123",
		Bytes:     1024,
		StartTime: 1000,
		EndTime:   2000,
	}

	if err := SignReceipt(r, id); err != nil {
		t.Fatalf("SignReceipt() error: %v", err)
	}

	r.PeerID = "evil_peer"

	ok, err := VerifyReceipt(r)
	if err != nil {
		t.Fatalf("VerifyReceipt() error: %v", err)
	}
	if ok {
		t.Error("VerifyReceipt() returned true for tampered PeerID")
	}
}

func TestVerifyReceipt_DifferentServerKey(t *testing.T) {
	id1, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}
	id2, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}

	r := &BandwidthReceipt{
		PeerID:    "abc123",
		Bytes:     1024,
		StartTime: 1000,
		EndTime:   2000,
	}

	if err := SignReceipt(r, id1); err != nil {
		t.Fatalf("SignReceipt() error: %v", err)
	}

	r.EgressServerID = id2.PeerID()

	ok, err := VerifyReceipt(r)
	if err != nil {
		t.Fatalf("VerifyReceipt() error: %v", err)
	}
	if ok {
		t.Error("VerifyReceipt() returned true for different server key")
	}
}
