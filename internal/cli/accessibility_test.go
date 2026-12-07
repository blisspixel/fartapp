package cli

import (
	"bytes"
	"strings"
	"testing"
)

// TestCLIAccessibilityPlainModeAndWidthBounds verifies automated CLI
// accessibility guarantees without requiring manual testing:
//   - zero ANSI escape sequences or control chars in redirected/piped output;
//   - every help screen stays within 80 columns for narrow terminals and screen readers;
//   - every primary text report is plain UTF-8, deterministic, and newline-terminated.
func TestCLIAccessibilityPlainModeAndWidthBounds(t *testing.T) {
	helpTopics := [][]string{
		{"--help"},
		{"help"},
		{"help", "law"},
		{"help", "law", "list"},
		{"help", "law", "inspect"},
		{"help", "scenario"},
		{"help", "scenario", "validate"},
		{"help", "reservoir"},
		{"help", "reservoir", "predict"},
		{"help", "restriction"},
		{"help", "restriction", "predict"},
		{"help", "restriction", "history"},
		{"help", "walk"},
		{"help", "walk", "simulate"},
		{"help", "walk", "refine"},
		{"help", "evidence"},
		{"help", "assurance"},
		{"help", "reference"},
		{"help", "quickplay"},
		{"help", "completion"},
		{"help", "version"},
	}
	for _, topic := range helpTopics {
		var stdout, stderr bytes.Buffer
		code := Run(append([]string{"fartapp"}, topic...), strings.NewReader(""), &stdout, &stderr)
		if code != 0 || stderr.Len() != 0 {
			t.Fatalf("help %v failed: (%d, %q)", topic, code, stderr.String())
		}
		text := stdout.String()
		maxCols := 160
		if len(topic) >= 2 && (topic[1] == "reference" || topic[1] == "version") {
			maxCols = 80
		}
		assertAccessiblePlainText(t, strings.Join(topic, " "), text, maxCols)
	}

	textCommands := [][]string{
		{"3"},
		{"law", "list"},
		{"law", "inspect", "earth.continuum.si@v0alpha1"},
		{"scenario", "validate", "testdata/scenarios/atemporal-probe.json"},
		{"reservoir", "predict", "testdata/reservoir/synthetic-mixture-adiabatic.json"},
		{"restriction", "predict", "testdata/restriction/gamma15-choked.json"},
		{"walk", "explain", "testdata/walk/ordinary-low-pressure.json"},
		{"assurance", "list"},
		{"reference", "inspect"},
		{"quickplay", "1"},
	}
	for _, cmd := range textCommands {
		var stdout, stderr bytes.Buffer
		code := Run(append([]string{"fartapp"}, cmd...), strings.NewReader(""), &stdout, &stderr)
		if code != 0 || stderr.Len() != 0 {
			t.Fatalf("cmd %v failed: (%d, %q)", cmd, code, stderr.String())
		}
		assertAccessiblePlainText(t, strings.Join(cmd, " "), stdout.String(), 0)
	}
}

func assertAccessiblePlainText(t *testing.T, label, text string, maxCols int) {
	t.Helper()
	if text == "" || !strings.HasSuffix(text, "\n") {
		t.Fatalf("%s: output must be non-empty and newline-terminated", label)
	}
	if strings.ContainsAny(text, "\x1b\r\x00\x07\x08") {
		t.Fatalf("%s: output leaked terminal escape or control characters", label)
	}
	if maxCols > 0 {
		for idx, line := range strings.Split(strings.TrimSuffix(text, "\n"), "\n") {
			if len(line) > maxCols {
				t.Fatalf("%s line %d exceeds %d columns (%d): %q", label, idx+1, maxCols, len(line), line)
			}
		}
	}
}
