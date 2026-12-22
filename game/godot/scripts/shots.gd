## Development only: `godot -- --shots` plays through the game, saves pictures to user:// and quits.
extends Node

var main: Node3D

func _init(m: Node3D) -> void:
	main = m

func _ready() -> void:
	await _shot("home", 2.0)
	main.open_map()
	await _shot("map", 3.0)
	main.map.go_to(main.world.find_place(0, Vector3i(300, 40, 1)))
	await _shot("wish", 2.5)
	main.map.go_to(Vector3i(1, 2, 0))
	await _wait(1.5)
	await main.enter_place(main.map.chosen)
	await _shot("arrive", 3.0)
	print("in ", main.world.title(), " awake ", main.world.awake_count())
	main.become(0)
	await _shot("body", 3.0)
	var was: Vector3i = main.world.place()
	main.shift_reality()
	while main.surge < 1.2: await get_tree().process_frame
	await _shot("shifting", 0.0)
	while main.going: await get_tree().process_frame
	await _shot("shifted", 3.0)
	print("shifted ", was, " to ", main.world.place(), " still a body: ", not main.you.is_empty())
	main.leave()
	main.hud._toggle(main.hud.law_panel)
	main.hud.sliders["warp"].value = 1.2
	main.hud.sliders["heat"].value = 0.2
	await _shot("laws", 2.0)
	main.split_timeline()
	main.hud._toggle(main.hud.more_panel)
	await _shot("more", 1.0)
	var h: float = main.world.height(400, 400)
	main.world.begin_slice(0.7)
	await _wait(3.0)
	print("4th axis changed the land: ", h != main.world.height(400, 400))
	for n: String in main.feel.LOOPS: print(n, " %.2f " % main.feel.level[n], main.feel.loops[n].playing)
	get_tree().quit()

func _wait(s: float) -> void:
	await get_tree().create_timer(s).timeout

func _shot(name_: String, s: float) -> void:
	await _wait(s)
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("user://%s.png" % name_)
	print(name_, " alive ", main.world.total())
