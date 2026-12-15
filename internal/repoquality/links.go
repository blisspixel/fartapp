package repoquality

import (
	"fmt"
	"io/fs"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"unicode"
)

var (
	markdownLink   = regexp.MustCompile(`!?\[[^\]]*\]\((<[^>]+>|[^)\s]+)`)
	atxHeading     = regexp.MustCompile(`^#{1,6}[ \t]+(.+?)[ \t]*#*[ \t]*$`)
	inlineCodeSpan = regexp.MustCompile("``[^`]*``|`[^`]*`")
	inlineLinkText = regexp.MustCompile(`\[([^\]]+)\]\([^)]+\)`)
)

func stripCodeFences(content string) string {
	lines := strings.Split(content, "\n")
	var out strings.Builder
	var fenceChar byte
	fenceLen := 0
	for _, raw := range lines {
		line := strings.TrimSuffix(raw, "\r")
		trimmed := strings.TrimLeft(line, " \t")
		if fenceLen == 0 {
			if len(trimmed) >= 3 && (trimmed[0] == '`' || trimmed[0] == '~') {
				ch := trimmed[0]
				count := 0
				for count < len(trimmed) && trimmed[count] == ch {
					count++
				}
				// Per CommonMark 4.5, backtick fence info strings cannot contain backticks.
				if count >= 3 && (ch == '~' || !strings.ContainsRune(trimmed[count:], '`')) {
					fenceChar = ch
					fenceLen = count
					continue
				}
			}
			out.WriteString(line)
			out.WriteByte('\n')
		} else {
			if len(trimmed) >= fenceLen && trimmed[0] == fenceChar {
				count := 0
				for count < len(trimmed) && trimmed[count] == fenceChar {
					count++
				}
				if count >= fenceLen && strings.TrimSpace(trimmed[count:]) == "" {
					fenceLen = 0
					fenceChar = 0
				}
			}
		}
	}
	return out.String()
}

func gfmHeadingSlug(heading string) string {
	clean := inlineLinkText.ReplaceAllString(heading, "$1")
	var b strings.Builder
	for _, r := range strings.ToLower(clean) {
		switch {
		case unicode.IsLetter(r) || unicode.IsDigit(r) || r == '-' || r == '_':
			b.WriteRune(r)
		case r == ' ':
			b.WriteByte('-')
		}
	}
	return b.String()
}

func collectMarkdownAnchors(content string) map[string]struct{} {
	anchors := map[string]struct{}{}
	counts := map[string]int{}
	stripped := stripCodeFences(content)
	for _, line := range strings.Split(stripped, "\n") {
		matches := atxHeading.FindStringSubmatch(line)
		if matches == nil {
			continue
		}
		base := gfmHeadingSlug(matches[1])
		if base == "" {
			continue
		}
		n := counts[base]
		counts[base] = n + 1
		slug := base
		if n > 0 {
			slug = fmt.Sprintf("%s-%d", base, n)
		}
		anchors[slug] = struct{}{}
	}
	return anchors
}

func CheckLinks(root string) (CheckResult, error) {
	var failures []string
	checkedLinks := 0
	markdownFiles := 0
	anchorCache := map[string]map[string]struct{}{}

	loadAnchors := func(filePath string) (map[string]struct{}, error) {
		if cached, ok := anchorCache[filePath]; ok {
			return cached, nil
		}
		raw, err := readFileLimited(filePath, maxPolicyFileBytes)
		if err != nil {
			return nil, err
		}
		anchors := collectMarkdownAnchors(string(raw))
		anchorCache[filePath] = anchors
		return anchors, nil
	}

	err := filepath.WalkDir(root, func(path string, entry fs.DirEntry, walkErr error) error {
		if walkErr != nil {
			return walkErr
		}
		relative, err := containedPath(root, path)
		if err != nil {
			return err
		}
		if entry.IsDir() {
			if skipWalkDir(relative) {
				return fs.SkipDir
			}
			return nil
		}
		if !strings.EqualFold(filepath.Ext(path), ".md") || skipWalkDir(relative) {
			return nil
		}
		markdownFiles++
		data, err := readFileLimited(path, maxPolicyFileBytes)
		if err != nil {
			return err
		}
		content := string(data)
		if _, ok := anchorCache[path]; !ok {
			anchorCache[path] = collectMarkdownAnchors(content)
		}
		scannable := inlineCodeSpan.ReplaceAllString(stripCodeFences(content), "")
		for _, match := range markdownLink.FindAllStringSubmatch(scannable, -1) {
			target := strings.Trim(match[1], "<>")
			lowerTarget := strings.ToLower(target)
			if strings.HasPrefix(lowerTarget, "http://") || strings.HasPrefix(lowerTarget, "https://") ||
				strings.HasPrefix(lowerTarget, "mailto:") {
				continue
			}
			pathPart, fragment, hasFragment := strings.Cut(target, "#")
			pathPart, _, _ = strings.Cut(pathPart, "?")
			if strings.TrimSpace(pathPart) == "" {
				if hasFragment && fragment != "" {
					checkedLinks++
					decodedFrag, err := url.PathUnescape(fragment)
					if err != nil {
						failures = append(failures, fmt.Sprintf("invalid anchor in %s: %s", quote(relative), quote(target)))
						continue
					}
					if _, exists := anchorCache[path][strings.ToLower(decodedFrag)]; !exists {
						failures = append(failures, fmt.Sprintf("missing local anchor: %s -> %s", quote(relative), quote(target)))
					}
				}
				continue
			}
			decoded, err := url.PathUnescape(pathPart)
			if err != nil || strings.HasPrefix(decoded, "/") || strings.ContainsAny(decoded, "\\:\x00") {
				failures = append(failures, fmt.Sprintf("invalid local link in %s: %s", quote(filepath.Base(path)), quote(target)))
				continue
			}
			candidate := filepath.Join(filepath.Dir(path), filepath.FromSlash(decoded))
			checkedLinks++
			if _, err := containedPath(root, candidate); err != nil {
				failures = append(failures, fmt.Sprintf("local link escapes repository: %s -> %s", quote(filepath.Base(path)), quote(target)))
				continue
			}
			info, err := os.Stat(candidate)
			if err != nil {
				failures = append(failures, fmt.Sprintf("missing local link: %s -> %s", quote(relative), quote(target)))
				continue
			}
			if hasFragment && fragment != "" && !info.IsDir() && strings.EqualFold(filepath.Ext(candidate), ".md") {
				decodedFrag, err := url.PathUnescape(fragment)
				if err != nil {
					failures = append(failures, fmt.Sprintf("invalid anchor in %s: %s", quote(relative), quote(target)))
					continue
				}
				anchors, err := loadAnchors(candidate)
				if err != nil {
					return err
				}
				if _, exists := anchors[strings.ToLower(decodedFrag)]; !exists {
					failures = append(failures, fmt.Sprintf("missing cross-file anchor: %s -> %s", quote(relative), quote(target)))
				}
			}
		}
		return nil
	})
	if err != nil {
		return CheckResult{}, err
	}
	report := fmt.Sprintf("local Markdown links verified: %d links in %d files\n", checkedLinks, markdownFiles)
	return CheckResult{Report: report, Failures: failures}, nil
}
