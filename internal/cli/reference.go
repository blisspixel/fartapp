package cli

import (
	"fmt"
	"io"
	"strings"

	"github.com/blisspixel/fartapp/internal/referencepfft"
)

const referenceHelp = `Inspect, realize, compare, and trace the Reference Pfft (ref:rp1:v1).

Usage:
  fartapp reference inspect [--format text|json]
  fartapp reference realize --nonce <64-hex> [--format text|json]
  fartapp reference compare --nonce <64-hex> [--format text|json]
  fartapp reference trace <quantity> [--format text|json]

Operations:
  inspect  Show the biology-neutral ref:rp1:v1 definition event and SI chain.
  realize  Sample one distinct everyday realization for an explicit 256-bit
           record nonce without equating it to the definition event.
  compare  Compare an everyday realization against the 10-entry RP-1 vector.
  trace    Print the SI-to-measurand traceability chain for one quantity.

ref:rp1:v1 is a biology-neutral project calibration convention, not an SI unit
or biological norm.

Example:
  fartapp reference inspect --format json

Exit status:
  0  Help or a valid reference operation.
  1  Invalid options, invalid 256-bit nonce, unknown quantity, or write error.
`

func referenceOperation(name string) bool {
	switch name {
	case "inspect", "realize", "compare", "trace":
		return true
	default:
		return false
	}
}

func runReference(args []string, stdout, stderr io.Writer) int {
	if len(args) == 0 || isHelpRequest(args) {
		return writeText(stdout, stderr, referenceHelp)
	}
	operation := args[0]
	if !referenceOperation(operation) {
		writeDiagnostic(stderr, "unknown reference operation %s; run 'fartapp help reference'\n", quoteInput(operation))
		return 1
	}
	rest := args[1:]
	switch operation {
	case "inspect":
		options, values, err := parseValuedOptions(rest)
		if err != nil {
			writeDiagnostic(stderr, "invalid reference inspect: %v\n", err)
			return 1
		}
		if options.help {
			return writeText(stdout, stderr, referenceHelp)
		}
		if len(options.positional) != 0 || len(values) != 0 {
			writeDiagnostic(stderr, "usage: fartapp reference inspect [--format text|json]\n")
			return 1
		}
		profile, err := referencepfft.Inspect()
		if err != nil {
			writeDiagnostic(stderr, "reference inspect failed: %v\n", err)
			return 1
		}
		return writeValue(stdout, stderr, options.format, profile, formatRP1Profile)
	case "realize", "compare":
		options, values, err := parseValuedOptions(rest, "--nonce")
		if err != nil {
			writeDiagnostic(stderr, "invalid reference %s: %v\n", operation, err)
			return 1
		}
		if options.help {
			return writeText(stdout, stderr, referenceHelp)
		}
		nonce := values["--nonce"]
		if len(options.positional) != 0 || nonce == "" {
			writeDiagnostic(stderr, "usage: fartapp reference %s --nonce <64-hex> [--format text|json]\n", operation)
			return 1
		}
		realization, err := referencepfft.Realize(nonce)
		if err != nil {
			writeDiagnostic(stderr, "reference %s failed: %v\n", operation, err)
			return 1
		}
		if operation == "realize" {
			return writeValue(stdout, stderr, options.format, realization, formatRP1Realization)
		}
		comparison, err := referencepfft.Compare(realization)
		if err != nil {
			writeDiagnostic(stderr, "reference compare failed: %v\n", err)
			return 1
		}
		return writeValue(stdout, stderr, options.format, comparison, formatRP1Comparison)
	default:
		options, values, err := parseValuedOptions(rest)
		if err != nil {
			writeDiagnostic(stderr, "invalid reference trace: %v\n", err)
			return 1
		}
		if options.help {
			return writeText(stdout, stderr, referenceHelp)
		}
		if len(options.positional) != 1 || len(values) != 0 {
			writeDiagnostic(stderr, "usage: fartapp reference trace <quantity> [--format text|json]\n")
			return 1
		}
		trace, err := referencepfft.Trace(options.positional[0])
		if err != nil {
			writeDiagnostic(stderr, "reference trace failed: %v\n", err)
			return 1
		}
		return writeValue(stdout, stderr, options.format, trace, formatRP1Trace)
	}
}

func formatRP1Profile(profile referencepfft.RP1Profile) string {
	var out strings.Builder
	fmt.Fprintf(&out, "Reference Pfft (%s)\n\n", profile.ProfileID)
	fmt.Fprintf(&out, "Profile hash: %s\n", profile.ProfileHash)
	fmt.Fprintf(&out, "Record kind: %s (non-normative, biology-neutral)\n", profile.RecordKind)
	fmt.Fprintf(&out, "SI source: %s\n", profile.SIConstants.Source)
	fmt.Fprintf(&out, "Conventional exterior: %s Pa, %s K, %s%% RH, %s m/s^2\n\n",
		formatScientificValue(profile.Exterior.AmbientPressurePa),
		formatScientificValue(profile.Exterior.AmbientTemperatureK),
		formatScientificValue(profile.Exterior.RelativeHumidityPct),
		formatScientificValue(profile.Exterior.StandardGravityMS2))
	out.WriteString("Comparison vector:\n")
	for _, c := range profile.DefinitionVector.Components {
		if c.Status == "evaluated" && c.Value != nil {
			fmt.Fprintf(&out, "  %-28s %s %s\n", c.Name, formatScientificValue(*c.Value), c.Unit)
		} else {
			fmt.Fprintf(&out, "  %-28s not-evaluated (%s)\n", c.Name, c.ReasonCode)
		}
	}
	return out.String()
}

func formatRP1Realization(realization referencepfft.Realization) string {
	var out strings.Builder
	fmt.Fprintf(&out, "RP-1 everyday realization (%s)\n\n", realization.ProfileID)
	fmt.Fprintf(&out, "Record nonce: %s\n", realization.RecordNonce)
	fmt.Fprintf(&out, "Same record as definition: %t\n", realization.SameRecordAsDefinition)
	fmt.Fprintf(&out, "Realized ambient: %s Pa\n", formatScientificValue(realization.RealizedAmbientPa))
	for _, c := range realization.ComparisonVector.Components {
		if c.Status == "evaluated" && c.Value != nil {
			fmt.Fprintf(&out, "  %-28s %s %s\n", c.Name, formatScientificValue(*c.Value), c.Unit)
		} else {
			fmt.Fprintf(&out, "  %-28s not-evaluated (%s)\n", c.Name, c.ReasonCode)
		}
	}
	return out.String()
}

func formatRP1Comparison(cmp referencepfft.ComparisonReport) string {
	var out strings.Builder
	fmt.Fprintf(&out, "RP-1 comparison (%s)\n\n", cmp.ProfileID)
	fmt.Fprintf(&out, "Record nonce: %s\n", cmp.RecordNonce)
	fmt.Fprintf(&out, "Same record: %t\n\n", cmp.SameRecord)
	for _, d := range cmp.ComponentDeltas {
		if d.Status == "compared" && d.AbsoluteDelta != nil {
			fmt.Fprintf(&out, "  %-28s delta=%s %s\n", d.Name, formatScientificValue(*d.AbsoluteDelta), d.Unit)
		} else {
			fmt.Fprintf(&out, "  %-28s not-comparable (%s)\n", d.Name, d.ReasonCode)
		}
	}
	return out.String()
}

func formatRP1Trace(trace referencepfft.TraceReport) string {
	var out strings.Builder
	fmt.Fprintf(&out, "RP-1 traceability (%s)\n\n", trace.Quantity)
	fmt.Fprintf(&out, "Profile: %s (%s)\n", trace.ProfileID, trace.ProfileHash[:12])
	fmt.Fprintf(&out, "Status: %s\n", trace.EvaluatedStatus)
	if trace.Value != nil {
		fmt.Fprintf(&out, "Value: %s %s\n", formatScientificValue(*trace.Value), trace.Unit)
	}
	out.WriteString("\nChain:\n")
	for i, link := range trace.Chain {
		fmt.Fprintf(&out, "  %d. %s [%s]: %s\n", i+1, link.Stage, link.Provenance, link.Source)
	}
	return out.String()
}
