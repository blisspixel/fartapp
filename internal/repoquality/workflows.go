package repoquality

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

var (
	// Matches block/flow/quoted/anchored YAML `uses:` action declarations while
	// ignoring YAML comments.
	workflowUsesRef    = regexp.MustCompile(`(?:^\s*(?:-\s*)?|[{\[,]\s*)(?:&[^\s]+\s+)?(?:"uses"|'uses'|uses)\s*:\s*(?:&[^\s]+\s+)?([^\s#}\],]+)`)
	commitSHAPattern   = regexp.MustCompile(`^[0-9a-f]{40}$`)
	dockerDigestSuffix = regexp.MustCompile(`@sha256:[0-9a-f]{64}$`)
)

func stripYAMLInlineComment(line string) string {
	for i := 0; i < len(line); i++ {
		if line[i] == '#' && (i == 0 || line[i-1] == ' ' || line[i-1] == '\t') {
			return line[:i]
		}
	}
	return line
}

// CheckWorkflows verifies that every external GitHub Action and Docker action
// referenced under .github/workflows/ and .github/actions/ is pinned to an
// immutable 40-hex commit SHA or sha256 digest.
func CheckWorkflows(root string) (CheckResult, error) {
	var files []string
	for _, sub := range []string{
		filepath.Join(root, ".github", "workflows"),
		filepath.Join(root, ".github", "actions"),
	} {
		if _, err := os.Stat(sub); os.IsNotExist(err) {
			continue
		}
		err := filepath.WalkDir(sub, func(path string, entry fs.DirEntry, walkErr error) error {
			if walkErr != nil {
				return walkErr
			}
			if entry.IsDir() {
				return nil
			}
			ext := strings.ToLower(filepath.Ext(entry.Name()))
			if ext == ".yml" || ext == ".yaml" {
				files = append(files, path)
			}
			return nil
		})
		if err != nil {
			return CheckResult{}, err
		}
	}
	sort.Strings(files)
	var failures []string
	checkedPins := 0
	for _, full := range files {
		rel, err := containedPath(root, full)
		if err != nil {
			failures = append(failures, fmt.Sprintf("workflow file escapes repository: %s", quote(filepath.Base(full))))
			continue
		}
		data, err := readFileLimited(full, maxPolicyFileBytes)
		if err != nil {
			return CheckResult{}, err
		}
		for _, rawLine := range strings.Split(string(data), "\n") {
			codeLine := stripYAMLInlineComment(rawLine)
			if strings.TrimSpace(codeLine) == "" {
				continue
			}
			for _, match := range workflowUsesRef.FindAllStringSubmatch(codeLine, -1) {
				ref := strings.Trim(match[1], `"'`)
				if strings.HasPrefix(ref, "./") {
					continue
				}
				checkedPins++
				if strings.HasPrefix(ref, "docker://") {
					if !dockerDigestSuffix.MatchString(ref) {
						failures = append(failures, fmt.Sprintf("unpinned docker action in %s: %s (expected @sha256:<64-hex>)", quote(rel), quote(ref)))
					}
					continue
				}
				action, version, ok := strings.Cut(ref, "@")
				if !ok || !commitSHAPattern.MatchString(version) {
					failures = append(failures, fmt.Sprintf("unpinned workflow action in %s: %s (expected 40-hex commit SHA for %s)", quote(rel), quote(ref), quote(action)))
				}
			}
		}
	}
	report := fmt.Sprintf("workflow action pins verified: %d pins in %d files\n", checkedPins, len(files))
	return CheckResult{Report: report, Failures: failures}, nil
}
