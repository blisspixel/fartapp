package repoquality

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
)

func TestDependencyAuditMatchesCIAndLeavesRequiredChecks(t *testing.T) {
	root, err := FindRoot(".")
	if err != nil {
		t.Fatal(err)
	}
	ci, err := os.ReadFile(filepath.Join(root, ".github", "workflows", "ci.yml"))
	if err != nil {
		t.Fatal(err)
	}
	audit, err := os.ReadFile(filepath.Join(root, ".github", "workflows", "dependency-audit.yml"))
	if err != nil {
		t.Fatal(err)
	}
	ciText := string(ci)
	auditText := string(audit)
	for _, command := range []string{
		"npm audit --audit-level=low",
		"go run golang.org/x/vuln/cmd/govulncheck@v1.11.0 ./...",
		"cargo install --locked --version 0.22.3 cargo-deny",
		"cargo deny --locked check",
	} {
		if !strings.Contains(ciText, command) || !strings.Contains(auditText, command) {
			t.Fatalf("command %q is not shared by CI and the scheduled audit", command)
		}
	}
	for _, action := range []string{
		"actions/checkout",
		"actions/setup-node",
		"actions/setup-go",
	} {
		ciPin := singlePinnedAction(t, "ci.yml", ciText, action)
		auditPin := singlePinnedAction(t, "dependency-audit.yml", auditText, action)
		if ciPin != auditPin {
			t.Fatalf("action %s pin mismatch: ci.yml=%s dependency-audit.yml=%s", action, ciPin, auditPin)
		}
	}
	for _, piece := range []string{
		"workflow_dispatch:",
		"schedule:",
		`cron: "17 12 * * 1"`,
		"contents: read",
	} {
		if !strings.Contains(auditText, piece) {
			t.Fatalf("audit workflow missing %s", piece)
		}
	}
	if strings.Contains(auditText, "pull_request:") {
		t.Fatal("scheduled audit must stay off the required pull-request checks")
	}
	if strings.Contains(auditText, "earlier in the week") {
		t.Fatal("audit comment claims a Dependabot weekday the schedule does not pin")
	}
	if !strings.Contains(auditText, "Dependabot's weekly check is") || !strings.Contains(auditText, "does not name a weekday") {
		t.Fatal("audit comment should say the Dependabot weekly check is separate and names no weekday")
	}
	for _, name := range []string{
		"name: Build, lint, fuzz, race, and coverage",
		"name: Test on ${{ matrix.os }}",
		"name: Rust lint, dependencies, parity, and coverage",
		"name: Rust test on ${{ matrix.os }}",
	} {
		if !strings.Contains(ciText, name) {
			t.Fatalf("CI lost required context %s", name)
		}
		if strings.Contains(auditText, name) {
			t.Fatalf("audit workflow reuses required context %s", name)
		}
	}
}

func singlePinnedAction(t *testing.T, workflow, text, action string) string {
	t.Helper()
	pattern := regexp.MustCompile(`uses:\s+` + regexp.QuoteMeta(action) + `@([^\s#]+)`)
	matches := pattern.FindAllStringSubmatch(text, -1)
	if len(matches) == 0 {
		t.Fatalf("%s does not reference %s", workflow, action)
	}
	shaPattern := regexp.MustCompile(`^[0-9a-f]{40}$`)
	pin := matches[0][1]
	if !shaPattern.MatchString(pin) {
		t.Fatalf("%s pins %s to non-SHA ref %q", workflow, action, pin)
	}
	for _, match := range matches[1:] {
		if match[1] != pin {
			t.Fatalf("%s uses inconsistent pins for %s: %q vs %q", workflow, action, pin, match[1])
		}
	}
	return pin
}

func TestCheckWorkflowsAndMarkdownAnchors(t *testing.T) {
	root := t.TempDir()
	// Missing .github/workflows directory is tolerated cleanly.
	res, err := CheckWorkflows(root)
	if err != nil || len(res.Failures) != 0 {
		t.Fatalf("empty workflows = %#v, %v", res, err)
	}
	// Pinned, local, and digest-pinned docker uses pass; mutable tags and flow/quoted forms fail.
	writeFile(t, filepath.Join(root, ".github", "workflows", "ok.yml"), ""+
		"jobs:\n  a:\n    steps:\n      - uses: ./local/action\n"+
		"      - uses: docker://alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n"+
		"      - uses: actions/checkout@0123456789abcdef0123456789abcdef01234567\n")
	res, err = CheckWorkflows(root)
	if err != nil || len(res.Failures) != 0 || !strings.Contains(res.Report, "2 pins") {
		t.Fatalf("valid workflow = %#v, %v", res, err)
	}
	writeFile(t, filepath.Join(root, ".github", "workflows", "bad.yaml"), ""+
		"jobs:\n  b:\n    steps:\n      - { uses: actions/checkout@v4 }\n"+
		"      - \"uses\": docker://alpine:latest\n")
	res, err = CheckWorkflows(root)
	if err != nil || len(res.Failures) != 2 {
		t.Fatalf("expected 2 unpinned workflow failures, got %#v, %v", res, err)
	}

	// Markdown heading anchor validation (same-file, duplicate suffix, cross-file, code fence ignored).
	docsRoot := t.TempDir()
	writeFile(t, filepath.Join(docsRoot, "README.md"), ""+
		"# Top Title\n\n## Repeat\n\n## Repeat\n\n"+
		"```md\n[ignored](missing.md#nope)\n# Fake Heading\n```\n\n"+
		"`[inline](also-ignored.md#nope)`\n\n"+
		"[ok1](#top-title) [ok2](#repeat-1) [ok3](other.md#sub-section)\n")
	writeFile(t, filepath.Join(docsRoot, "other.md"), "# Other\n\n## Sub [Section](https://example.com)\n")
	linkRes, err := CheckLinks(docsRoot)
	if err != nil || len(linkRes.Failures) != 0 {
		t.Fatalf("valid anchors failed: %#v, %v", linkRes, err)
	}
	writeFile(t, filepath.Join(docsRoot, "README.md"), ""+
		"# Real\n\n[bad-local](#missing-anchor) [bad-cross](other.md#nope) [bad-esc](#%zz)\n")
	linkRes, err = CheckLinks(docsRoot)
	if err != nil || len(linkRes.Failures) != 3 {
		t.Fatalf("expected 3 broken anchor failures, got %#v, %v", linkRes, err)
	}
}
