## The world you are in: camera, light, touch and travel between universes.
extends Node3D

const STEP := 1.0 / 30.0
const SCALE := 2
const CHUNK_QUADS := 32
const ROOMS := [2048, 1024, 1024, 4096, 2048]
const PLANT_ROOM := 4096

var world: SimWorld
var size: float
var clock := 0.0
var owed := 0.0
var speed := 1.0

# Camera: where it looks, which way, how far.
var at := Vector2.ZERO
var yaw := -PI / 2
var pitch := 0.8
var tilt := 0.0
var dist := 520.0
var want_dist := 420.0
var ground_y := 0.0

var you := PackedFloat32Array()
var eye_view := false
var steering := false
var steer_from := Vector2.ZERO
var steer_angle := 0.0
var fingers := {}
var drag := 0.0

var camera := Camera3D.new()
var sun := DirectionalLight3D.new()
var env := Environment.new()
var sky := ShaderMaterial.new()
var ground_mat := ShaderMaterial.new()
var water_mat := ShaderMaterial.new()
var plant_mat := ShaderMaterial.new()
var water := MeshInstance3D.new()
var ring := MeshInstance3D.new()
var chunks: Array[MeshInstance3D] = []
var index := PackedInt32Array()
var beasts: Array[MultiMesh] = []
var plants: Array[MultiMesh] = []
var waiting: Array[Vector3i] = [] # universes to wake quietly after launch
var next_plant := 0
var plant_wait := 0.0
var stage := Node3D.new() # everything that belongs to the world, hidden while the map is open
var map: Cosmos
var feel: Feel
var on_map := false
var going := false
var surge := 0.0 # extra bending of space while crossing between universes
var beat := 0.0
var alien := Basis.IDENTITY
var hud: Hud
var bench: Bench

func _ready() -> void:
	world = SimWorld.new()
	world.create(Vector3i.ZERO, SCALE)
	for p: Vector3i in [Vector3i(1, 0, 0), Vector3i(-1, 1, 0), Vector3i(0, -1, 0)]: waiting.append(p)
	add_child(stage)
	size = world.size()
	at = Vector2(size, size) * 0.5
	_make_sky()
	_make_ground()
	_make_life()
	_arrive()
	feel = Feel.new(self)
	add_child(feel)
	map = Cosmos.new(self)
	add_child(map)
	hud = Hud.new()
	add_child(hud)
	bench = Bench.new(self)
	add_child(bench)
	hud.build(self)
	if OS.get_cmdline_user_args().has("--shots"): add_child(load("res://scripts/shots.gd").new(self))

func _make_sky() -> void:
	camera.near = 1.0
	camera.far = 4000.0
	stage.add_child(camera)
	sun.shadow_enabled = true
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	sun.shadow_bias = 0.3
	sun.shadow_normal_bias = 2.0
	stage.add_child(sun)
	sky.shader = load("res://shaders/sky.gdshader")
	var s := Sky.new()
	s.sky_material = sky
	env.background_mode = Environment.BG_SKY
	env.sky = s
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	env.fog_enabled = true
	env.fog_mode = Environment.FOG_MODE_DEPTH
	env.fog_light_energy = 1.0
	env.fog_sky_affect = 0.0
	var e := WorldEnvironment.new()
	e.environment = env
	add_child(e)

func _make_ground() -> void:
	ground_mat.shader = load("res://shaders/ground.gdshader")
	ground_mat.set_shader_parameter("world_size", size)
	var row := CHUNK_QUADS + 1
	for j in CHUNK_QUADS:
		for i in CHUNK_QUADS:
			var a := j * row + i
			index.append_array([a, a + 1, a + row, a + 1, a + row + 1, a + row])
	var side := world.ground_samples() / CHUNK_QUADS
	for cj in side:
		for ci in side:
			var m := MeshInstance3D.new()
			m.mesh = ArrayMesh.new()
			m.material_override = ground_mat
			m.extra_cull_margin = 120.0
			m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			m.set_meta("corner", Vector2(ci, cj) * size / side)
			m.set_meta("cell", Vector2i(ci, cj))
			stage.add_child(m)
			chunks.append(m)
	water_mat.shader = load("res://shaders/water.gdshader")
	var plane := PlaneMesh.new()
	plane.size = Vector2(3200, 3200)
	plane.subdivide_width = 40
	plane.subdivide_depth = 40
	plane.material = water_mat
	water.mesh = plane
	water.extra_cull_margin = 2000.0
	stage.add_child(water)

## Fit the ground to the land of this universe.
func _shape_ground() -> void:
	var img := world.land_image()
	img.generate_mipmaps()
	ground_mat.set_shader_parameter("land", ImageTexture.create_from_image(img))
	ground_mat.set_shader_parameter("texel", 1.0 / img.get_width())
	var verts := (CHUNK_QUADS + 1) * (CHUNK_QUADS + 1)
	for m in chunks:
		var cell: Vector2i = m.get_meta("cell")
		var both := world.ground_chunk(cell.x, cell.y, CHUNK_QUADS)
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = both.slice(0, verts)
		arrays[Mesh.ARRAY_NORMAL] = both.slice(verts)
		arrays[Mesh.ARRAY_INDEX] = index
		var mesh: ArrayMesh = m.mesh
		mesh.clear_surfaces()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)

## Take on the look of the universe we are now in.
func _arrive() -> void:
	_shape_ground()
	var a := world.hue()
	var c := cos(a)
	var s := sin(a)
	alien = Basis(Vector3(0.213 + c * 0.787 - s * 0.213, 0.213 - c * 0.213 + s * 0.143, 0.213 - c * 0.213 - s * 0.787),
		Vector3(0.715 - c * 0.715 - s * 0.715, 0.715 + c * 0.285 + s * 0.14, 0.715 - c * 0.715 + s * 0.715),
		Vector3(0.072 - c * 0.072 + s * 0.928, 0.072 - c * 0.072 - s * 0.283, 0.072 + c * 0.928 + s * 0.072))
	ground_mat.set_shader_parameter("alien", alien)
	plant_mat.set_shader_parameter("alien", alien)
	you = world.you(1.0)
	for i in 4: _plant(i)

func _turned(c: Color) -> Color:
	var v := alien * Vector3(c.r, c.g, c.b)
	return Color(clampf(v.x, 0, 1), clampf(v.y, 0, 1), clampf(v.z, 0, 1))

func _make_life() -> void:
	var mat := ShaderMaterial.new()
	mat.shader = load("res://shaders/life.gdshader")
	for k in 5: beasts.append(_many(Shapes.creature(k, mat), ROOMS[k]))
	plant_mat.shader = mat.shader
	for k in 4: plants.append(_many(Shapes.plant(k, plant_mat), PLANT_ROOM))
	var torus := TorusMesh.new()
	torus.inner_radius = 0.95
	torus.outer_radius = 1.05
	var white := StandardMaterial3D.new()
	white.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	torus.material = white
	ring.mesh = torus
	ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	stage.add_child(ring)

func _many(mesh: Mesh, room: int) -> MultiMesh:
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_colors = true
	mm.use_custom_data = true
	mm.mesh = mesh
	mm.instance_count = room
	mm.visible_instance_count = 0
	mm.custom_aabb = AABB(Vector3(-1e5, -1e4, -1e5), Vector3(2e5, 2e4, 2e5))
	var m := MultiMeshInstance3D.new()
	m.multimesh = mm
	stage.add_child(m)
	return mm

func _process(delta: float) -> void:
	clock += minf(delta, 0.05)
	RenderingServer.global_shader_parameter_set("world_time", clock)
	_wake_quietly()
	if on_map:
		if speed > 0.0: world.drift(2)
		return
	owed += delta * speed
	if steering and not you.is_empty(): _aim()
	var steps := mini(int(owed / STEP), 12)
	if steps > 0:
		world.step(steps, steering, steer_angle)
		owed = minf(owed - steps * STEP, STEP)
	var t := clampf(owed / STEP, 0.0, 1.0) if speed > 0.0 else 1.0
	var had := not you.is_empty()
	you = world.you(t)
	if had and you.is_empty(): _lost_body()
	if world.land_changed(): _arrive()
	for f in world.take_feel(): feel.happen(f)
	_heartbeat(delta)
	_move_camera(delta)
	_light()
	for k in 5:
		beasts[k].visible_instance_count = mini(world.count(k), ROOMS[k])
		beasts[k].buffer = world.creature_buffer(k, at.x, at.y, t, ROOMS[k])
	# Plants change slowly: refresh one type at a time.
	plant_wait -= delta
	if plant_wait <= 0.0:
		_plant(next_plant)
		next_plant = (next_plant + 1) % 4
		plant_wait = 0.12
	var news := world.next_news()
	if news: hud.say(news)

func _plant(k: int) -> void:
	var b := world.plant_buffer(k, at.x, at.y, dist * 0.85 + 660.0, PLANT_ROOM)
	plants[k].buffer = b.slice(1)
	plants[k].visible_instance_count = int(b[0])

func _move_camera(delta: float) -> void:
	var me := not you.is_empty()
	var body := you[6] if me else 0.0
	var goal := want_dist
	var lean := clampf(0.5 + goal / 1500.0 + tilt, 0.16, 1.45)
	var look := maxf(0.0, world.height(at.x, at.y))
	if me:
		goal = (70.0 + body * 5.0) * want_dist / 300.0
		lean = clampf(0.36 + tilt, 0.1, 1.4)
		at = Vector2(you[2], you[3])
		look = you[4] + body * 1.2
		if steering or not you[1] == 4.0: yaw += angle_difference(yaw, you[5]) * minf(1.0, delta * (4.0 if eye_view else 1.4))
		# Rise over hills that would hide the body.
		for i in range(1, 9):
			var d := goal * i / 8.0
			lean = maxf(lean, minf(1.25, atan2(world.height(at.x - cos(yaw) * d, at.y - sin(yaw) * d) + 7.0 - look, d)))
	else:
		at = at.posmod(size)
	dist = lerpf(dist, goal, minf(1.0, delta * 6.0))
	pitch = lerpf(pitch, lean, minf(1.0, delta * 6.0))
	ground_y = lerpf(ground_y, look, minf(1.0, delta * 8.0))
	var f := Vector3(cos(yaw), 0, sin(yaw))
	var here := Vector3(at.x, ground_y, at.y)
	if me and eye_view and you[1] != 4.0:
		var up := you[4] + body * (0.6 if you[1] == 0.0 or you[1] == 3.0 else 2.0) + 2.0
		camera.position = Vector3(at.x, up, at.y) + f * body * 2.4
		camera.look_at(camera.position + f * 50.0 - Vector3(0, 3, 0))
		RenderingServer.global_shader_parameter_set("bend_focus", 60.0)
	else:
		var p := here - f * cos(pitch) * dist
		p.y = maxf(ground_y + sin(pitch) * dist, maxf(0.0, world.height(p.x, p.z)) + 9.0)
		camera.position = p
		camera.look_at(here)
		RenderingServer.global_shader_parameter_set("bend_focus", dist)
	camera.v_offset = -dist * 0.12 if me and not eye_view else 0.0
	plant_mat.set_shader_parameter("near_cut", dist * 0.86 if me and not eye_view else 14.0)
	RenderingServer.global_shader_parameter_set("bend_warp", world.law("warp") + surge)
	var reach := dist * 0.85 + 640.0
	env.fog_depth_begin = reach * 0.42
	env.fog_depth_end = reach
	camera.far = reach + 200.0
	for m in chunks:
		var c: Vector2 = m.get_meta("corner")
		var mid := c + Vector2.ONE * 160.0
		m.position = Vector3(c.x + roundf((at.x - mid.x) / size) * size, 0, c.y + roundf((at.y - mid.y) / size) * size)
	water.position = Vector3(at.x, sin(clock * 0.8) * 0.35, at.y)
	ring.visible = me and not eye_view
	if ring.visible:
		ring.position = Vector3(at.x, maxf(0.0, world.height(at.x, at.y)) + 2.0, at.y)
		ring.scale = Vector3.ONE * (body * 2.2 + sin(clock * 4.0))

func _light() -> void:
	var phase := world.day_phase()
	var up := sin(phase)
	var day := world.sun()
	var wet := world.rain()
	var dusk := clampf(1.0 - absf(up) * 2.6, 0.0, 1.0)
	var dir := Vector3(cos(phase) * 0.8, maxf(up, 0.12) + 0.12, 0.45).normalized()
	sun.look_at_from_position(dir * 100.0, Vector3.ZERO)
	sun.light_color = Color("8fa6e8").lerp(Color("fff1d8"), day).lerp(Color("ff9a55"), dusk * 0.7 * day)
	sun.light_energy = (0.45 + day * 0.75) * (1.0 - wet * 0.45)
	sun.directional_shadow_max_distance = clampf(dist * 2.0, 250.0, 1300.0)
	env.ambient_light_color = Color("6a7fc4").lerp(Color("cfe0ee"), day)
	env.ambient_light_energy = 1.15 + day * 0.25
	var top := Color("070c22").lerp(Color("3f86cc"), day).lerp(Color("6d7c8a"), wet * 0.6 * day)
	var low := Color("1a2347").lerp(Color("c6dfec"), day).lerp(Color("ff9d6b"), dusk * 0.6).lerp(Color("a5b0b8"), wet * 0.6 * day)
	top = _turned(top)
	low = _turned(low)
	sky.set_shader_parameter("top", top)
	sky.set_shader_parameter("low", low)
	sky.set_shader_parameter("sun_dir", dir)
	sky.set_shader_parameter("sun_tone", Color("fff0cc") if day > 0.1 else Color("dfe8ff"))
	sky.set_shader_parameter("night", clampf(1.0 - day * 1.3, 0.0, 1.0) * (1.0 - wet))
	env.fog_light_color = low
	var heat := world.heat()
	ground_mat.set_shader_parameter("heat", heat)
	var ice := heat < 0.57
	var lava := heat > 1.57
	water_mat.set_shader_parameter("tone", Color("c8401a") if lava else Color("d8ecf6") if ice else _turned(Color("2c7ca6")))
	water_mat.set_shader_parameter("alpha", 0.95 if lava else 0.9 if ice else 0.7)
	water_mat.set_shader_parameter("glow", 0.8 if lava else 0.0)
	water_mat.set_shader_parameter("flow", 0.0 if ice else 1.0)

# Being a creature.

func become(kind: int) -> void:
	var id := world.nearest(at.x, at.y, kind)
	if id == 0: hud.say("None of them are left")
	else: _enter(id)

func _enter(id: int) -> void:
	if world.become_id(id):
		you = world.you(1.0)
		tilt = 0.0
		want_dist = 300.0
		feel.enter_body(int(you[1]))
		hud.body_changed()

func leave() -> void:
	feel.play("leave")
	feel.buzz(20)
	world.leave()
	you = PackedFloat32Array()
	steering = false
	eye_view = false
	want_dist = 420.0
	hud.body_changed()

func _lost_body() -> void:
	steering = false
	hud.say("%s. Your mind drifts free." % world.next_news())
	eye_view = false
	want_dist = 420.0
	hud.body_changed()

## A pulse that quickens as a hunter closes in, or as you starve.
func _heartbeat(delta: float) -> void:
	if you.is_empty() or speed == 0.0: return
	var fear := maxf(world.danger(), clampf((28.0 - you[7]) / 28.0, 0.0, 1.0) * 0.6)
	beat -= delta
	if fear > 0.12 and beat <= 0.0:
		feel.heart(fear)
		beat = lerpf(1.25, 0.45, fear)

# Travel between universes.

func _wake_quietly() -> void:
	if waiting.is_empty() or going: return
	if world.begin_open(waiting[0]) or world.is_open(waiting[0]): waiting.pop_front()

func open_map() -> void:
	if going: return
	if not you.is_empty(): leave()
	on_map = true
	stage.visible = false
	map.open(world.place())
	hud.mode_changed()

func close_map() -> void:
	on_map = false
	map.close()
	stage.visible = true
	camera.make_current()
	hud.mode_changed()

## Fly into a planet and wake up in its world.
func enter_place(place: Vector3i, branch := 0) -> void:
	if going: return
	going = true
	waiting.clear()
	if branch == 0: world.begin_open(place)
	feel.play("shift", -4.0)
	feel.rise(1.2)
	if on_map: await map.dive(place)
	while branch == 0 and not world.is_open(place): await get_tree().process_frame
	await hud.fade(1.0, 0.25)
	if world.enter(place, branch):
		at = Vector2(size, size) * 0.5
		you = PackedFloat32Array()
		_arrive()
	close_map()
	dist = 900.0
	want_dist = 420.0
	feel.buzz(45, 0.8)
	going = false
	hud.arrived()
	hud.fade(0.0, 0.6)

## Slip into a nearby universe without leaving your body. Kin beside you come too.
func shift_reality() -> void:
	if going or you.is_empty(): return
	going = true
	waiting.clear()
	var here := world.place()
	var step: Vector3i = [Vector3i(2, 0, 0), Vector3i(-2, 0, 0), Vector3i(0, 2, 0), Vector3i(0, -2, 0), Vector3i(0, 0, 1), Vector3i(0, 0, -1)].pick_random()
	var there := here + step
	world.begin_open(there)
	feel.play("shift")
	feel.rise(2.2)
	var t := 0.0
	while t < 2.2 or not world.is_open(there):
		t += get_process_delta_time()
		surge = pow(minf(t / 2.2, 1.0), 2.0) * 2.4
		hud.veil.color.a = clampf((t - 1.7) / 0.5, 0.0, 1.0)
		await get_tree().process_frame
	var kin := world.shift(there)
	surge = 0.0
	going = false
	feel.buzz(120, 1.0)
	if kin >= 0:
		_arrive()
		if not you.is_empty(): at = Vector2(you[2], you[3])
		hud.arrived()
		hud.say("You wake in %s%s. %s" % [world.title(), " with %d of your kin" % kin if kin else "", world.place_story(there)])
	else:
		hud.say("Your body did not survive the crossing")
	hud.fade(0.0, 0.8)

func split_timeline() -> void:
	world.split()
	feel.play("split")
	feel.buzz(30)
	hud.arrived()
	hud.say("Two futures now run from here. Change something, then compare.")

# Touch. The mouse arrives here as a touch too.

func _unhandled_input(e: InputEvent) -> void:
	if on_map:
		map.touch(e)
		return
	if e is InputEventScreenTouch:
		if e.pressed:
			fingers[e.index] = e.position
			drag = 0.0 if fingers.size() == 1 else 99.0
			steering = fingers.size() == 1 and not you.is_empty() and you[1] != 4.0
			steer_from = e.position
		else:
			fingers.erase(e.index)
			steering = false
			if drag < 12.0 and you.is_empty(): _tap(e.position)
	elif e is InputEventScreenDrag and fingers.has(e.index):
		var before := fingers.duplicate()
		fingers[e.index] = e.position
		if fingers.size() == 1:
			drag += e.relative.length()
			steer_from = e.position
			if you.is_empty(): _slide(e.relative)
		elif fingers.size() == 2:
			var k := fingers.keys()
			var a: Vector2 = before[k[1]] - before[k[0]]
			var b: Vector2 = fingers[k[1]] - fingers[k[0]]
			want_dist = clampf(want_dist * a.length() / maxf(b.length(), 1.0), 90.0, 900.0)
			yaw -= angle_difference(a.angle(), b.angle())
			tilt = clampf(tilt + e.relative.y * 0.0025, -0.9, 0.9)
	elif e is InputEventMouseButton and e.pressed:
		if e.button_index == MOUSE_BUTTON_WHEEL_UP: want_dist = maxf(90.0, want_dist * 0.88)
		elif e.button_index == MOUSE_BUTTON_WHEEL_DOWN: want_dist = minf(900.0, want_dist * 1.13)

func _slide(d: Vector2) -> void:
	var k := dist * 0.95 / get_viewport().get_visible_rect().size.y
	var fwd := d.y / maxf(0.45, sin(pitch))
	at += (Vector2(sin(yaw), -cos(yaw)) * d.x + Vector2(cos(yaw), sin(yaw)) * fwd) * k

func _aim() -> void:
	var screen := get_viewport().get_visible_rect().size
	var body := camera.unproject_position(Vector3(you[2], you[4] + you[6], you[3])) if not eye_view else Vector2(screen.x * 0.5, screen.y * 0.75)
	var d := steer_from - body
	if d.length() > 14.0: steer_angle = yaw + atan2(d.x, -d.y)

func _tap(p: Vector2) -> void:
	var id := world.pick(camera.project_ray_origin(p), camera.project_ray_normal(p), 0.05)
	if id: _enter(id)
