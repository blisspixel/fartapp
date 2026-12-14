extends SceneTree

func _initialize() -> void:
	print(Engine.get_license_text())
	for part in Engine.get_copyright_info():
		print(part.name)
		for item in part.parts:
			print(item.license)
			for credit in item.copyright:
				print(credit)
	var licenses := Engine.get_license_info()
	for name in licenses:
		print(name, "\n", licenses[name])
	quit()
