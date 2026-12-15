package repoquality

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

var (
	workflowUsesLine = regexp.MustCompile(`(?m)^\s*(?:-\s*)?uses:\s*([^\s#]+)`)
	commitSHAPattern = regexp.MustCompile(`^[0-9a-f]{40}$`)
)

// CheckWorkflows verifies that every external GitHub Action referenced under
// .github/workflows/*.yml|*.yaml is pinned to a full 40-character hex commit SHA.
func CheckWorkflows(root string) (CheckResult, error) {
	dir := filepath.Join(root, ".github", "workflows")
	entries, err := os.ReadDir(dir)
	if err != nil {
		if os.IsNotExist(err) {
			return CheckResult{Report: "workflow action pins verified: 0 files\n"}, nil
		}
		return CheckResult{}, err
	}
	var names []string
	for _, entry := range entries {
		if entry.IsDir() {
			continue
		}
		ext := strings.ToLower(filepath.Ext(entry.Name()))
		if ext == ".yml" || ext == ".yaml" {
			names = append(names, entry.Name())
		}
	}
	sort.Strings(names)
	var failures []string
	checkedPins := 0
	for _, name := range names {
		full := filepath.Join(dir, name)
		data, err := readFileLimited(full, maxPolicyFileBytes)
		if err != nil {
			return CheckResult{}, err
		}
		for _, match := range workflowUsesLine.FindAllStringSubmatch(string(data), -1) {
			ref := strings.Trim(match[1], `"'`)
			if strings.HasPrefix(ref, "./") || strings.HasPrefix(ref, "docker://") {
				continue
			}
			checkedPins++
			action, version, ok := strings.Cut(ref, "@")
			if !ok || !commitSHAPattern.MatchString(version) {
				failures = append(failures, fmt.Sprintf("unpinned workflow action in %s: %s (expected 40-hex commit SHA for %s)", quote(name), quote(ref), quote(action)))
			}
		}
	}
	report := fmt.Sprintf("workflow action pins verified: %d pins in %d files\n", checkedPins, len(names))
	return CheckResult{Report: report, Failures: failures}, nil
}
