extends Node3D
## Thin Godot 4 presentation controller for the F.A.R.T. Lab 3.0 Reference Enclosure.
## All scientific calculations live in Rust (crates/fart-core & crates/fart-services)
## via the fart-gdext bridge; this script renders capability-selected projections only.

@export_enum(
	"reference-enclosure",
	"tiled-chamber",
	"no-occurrence-conformance",
	"native-chill",
	"native-broadcast",
	"native-freestyle",
	"native-campaign"
)
var enclosure_mode: String = "reference-enclosure"
@export var automation_driver_enabled: bool = false

var presentation_revision: int = 0

func _ready() -> void:
	# Synchronization point: fetch capability-selected projection from fart-gdext.
	presentation_revision += 1
