package scenarioprobe

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

func TestNegativeSpaceCounterexampleFixtures(t *testing.T) {
	root := filepath.Join("..", "..")
	cases := []struct {
		file       string
		wantStatus string
		wantReason string
	}{
		{"observerless-probe.json", "valid", ""},
		{"nonconserving-probe.json", "valid", ""},
		{"recurrence-free-probe.json", "valid", ""},
	}
	for _, tc := range cases {
		t.Run(tc.file, func(t *testing.T) {
			raw, err := os.ReadFile(filepath.Join(root, "testdata", "scenarios", tc.file))
			if err != nil {
				t.Fatal(err)
			}
			report := Validate(raw)
			if len(report.Environment.AmbientInputs) != 0 {
				t.Fatalf("%s invented ambient inputs: %v", tc.file, report.Environment.AmbientInputs)
			}
			if tc.file == "observerless-probe.json" {
				if report.DocumentStatus != "valid" || report.ValidationStages.CapabilityResolution.Status != "resolved" {
					t.Fatalf("%s = %+v", tc.file, report)
				}
			} else {
				if report.ValidationStages.CapabilityResolution.Status != "unresolved" ||
					len(report.Diagnostics) == 0 || report.Diagnostics[0].ReasonCode != "capability_not_defined" {
					t.Fatalf("%s expected capability_not_defined, got %+v", tc.file, report)
				}
			}
			_ = tc.wantStatus
			_ = tc.wantReason
		})
	}

	// Verify Draft 2020-12 schema files under testdata/schemas are strict valid JSON.
	for _, schemaFile := range []string{"capability-report.v1.schema.json", "rp1-reference.v1.schema.json"} {
		raw, err := os.ReadFile(filepath.Join(root, "testdata", "schemas", schemaFile))
		if err != nil {
			t.Fatal(err)
		}
		var doc map[string]any
		if err := json.Unmarshal(raw, &doc); err != nil {
			t.Fatalf("%s invalid JSON: %v", schemaFile, err)
		}
		if doc["$schema"] != "https://json-schema.org/draft/2020-12/schema" {
			t.Fatalf("%s missing Draft 2020-12 $schema", schemaFile)
		}
	}
}
