## Everything you hear and feel. Sounds are made by tools/make_audio.py.
class_name Feel
extends Node

const LOOPS := ["day", "night", "water", "rain", "music", "cosmos"]
const SHOTS := ["tap", "select", "munch", "bite", "enter", "leave", "shift", "death", "extinct", "split", "heart"]
const CALL_EVERY := [2.2, 3.5]
const FILE := "user://settings.cfg"

var main: Node3D
var sound := true
var haptics := true
var loops := {}
var level := {}
var shots := {}
var voices: Array[AudioStreamPlayer] = []
var callers: Array[AudioStreamPlayer3D] = []
var calls: Array[AudioStream] = []
var next_voice := 0
var next_call := 2.0
var quiet_until := 0.0

func _init(m: Node3D) -> void:
	main = m

func _ready() -> void:
	var saved := ConfigFile.new()
	if saved.load(FILE) == OK:
		sound = saved.get_value("feel", "sound", true)
		haptics = saved.get_value("feel", "haptics", true)
	for n: String in LOOPS:
		var p := AudioStreamPlayer.new()
		var s: AudioStreamOggVorbis = load("res://audio/%s.ogg" % n)
		s.loop = true
		p.stream = s
		p.volume_linear = 0.0
		add_child(p)
		loops[n] = p
		level[n] = 0.0
	for n: String in SHOTS: shots[n] = load("res://audio/%s.ogg" % n)
	for k in 5: calls.append(load("res://audio/call%d.ogg" % k))
	for i in 8:
		voices.append(AudioStreamPlayer.new())
		add_child(voices[i])
	for i in 4:
		var c := AudioStreamPlayer3D.new()
		c.unit_size = 90.0
		c.max_distance = 900.0
		c.attenuation_filter_cutoff_hz = 9000.0
		main.stage.add_child(c)
		callers.append(c)
	_apply()

func set_sound(on: bool) -> void:
	sound = on
	_apply()
	_save()

func set_haptics(on: bool) -> void:
	haptics = on
	_save()
	buzz(30)

func _apply() -> void:
	AudioServer.set_bus_mute(0, not sound)

func _save() -> void:
	var c := ConfigFile.new()
	c.set_value("feel", "sound", sound)
	c.set_value("feel", "haptics", haptics)
	c.save(FILE)

func play(n: String, db := 0.0, pitch := 1.0) -> void:
	var v := voices[next_voice]
	next_voice = (next_voice + 1) % voices.size()
	v.stream = shots[n]
	v.volume_db = db
	v.pitch_scale = pitch
	v.play()

## One vibration. Strength needs a phone that supports it, others just buzz.
func buzz(ms: int, strength := 0.5) -> void:
	if haptics: Input.vibrate_handheld(ms, clampf(strength, 0.05, 1.0))

func tap() -> void:
	play("tap", -6.0)
	buzz(10, 0.35)

## Quickening pulses for the pull between universes.
func rise(seconds: float) -> void:
	var t := 0.0
	while t < seconds:
		var k := t / seconds
		buzz(int(lerpf(12, 40, k)), lerpf(0.2, 0.9, k))
		var gap := lerpf(0.26, 0.07, k)
		t += gap
		await get_tree().create_timer(gap).timeout

func heart(fear: float) -> void:
	play("heart", linear_to_db(0.35 + fear * 0.65), 0.95 + fear * 0.2)
	buzz(22, 0.3 + fear * 0.6)
	await get_tree().create_timer(0.17).timeout
	buzz(16, 0.2 + fear * 0.4)

func enter_body(kind: int) -> void:
	play("enter")
	buzz(40, 0.7)
	callers[0].stream = calls[kind]
	callers[0].volume_db = -4.0
	callers[0].position = main.camera.position
	callers[0].play(0.0)

func happen(what: int) -> void:
	match what:
		1:
			play("munch", -9.0, randf_range(0.9, 1.15))
			buzz(12, 0.3)
		2:
			play("bite", 0.0, randf_range(0.92, 1.05))
			buzz(70, 0.9)
		3:
			play("death")
			buzz(320, 1.0)
		4:
			play("extinct", -3.0)
			buzz(90, 0.5)

func _process(delta: float) -> void:
	var w: SimWorld = main.world
	var goal := {"day": 0.0, "night": 0.0, "water": 0.0, "rain": 0.0, "music": 0.0, "cosmos": 0.0}
	if main.on_map:
		goal["cosmos"] = 0.9
	else:
		var sun := w.sun()
		var near := clampf(1.35 - main.dist / 700.0, 0.25, 1.0)
		var life := clampf(w.total() / 150.0, 0.0, 1.0) # a dead world has no birdsong
		goal["day"] = sun * 0.55 * near * life
		goal["night"] = (1.0 - sun) * 0.5 * near * life
		goal["rain"] = w.rain() * 0.7
		goal["water"] = _shore() * 0.6 * near
		goal["music"] = 0.42
		_calls(delta, near)
	# Gravity drags sound down, light bodies in light worlds ring higher. Folded space wavers.
	var pitch: float = clampf(1.12 - w.law("gravity") * 0.12, 0.8, 1.15) * (1.0 + sin(main.clock * 1.7) * 0.02 * (w.law("warp") + main.surge * 2.0))
	for n: String in LOOPS:
		level[n] = move_toward(level[n], goal[n], delta * 0.5)
		var p: AudioStreamPlayer = loops[n]
		p.volume_linear = level[n]
		if level[n] > 0.001 and not p.playing: p.play()
		elif level[n] <= 0.001 and p.playing: p.stop()
		p.pitch_scale = pitch if n != "cosmos" else 1.0

## How much of the ground around the camera is water.
func _shore() -> float:
	var wet := 0
	for i in 8:
		var a := i / 8.0 * TAU
		for r: float in [60.0, 170.0]:
			if main.world.height(main.at.x + cos(a) * r, main.at.y + sin(a) * r) < 0.0: wet += 1
	return clampf(wet / 9.0, 0.0, 1.0)

## Let a creature near the camera be heard now and then.
func _calls(delta: float, near: float) -> void:
	next_call -= delta
	if next_call > 0.0 or main.speed == 0.0: return
	next_call = randf_range(CALL_EVERY[0], CALL_EVERY[1])
	var w: SimWorld = main.world
	var size: float = main.size
	for i in 24:
		if w.total() == 0: return
		var s := w.spot(randi() % w.total())
		if s.is_empty() or s[5] > 0.0: continue
		var d := Vector2(wrapf(s[1] - main.at.x, -size / 2, size / 2), wrapf(s[3] - main.at.y, -size / 2, size / 2))
		if d.length() > 260.0: continue
		var c := callers[1 + randi() % 3]
		c.stream = calls[int(s[0])]
		c.position = Vector3(main.at.x + d.x, s[2], main.at.y + d.y)
		c.volume_db = linear_to_db(0.5 * near)
		c.pitch_scale = clampf(1.0 / s[4], 0.7, 1.5) * randf_range(0.95, 1.05) # big bodies sound deeper
		c.play()
		return
