package cli

import (
	"fmt"
	"io"
	"strconv"
	"strings"

	"github.com/blisspixel/fartapp/internal/walkcase"
)

const (
	quickplaySchema           = "fart.quick-play/v0alpha1"
	maximumQuickplayPathBytes = 4096
)

const quickplayHelp = `Run one synthetic walk and print a short account.

Usage:
  fartapp quickplay [1-5] [--seed <integer>] [--format text|json]

Intensity selects a versioned laboratory preset. It does not calibrate a body.
  1 and 2  gentle, a smaller-area subsonic sibling of ordinary-low-pressure
  3 and 4  ordinary, testdata/walk/ordinary-low-pressure.json
  5        choked, testdata/walk/isothermal-choked.json

The seed is recorded and does not change the calculated account. The same
intensity and seed produce the same JSON. Default intensity is 3 and the
default seed is 1.

Synthetic laboratory preset, not a Reference Pfft or a biological claim.

This command does not write audio. For intensity 3 the toy sound is
  fartapp 3 --wav braaap.wav
Diagnostic sonification of the walk is a different command,
  fartapp walk sonify <case> --output out.wav
and it is not the toy sound or physical acoustics.

Example:
  fartapp quickplay 3
`

type quickplayReport struct {
	Schema       string   `json:"schema"`
	Intensity    int      `json:"intensity"`
	Seed         int64    `json:"seed"`
	Preset       string   `json:"preset"`
	Stop         string   `json:"stop"`
	Sound        string   `json:"sound"`
	Rating       string   `json:"rating"`
	ElapsedS     float64  `json:"elapsed_s"`
	PeakMassFlow float64  `json:"peak_mass_flow_kg_per_s"`
	Choked       bool     `json:"choked"`
	ChokedCheek  string   `json:"choked_cheek_criterion"`
	MassOutKg    float64  `json:"mass_out_kg"`
	Explanation  string   `json:"explanation"`
	Nonclaims    []string `json:"nonclaims"`
	TryNext      []string `json:"try_next"`
}

func quickplayTryNext(level int, preset string, sound string) []string {
	wavTarget := fmt.Sprintf("fartapp %d --wav %s.wav", level, strings.ToLower(sound))
	newTarget := fmt.Sprintf("fartapp walk new --preset %s", preset)
	var altTarget string
	if level == 5 {
		altTarget = "fartapp quickplay 3"
	} else {
		altTarget = "fartapp quickplay 5"
	}
	return []string{wavTarget, newTarget, altTarget}
}

func quickplayOptionValue(args []string, index int) bool {
	return index+1 < len(args) && !strings.HasPrefix(args[index+1], "--") && args[index+1] != "-h"
}

func quickplayAudioRefusal(args []string) (string, bool) {
	saw := false
	havePath := false
	path := ""
	level := 3
	seenLevel := false
	for index := 0; index < len(args); index++ {
		arg := args[index]
		if arg == "--" {
			break
		}
		name, inline, hasInline := strings.Cut(arg, "=")
		if name == "--wav" {
			if saw {
				return "invalid quickplay: --wav may be specified only once\n", true
			}
			saw = true
			if hasInline {
				havePath = true
				path = inline
				continue
			}
			if quickplayOptionValue(args, index) {
				index++
				havePath = true
				path = args[index]
			}
			continue
		}
		if name == "--seed" || name == "--format" {
			if !hasInline && quickplayOptionValue(args, index) {
				index++
			}
			continue
		}
		if strings.HasPrefix(arg, "-") || seenLevel {
			continue
		}
		if value, err := strconv.Atoi(arg); err == nil && strconv.Itoa(value) == arg {
			if _, err = newIntensity(value); err == nil {
				level = value
				seenLevel = true
			}
		}
	}
	if !saw {
		return "", false
	}
	target := quickplayToyFilename(level)
	if havePath {
		target = quoteQuickplayPath(path)
	}
	return fmt.Sprintf(
		"invalid quickplay: this command does not write audio.\n"+
			"  Toy sound: fartapp %d --wav %s\n"+
			"  Walk sound: fartapp walk sonify <case> --output %s\n",
		level,
		target,
		target,
	), true
}

func quickplayToyFilename(level int) string {
	return strings.ToLower(emissions[level-minimumIntensity].sound) + ".wav"
}

func quoteQuickplayPath(path string) string {
	if len(path) > maximumQuickplayPathBytes {
		path = truncateUTF8Bytes(path, maximumQuickplayPathBytes) + "..."
	}
	return strconv.QuoteToASCII(path)
}

func runQuickplay(args []string, stdout, stderr io.Writer) int {
	if message, refused := quickplayAudioRefusal(args); refused {
		writeDiagnostic(stderr, "%s", message)
		return 1
	}
	options, values, err := parseValuedOptions(args, "--seed")
	if err != nil {
		writeDiagnostic(stderr, "invalid quickplay: %v\n", err)
		return 1
	}
	if options.help {
		return writeText(stdout, stderr, quickplayHelp)
	}
	if len(options.positional) > 1 {
		writeDiagnostic(stderr, "usage: fartapp quickplay [1-5] [--seed <integer>] [--format text|json]\n")
		return 1
	}
	level := 3
	if len(options.positional) == 1 {
		raw := options.positional[0]
		value, convErr := strconv.Atoi(raw)
		if convErr != nil || strconv.Itoa(value) != raw {
			writeDiagnostic(stderr, "invalid intensity %s: must be a canonical integer from %d to %d\n", quoteInput(raw), minimumIntensity, maximumIntensity)
			return 1
		}
		if _, err = newIntensity(value); err != nil {
			writeDiagnostic(stderr, "invalid intensity %s: must be a canonical integer from %d to %d\n", quoteInput(raw), minimumIntensity, maximumIntensity)
			return 1
		}
		level = value
	}
	seed := int64(1)
	if raw, ok := values["--seed"]; ok {
		parsed, convErr := strconv.ParseInt(raw, 10, 64)
		if convErr != nil || strconv.FormatInt(parsed, 10) != raw {
			writeDiagnostic(stderr, "invalid quickplay seed %s: must be a canonical integer\n", quoteInput(raw))
			return 1
		}
		seed = parsed
	}
	name := presetForIntensity(level)
	data, err := presetBytes(name)
	if err != nil {
		writeDiagnostic(stderr, "quickplay failed: %s\n", quoteInput(err.Error()))
		return 1
	}
	account := walkcase.Run(data, "explain")
	if !account.Predicted() {
		return writeWalkReport(account, "quickplay", options.format, stdout, stderr)
	}
	event := emissions[level-minimumIntensity]
	elapsed := 0.0
	if account.ElapsedSeconds != nil {
		elapsed = *account.ElapsedSeconds
	}
	massOut := 0.0
	if account.MassOutKilograms != nil {
		massOut = *account.MassOutKilograms
	}
	peak := 0.0
	for _, sample := range account.History {
		if sample.MassFlowKilogramsPerSecond > peak {
			peak = sample.MassFlowKilogramsPerSecond
		}
	}
	choked := account.Signature != nil && account.Signature.ChokedOccurred
	cheek := "not met"
	if choked {
		cheek = "met"
	}
	explanation := "The walk account did not include an explanation."
	if len(account.Explanation) >= 4 {
		explanation = account.Explanation[2] + " " + account.Explanation[3]
	} else if len(account.Explanation) > 0 && account.Explanation[0] != "" {
		explanation = account.Explanation[0]
	}
	report := quickplayReport{
		Schema:       quickplaySchema,
		Intensity:    level,
		Seed:         seed,
		Preset:       name,
		Stop:         account.Stop,
		Sound:        event.sound,
		Rating:       event.rating,
		ElapsedS:     elapsed,
		PeakMassFlow: peak,
		Choked:       choked,
		ChokedCheek:  cheek,
		MassOutKg:    massOut,
		Explanation:  explanation,
		Nonclaims:    []string{"Synthetic laboratory preset, not a Reference Pfft or a biological claim. Seed is recorded only."},
		TryNext:      quickplayTryNext(level, name, event.sound),
	}
	return writeValue(stdout, stderr, options.format, report, formatQuickplay)
}

func formatQuickplay(report quickplayReport) string {
	var output strings.Builder
	fmt.Fprintf(&output, "Quick Play %d: %s (%s)\n\n", report.Intensity, report.Sound, report.Rating)
	fmt.Fprintf(&output, "  %-11s%s (synthetic laboratory preset)\n", "Preset", report.Preset)
	fmt.Fprintf(&output, "  %-11s%s\n", "Stop", report.Stop)
	fmt.Fprintf(&output, "  %-11s%s s\n", "Elapsed", formatScientificValue(report.ElapsedS))
	fmt.Fprintf(&output, "  %-11s%s kg/s\n", "Peak flow", formatScientificValue(report.PeakMassFlow))
	fmt.Fprintf(&output, "  %-11s%s kg\n", "Mass out", formatScientificValue(report.MassOutKg))
	fmt.Fprintf(&output, "  Choked Cheek Criterion: %s (model regime flag)\n\n", report.ChokedCheek)
	output.WriteString(wrapProse(report.Explanation, "  ", 80) + "\n\n")
	fmt.Fprintf(&output, "Not a Reference Pfft or a biological claim. Seed %d is recorded only.\n\n", report.Seed)
	output.WriteString("Try next:\n")
	for _, command := range report.TryNext {
		fmt.Fprintf(&output, "  %s\n", command)
	}
	return output.String()
}
