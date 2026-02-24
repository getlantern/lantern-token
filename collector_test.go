package lanterntoken

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestCollector_ProducesFiles(t *testing.T) {
	id, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}

	dir := t.TempDir()

	handler, snapshot := NewBytesHandler()
	handler("peer-aaa", 5000)

	ctx, cancel := context.WithCancel(context.Background())

	err = StartCollector(ctx, snapshot, CollectorConfig{
		Identity:  id,
		Interval:  50 * time.Millisecond,
		OutputDir: dir,
	})
	if err != nil {
		t.Fatalf("StartCollector() error: %v", err)
	}

	// Wait for at least one tick
	time.Sleep(200 * time.Millisecond)
	cancel()
	// Give the goroutine time to flush
	time.Sleep(100 * time.Millisecond)

	files, err := filepath.Glob(filepath.Join(dir, "receipts-*.json"))
	if err != nil {
		t.Fatalf("Glob error: %v", err)
	}
	if len(files) == 0 {
		t.Fatal("expected at least one receipt file, got none")
	}

	data, err := os.ReadFile(files[0])
	if err != nil {
		t.Fatalf("ReadFile error: %v", err)
	}

	var receipts []BandwidthReceipt
	if err := json.Unmarshal(data, &receipts); err != nil {
		t.Fatalf("Unmarshal error: %v", err)
	}

	if len(receipts) == 0 {
		t.Fatal("receipt file contains no receipts")
	}

	found := false
	for _, r := range receipts {
		if r.PeerID == "peer-aaa" {
			found = true
			if r.Bytes != 5000 {
				t.Errorf("Bytes = %d, want 5000", r.Bytes)
			}
			ok, err := VerifyReceipt(&r)
			if err != nil {
				t.Fatalf("VerifyReceipt() error: %v", err)
			}
			if !ok {
				t.Error("receipt signature verification failed")
			}
		}
	}
	if !found {
		t.Error("did not find receipt for peer-aaa")
	}
}

func TestCollector_ResetsCounters(t *testing.T) {
	id, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}

	dir := t.TempDir()

	handler, snapshot := NewBytesHandler()
	handler("peer-bbb", 3000)

	ctx, cancel := context.WithCancel(context.Background())

	err = StartCollector(ctx, snapshot, CollectorConfig{
		Identity:  id,
		Interval:  50 * time.Millisecond,
		OutputDir: dir,
	})
	if err != nil {
		t.Fatalf("StartCollector() error: %v", err)
	}

	time.Sleep(200 * time.Millisecond)
	cancel()
	time.Sleep(100 * time.Millisecond)

	// After collection, the snapshot should return empty
	remaining := snapshot()
	if len(remaining) != 0 {
		t.Errorf("expected empty snapshot after collection, got %v", remaining)
	}
}

func TestCollector_GracefulShutdownFlushes(t *testing.T) {
	id, err := NewPeerIdentity()
	if err != nil {
		t.Fatalf("NewPeerIdentity() error: %v", err)
	}

	dir := t.TempDir()

	handler, snapshot := NewBytesHandler()
	handler("peer-ccc", 7777)

	ctx, cancel := context.WithCancel(context.Background())

	// Use a very long interval so the only way to get output is via shutdown flush
	err = StartCollector(ctx, snapshot, CollectorConfig{
		Identity:  id,
		Interval:  1 * time.Hour,
		OutputDir: dir,
	})
	if err != nil {
		t.Fatalf("StartCollector() error: %v", err)
	}

	// Cancel immediately — the goroutine should flush before exiting
	cancel()
	time.Sleep(200 * time.Millisecond)

	files, err := filepath.Glob(filepath.Join(dir, "receipts-*.json"))
	if err != nil {
		t.Fatalf("Glob error: %v", err)
	}
	if len(files) == 0 {
		t.Fatal("expected a receipt file from shutdown flush, got none")
	}

	data, err := os.ReadFile(files[0])
	if err != nil {
		t.Fatalf("ReadFile error: %v", err)
	}

	var receipts []BandwidthReceipt
	if err := json.Unmarshal(data, &receipts); err != nil {
		t.Fatalf("Unmarshal error: %v", err)
	}

	found := false
	for _, r := range receipts {
		if r.PeerID == "peer-ccc" && r.Bytes == 7777 {
			found = true
		}
	}
	if !found {
		t.Error("shutdown flush did not contain expected receipt for peer-ccc with 7777 bytes")
	}
}
