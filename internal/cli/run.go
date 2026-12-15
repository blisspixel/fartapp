package cli

import (
	"fmt"
	"io"
	"strconv"
	"strings"
	"unicode/utf8"
)

const maximumDisplayedInputBytes = 32

func run(args []string, stdout, stderr io.Writer) int {
	return Run(args, strings.NewReader(""), stdout, stderr)
}

// Run executes the Go reference CLI with explicit process arguments and streams.
func Run(args []string, stdin io.Reader, stdout, stderr io.Writer) int {
	if len(args) >= 2 && repeatedHelpRequest(args[1:]) {
		writeDiagnostic(stderr, "invalid help: --help may be specified only once\n")
		return 1
	}
	if len(args) == 2 && isHelpRequest(args[1:]) {
		return writeText(stdout, stderr, rootHelp)
	}
	if len(args) >= 2 && args[1] == "help" {
		return runHelp(args[2:], stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "law" {
		return runLaw(args[2:], stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "scenario" {
		return runScenario(args[2:], stdin, stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "reservoir" {
		return runReservoir(args[2:], stdin, stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "restriction" {
		return runRestriction(args[2:], stdin, stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "walk" {
		return runWalk(args[2:], stdin, stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "evidence" {
		return runEvidence(args[2:], stdin, stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "assurance" {
		return runAssurance(args[2:], stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "reference" {
		return runReference(args[2:], stdout, stderr)
	}
	if len(args) >= 2 && (args[1] == "version" || args[1] == "--version" || args[1] == "-V") {
		if len(args) == 3 && (args[2] == "-h" || args[2] == "--help") {
			return writeText(stdout, stderr, versionHelp)
		}
		if len(args) != 2 {
			writeDiagnostic(stderr, "usage: fartapp version\n")
			return 1
		}
		return writeText(stdout, stderr, versionLine())
	}
	if len(args) >= 2 && args[1] == "quickplay" {
		return runQuickplay(args[2:], stdout, stderr)
	}
	if len(args) >= 2 && args[1] == "completion" {
		return runCompletion(args[2:], stdout, stderr)
	}

	if len(args) < 2 {
		return writeText(stdout, stderr, rootHelp)
	}
	if hint, ok := rustCLIHint(args[1]); ok {
		writeDiagnostic(stderr, "%s", hint)
		return 2
	}
	if !looksNumeric(args[1]) {
		kind := "command"
		if strings.HasPrefix(args[1], "-") {
			kind = "option"
		}
		writeDiagnostic(stderr, "unknown %s %s; run 'fartapp help'\n", kind, quoteInput(args[1]))
		return 1
	}
	return runIntensity(args, stdout, stderr)
}

func runIntensity(args []string, stdout, stderr io.Writer) int {
	rawIntensity := args[1]
	wavPath, force, err := intensityWavPath(args[2:])
	if err != nil {
		writeDiagnostic(stderr, "usage: fartapp <intensity> [--wav <out.wav>] [--force]\n")
		return 1
	}
	value, canonical := canonicalIntensity(rawIntensity)
	level, levelErr := newIntensity(value)
	if !canonical || levelErr != nil {
		writeDiagnostic(
			stderr,
			"invalid intensity %s: must be a canonical integer from %d to %d\n",
			quoteInput(rawIntensity),
			minimumIntensity,
			maximumIntensity,
		)
		return 1
	}
	if wavPath != "" && writeIntensityWAV(level, wavPath, force, stderr) != 0 {
		return 1
	}
	event := level.emission()
	if _, err := fmt.Fprintf(stdout, "%s (%s)\n", event.sound, event.rating); err != nil {
		writeDiagnostic(stderr, "write output: %v\n", err)
		return 1
	}
	return 0
}

func canonicalIntensity(raw string) (int, bool) {
	value, err := strconv.Atoi(raw)
	if err != nil || strconv.Itoa(value) != raw {
		return 0, false
	}
	return value, true
}

func truncateUTF8Bytes(value string, maxBytes int) string {
	if len(value) <= maxBytes {
		return value
	}
	cut := maxBytes
	for cut > 0 && !utf8.RuneStart(value[cut]) {
		cut--
	}
	return value[:cut]
}

func quoteInput(value string) string {
	if len(value) > maximumDisplayedInputBytes {
		value = truncateUTF8Bytes(value, maximumDisplayedInputBytes) + "..."
	}
	return strconv.QuoteToASCII(value)
}

func writeDiagnostic(stderr io.Writer, format string, args ...any) {
	_, _ = fmt.Fprintf(stderr, format, args...)
}
