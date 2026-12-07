package cli

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"

	"github.com/blisspixel/fartapp/internal/referencepfft"
)

func TestReferenceCLIOperationsAndRefusals(t *testing.T) {
	nonce := strings.Repeat("5", 64)
	for _, args := range [][]string{
		{"reference"},
		{"reference", "--help"},
		{"help", "reference"},
		{"help", "reference", "inspect"},
		{"reference", "inspect", "--help"},
		{"reference", "realize", "--help"},
		{"reference", "compare", "--help"},
		{"reference", "trace", "--help"},
	} {
		code, stdout, stderr := runCLI(t, append([]string{"fartapp"}, args...)...)
		if code != 0 || stderr != "" || stdout != referenceHelp {
			t.Fatalf("%v = (%d,%q,%q)", args, code, stdout, stderr)
		}
	}

	// Inspect JSON + text
	code, stdout, stderr := runCLI(t, "fartapp", "reference", "inspect", "--format=json")
	if code != 0 || stderr != "" {
		t.Fatalf("inspect json = %d %q", code, stderr)
	}
	var profile referencepfft.RP1Profile
	if err := json.Unmarshal([]byte(stdout), &profile); err != nil || profile.ProfileID != referencepfft.ProfileID {
		t.Fatalf("invalid profile JSON: %v %s", err, stdout)
	}
	code, textOut, stderr := runCLI(t, "fartapp", "reference", "inspect")
	if code != 0 || stderr != "" || !strings.Contains(textOut, "ref:rp1:v1") || !strings.Contains(textOut, "not-evaluated") {
		t.Fatalf("inspect text = (%d,%q,%q)", code, textOut, stderr)
	}

	// Realize JSON + text
	code, stdout, stderr = runCLI(t, "fartapp", "reference", "realize", "--nonce", nonce, "--format=json")
	if code != 0 || stderr != "" {
		t.Fatalf("realize json = %d %q", code, stderr)
	}
	var realization referencepfft.Realization
	if err := json.Unmarshal([]byte(stdout), &realization); err != nil || realization.SameRecordAsDefinition || realization.RecordNonce != nonce {
		t.Fatalf("invalid realization JSON: %v %s", err, stdout)
	}
	code, textOut, stderr = runCLI(t, "fartapp", "reference", "realize", "--nonce="+nonce)
	if code != 0 || stderr != "" || !strings.Contains(textOut, "Same record as definition: false") {
		t.Fatalf("realize text = (%d,%q,%q)", code, textOut, stderr)
	}

	// Compare JSON + text
	code, stdout, stderr = runCLI(t, "fartapp", "reference", "compare", "--nonce", nonce, "--format=json")
	if code != 0 || stderr != "" {
		t.Fatalf("compare json = %d %q", code, stderr)
	}
	var cmp referencepfft.ComparisonReport
	if err := json.Unmarshal([]byte(stdout), &cmp); err != nil || cmp.SameRecord || len(cmp.ComponentDeltas) != 10 {
		t.Fatalf("invalid compare JSON: %v %s", err, stdout)
	}
	code, textOut, stderr = runCLI(t, "fartapp", "reference", "compare", "--nonce="+nonce)
	if code != 0 || stderr != "" || !strings.Contains(textOut, "not-comparable") {
		t.Fatalf("compare text = (%d,%q,%q)", code, textOut, stderr)
	}

	// Trace JSON + text
	code, stdout, stderr = runCLI(t, "fartapp", "reference", "trace", "emitted_mass_total", "--format=json")
	if code != 0 || stderr != "" {
		t.Fatalf("trace json = %d %q", code, stderr)
	}
	var trace referencepfft.TraceReport
	if err := json.Unmarshal([]byte(stdout), &trace); err != nil || trace.EvaluatedStatus != "evaluated" {
		t.Fatalf("invalid trace JSON: %v %s", err, stdout)
	}
	code, textOut, stderr = runCLI(t, "fartapp", "reference", "trace", "observer_acoustic_exposure")
	if code != 0 || stderr != "" || !strings.Contains(textOut, "Status: not-evaluated") {
		t.Fatalf("trace text = (%d,%q,%q)", code, textOut, stderr)
	}

	// Refusals
	for _, bad := range [][]string{
		{"reference", "bogus"},
		{"reference", "inspect", "extra"},
		{"reference", "inspect", "--bogus"},
		{"reference", "realize"},
		{"reference", "realize", "--nonce", "short"},
		{"reference", "realize", "--bogus"},
		{"reference", "compare"},
		{"reference", "trace"},
		{"reference", "trace", "unknown_qty"},
		{"reference", "trace", "--bogus"},
	} {
		var out, errBuf bytes.Buffer
		if c := Run(append([]string{"fartapp"}, bad...), strings.NewReader(""), &out, &errBuf); c != 1 || out.Len() != 0 || errBuf.Len() == 0 {
			t.Fatalf("expected failure for %v: (%d,%q,%q)", bad, c, out.String(), errBuf.String())
		}
	}
}
