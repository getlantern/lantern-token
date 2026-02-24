package lanterntoken

import (
	"context"
	"encoding/json"
	"fmt"
	"log"
	"os"
	"path/filepath"
	"sync"
	"sync/atomic"
	"time"
)

// CollectorConfig configures the periodic receipt collector.
type CollectorConfig struct {
	Identity  *PeerIdentity
	Interval  time.Duration // default 15 minutes
	OutputDir string
}

// NewBytesHandler returns a callback compatible with broflake's
// NewListener OnBytesReceived parameter, along with a snapshot function
// that atomically swaps all counters to 0 and returns the accumulated
// bytes per peer.
func NewBytesHandler() (handler func(peerID string, n int), snapshot func() map[string]uint64) {
	var m sync.Map
	handler = func(peerID string, n int) {
		counterPtr := new(uint64)
		actual, _ := m.LoadOrStore(peerID, counterPtr)
		atomic.AddUint64(actual.(*uint64), uint64(n))
	}
	snapshot = func() map[string]uint64 {
		result := make(map[string]uint64)
		m.Range(func(key, value any) bool {
			peerID := key.(string)
			ptr := value.(*uint64)
			bytes := atomic.SwapUint64(ptr, 0)
			if bytes > 0 {
				result[peerID] = bytes
			} else {
				m.Delete(key)
			}
			return true
		})
		return result
	}
	return
}

// StartCollector runs a goroutine that periodically snapshots peer byte
// counters, builds signed BandwidthReceipts, and writes them as JSON files
// to cfg.OutputDir. The snapshot function must have been created with
// NewBytesHandler. On ctx.Done(), a final partial window is flushed.
func StartCollector(ctx context.Context, snapshot func() map[string]uint64, cfg CollectorConfig) error {
	if err := os.MkdirAll(cfg.OutputDir, 0700); err != nil {
		return fmt.Errorf("creating receipts directory: %w", err)
	}

	interval := cfg.Interval
	if interval <= 0 {
		interval = 15 * time.Minute
	}

	go func() {
		ticker := time.NewTicker(interval)
		defer ticker.Stop()

		windowStart := time.Now()

		for {
			select {
			case <-ticker.C:
				now := time.Now()
				collectAndWrite(snapshot, cfg, windowStart, now)
				windowStart = now
			case <-ctx.Done():
				collectAndWrite(snapshot, cfg, windowStart, time.Now())
				return
			}
		}
	}()

	return nil
}

func collectAndWrite(snapshot func() map[string]uint64, cfg CollectorConfig, start, end time.Time) {
	peers := snapshot()
	if len(peers) == 0 {
		return
	}

	var receipts []BandwidthReceipt
	for peerID, bytes := range peers {
		receipts = append(receipts, BandwidthReceipt{
			PeerID:    peerID,
			Bytes:     bytes,
			StartTime: start.Unix(),
			EndTime:   end.Unix(),
		})
	}

	for i := range receipts {
		if err := SignReceipt(&receipts[i], cfg.Identity); err != nil {
			log.Printf("Error signing receipt for peer %s: %v", receipts[i].PeerID, err)
		}
	}

	filename := fmt.Sprintf("receipts-%d-%d.json", start.Unix(), end.Unix())
	path := filepath.Join(cfg.OutputDir, filename)

	data, err := json.MarshalIndent(receipts, "", "  ")
	if err != nil {
		log.Printf("Error marshaling receipts: %v", err)
		return
	}

	// Atomic write: temp file + rename
	tmp := path + ".tmp"
	if err := os.WriteFile(tmp, data, 0600); err != nil {
		log.Printf("Error writing temp receipt file: %v", err)
		return
	}
	if err := os.Rename(tmp, path); err != nil {
		log.Printf("Error renaming receipt file: %v", err)
		return
	}

	log.Printf("Wrote %d bandwidth receipts to %s", len(receipts), path)
}
