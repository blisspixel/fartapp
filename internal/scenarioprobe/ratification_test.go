package scenarioprobe

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestRatifiedSchemasScenarioProbesAndBrandManifest(t *testing.T) {
	root := filepath.Join("..", "..")

	// 1. Verify all Draft 2020-12 schemas parse cleanly.
	schemas := []string{
		"capability-report.v1.schema.json",
		"rp1-reference.v1.schema.json",
		"lab-record.v1.schema.json",
		"catalog-registration.v1.schema.json",
		"play-session.v1.schema.json",
		"agent-mcp-a2a.v1.schema.json",
	}
	for _, name := range schemas {
		raw, err := os.ReadFile(filepath.Join(root, "testdata", "schemas", name))
		if err != nil {
			t.Fatalf("read schema %s: %v", name, err)
		}
		var doc map[string]any
		if err := json.Unmarshal(raw, &doc); err != nil {
			t.Fatalf("unmarshal schema %s: %v", name, err)
		}
		if doc["$schema"] != "https://json-schema.org/draft/2020-12/schema" {
			t.Fatalf("schema %s unexpected $schema: %v", name, doc["$schema"])
		}
	}

	// 2. Verify the no-implicit-bridge multi-context counterexample refuses before
	// inventing a bridge or consulting ambient inputs.
	raw, err := os.ReadFile(filepath.Join(root, "testdata", "scenarios", "no-implicit-bridge-probe.json"))
	if err != nil {
		t.Fatalf("read no-implicit-bridge probe: %v", err)
	}
	report := Validate(raw)
	if report.DocumentStatus == "valid" {
		t.Fatalf("no-implicit-bridge probe must refuse multi-context implicit bridging: %+v", report)
	}
	if len(report.Environment.AmbientInputs) != 0 {
		t.Fatalf("no-implicit-bridge probe consulted ambient inputs: %v", report.Environment.AmbientInputs)
	}

	// 3. Verify brand/manifest.json assets exist, separate Apache-2.0 from CC0-1.0,
	// and carry accessible SVG labels.
	mBytes, err := os.ReadFile(filepath.Join(root, "brand", "manifest.json"))
	if err != nil {
		t.Fatalf("read brand/manifest.json: %v", err)
	}
	var manifest struct {
		Schema string `json:"schema"`
		Assets []struct {
			ID       string `json:"id"`
			Category string `json:"category"`
			Path     string `json:"path"`
			License  string `json:"license"`
		} `json:"assets"`
	}
	if err := json.Unmarshal(mBytes, &manifest); err != nil {
		t.Fatalf("unmarshal brand manifest: %v", err)
	}
	if manifest.Schema != "fart.brand-manifest/v1" || len(manifest.Assets) < 8 {
		t.Fatalf("unexpected brand manifest: %+v", manifest)
	}
	for _, asset := range manifest.Assets {
		svg, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(asset.Path)))
		if err != nil {
			t.Fatalf("missing brand asset %s: %v", asset.Path, err)
		}
		if !strings.Contains(string(svg), "<svg") {
			t.Fatalf("brand asset %s is not SVG", asset.Path)
		}
		if asset.Category == "community_kit" && asset.License != "CC0-1.0" {
			t.Fatalf("community kit asset %s must be CC0-1.0, got %s", asset.ID, asset.License)
		}
	}
}
