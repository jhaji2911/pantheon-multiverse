## Development only: `godot -- --shots` drives the game by touch, saves pictures to user:// and quits.
extends Node

var main: Node3D

func _init(m: Node3D) -> void:
	main = m

func _ready() -> void:
	await _shot("far", 2.0)
	main.speed = 0.0
	# Tap the creature nearest the middle of the view.
	var id: int = main.world.nearest(main.at.x, main.at.y, 1)
	main.world.become_id(id)
	var y: PackedFloat32Array = main.world.you(1.0)
	main.world.leave()
	main.at = Vector2(y[2], y[3])
	await get_tree().create_timer(1.5).timeout
	await get_tree().process_frame
	_touch(main.camera.unproject_position(Vector3(y[2], y[4] + y[6], y[3])), true)
	_touch(main.camera.unproject_position(Vector3(y[2], y[4] + y[6], y[3])), false)
	await get_tree().process_frame
	await get_tree().process_frame
	print("tap entered a body: ", not main.you.is_empty())
	main.speed = 1.0
	if main.you.is_empty(): main.become(1)
	await _shot("body", 3.0)
	var from := Vector2(main.you[2], main.you[3]) if not main.you.is_empty() else Vector2.ZERO
	_touch(Vector2(200, 180), true)
	await _shot("steer", 4.0)
	_touch(Vector2(200, 180), false)
	if not main.you.is_empty(): print("steering moved the body: ", from.distance_to(Vector2(main.you[2], main.you[3])))
	main.leave()
	main.bench.minutes = 0.1
	main.bench.toggle()
	await _shot("report", 14.0)
	get_tree().quit()

func _touch(p: Vector2, down: bool) -> void:
	var e := InputEventScreenTouch.new()
	e.position = p * get_viewport().get_final_transform().get_scale()
	e.pressed = down
	Input.parse_input_event(e)

func _shot(title: String, wait: float) -> void:
	await get_tree().create_timer(wait).timeout
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("user://%s.png" % title)
	print(title, " alive ", main.world.total(), " sim ms ", main.world.step_ms())
