package lanterntoken

import (
	"os"
	"path/filepath"
	"strings"
)

// LoadOrGenerateIdentity loads an existing Ed25519 identity from the given
// file path, or generates and persists a new one if none exists.
func LoadOrGenerateIdentity(path string) (*PeerIdentity, error) {
	data, err := os.ReadFile(path)
	if err == nil {
		hexKey := strings.TrimSpace(string(data))
		return PeerIdentityFromPrivateKeyHex(hexKey)
	}

	if !os.IsNotExist(err) {
		return nil, err
	}

	id, err := NewPeerIdentity()
	if err != nil {
		return nil, err
	}

	if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		return nil, err
	}
	if err := os.WriteFile(path, []byte(id.PrivateKeyHex()+"\n"), 0600); err != nil {
		return nil, err
	}

	return id, nil
}
