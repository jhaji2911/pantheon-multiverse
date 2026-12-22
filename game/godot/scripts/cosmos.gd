## The multiverse: an endless field of planets, each one a universe.
class_name Cosmos
extends Node3D

const AWAY := 44.0
const ROOM := 1024

var main: Node3D
var eye := Vector3.ZERO # the point in focus
var chosen := Vector3i.ZERO
var push := Vector3.ZERO
var camera := Camera3D.new()
var balls: MultiMesh
var rings: MultiMesh
var names := MapNames.new()
var layer := CanvasLayer.new()
var fingers := {}
var drag := 0.0
var near := 0.0
var fly: Tween

func _init(m: Node3D) -> void:
	main = m

func _ready() -> void:
	visible = false
	camera.fov = 50.0
	camera.far = 260.0
	var env := Environment.new()
	env.background_mode = Environment.BG_SKY
	var sky := Sky.new()
	var mat := ShaderMaterial.new()
	mat.shader = load("res://shaders/sky.gdshader")
	mat.set_shader_parameter("top", Color("150c12"))
	mat.set_shader_parameter("low", Color("2b1420"))
	mat.set_shader_parameter("sun_dir", Vector3(-0.6, 0.5, 0.6).normalized())
	mat.set_shader_parameter("sun_tone", Color.BLACK)
	mat.set_shader_parameter("night", 1.0)
	sky.sky_material = mat
	env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("8a7f9c")
	env.ambient_light_energy = 0.35
	env.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	env.fog_enabled = true
	env.fog_mode = Environment.FOG_MODE_DEPTH
	env.fog_light_color = Color("1c1118")
	env.fog_depth_begin = 46.0
	env.fog_depth_end = 98.0
	env.fog_sky_affect = 0.0
	camera.environment = env
	add_child(camera)
	var light := DirectionalLight3D.new()
	light.look_at_from_position(Vector3(-0.75, 0.6, 0.8), Vector3.ZERO)
	light.light_color = Color("fff4e4")
	light.light_energy = 1.5
	add_child(light)
	var ball := SphereMesh.new()
	ball.radial_segments = 28
	ball.rings = 14
	ball.radius = 1.0
	ball.height = 2.0
	var skin := ShaderMaterial.new()
	skin.shader = load("res://shaders/planet.gdshader")
	ball.material = skin
	balls = _many(ball)
	rings = _many(_hoop())
	names.map = self
	names.set_anchors_preset(Control.PRESET_FULL_RECT)
	names.mouse_filter = Control.MOUSE_FILTER_IGNORE
	layer.layer = 0
	layer.visible = false
	add_child(layer)
	layer.add_child(names)

## A thin flat ring, brighter in the middle of its band.
func _hoop() -> ArrayMesh:
	var s := SurfaceTool.new()
	s.begin(Mesh.PRIMITIVE_TRIANGLES)
	var bands := [[1.45, 0.0], [1.6, 0.6], [1.78, 0.35], [1.95, 0.55], [2.05, 0.0]]
	for i in 48:
		for b in bands.size() - 1:
			for c: Array in [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]:
				var a: float = (i + c[0]) / 48.0 * TAU
				s.set_normal(Vector3.UP)
				s.set_color(Color(0.8, 0.68, 0.58, bands[b + c[1]][1]))
				s.add_vertex(Vector3(cos(a), 0, sin(a)) * bands[b + c[1]][0])
	var dust := StandardMaterial3D.new()
	dust.vertex_color_use_as_albedo = true
	dust.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	dust.cull_mode = BaseMaterial3D.CULL_DISABLED
	dust.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	s.set_material(dust)
	return s.commit()

func _many(mesh: Mesh) -> MultiMesh:
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_colors = true
	mm.use_custom_data = true
	mm.mesh = mesh
	mm.instance_count = ROOM
	mm.visible_instance_count = 0
	mm.custom_aabb = AABB(Vector3.ONE * -1e6, Vector3.ONE * 2e6)
	var m := MultiMeshInstance3D.new()
	m.multimesh = mm
	m.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(m)
	return mm

func open(place: Vector3i) -> void:
	visible = true
	layer.visible = true
	near = 0.0
	push = Vector3.ZERO
	fingers.clear()
	choose(place)
	var s: Vector4 = main.world.planet_spot(place)
	eye = Vector3(s.x, s.y, s.z)
	camera.position = eye + Vector3(0, 0, AWAY)
	camera.make_current()

func close() -> void:
	visible = false
	layer.visible = false

func choose(place: Vector3i) -> void:
	chosen = place
	if main.hud: main.hud.place_changed()

func go_to(place: Vector3i) -> void:
	choose(place)
	var s: Vector4 = main.world.planet_spot(place)
	push = Vector3.ZERO
	# Far places: jump close, then glide in, so it never takes long.
	var there := Vector3(s.x, s.y, s.z)
	if eye.distance_to(there) > 200.0: eye = there + (eye - there).normalized() * 90.0 * Vector3(1, 1, 0.3)
	if fly: fly.kill()
	fly = create_tween().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
	fly.tween_property(self, "eye", there, 1.1)

func dive(place: Vector3i) -> void:
	if chosen != place: go_to(place)
	var s: Vector4 = main.world.planet_spot(place)
	if fly: fly.kill()
	push = Vector3.ZERO
	fly = create_tween().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_IN_OUT)
	fly.tween_property(self, "eye", Vector3(s.x, s.y, s.z), 0.35)
	fly.tween_property(self, "near", 1.0, 0.95)
	await fly.finished

func _process(delta: float) -> void:
	if not visible: return
	if fingers.is_empty(): eye += push * delta
	push = push.lerp(Vector3.ZERO, minf(1.0, delta * 3.0))
	var r: float = main.world.planet_spot(chosen).w
	var far := lerpf(AWAY, r * 1.25, near)
	camera.position = eye + Vector3(sin(main.clock * 0.13) * 1.2, 0.0, far)
	camera.look_at(eye)
	camera.v_offset = -far * 0.17 * (1.0 - near) if main.hud.tall() else 0.0
	camera.h_offset = 0.0
	var view := get_viewport().get_visible_rect().size
	var across := clampi(int(ceil(2.0 * view.x / view.y)) + 1, 2, 5)
	_fill(balls, main.world.planet_buffer(eye, across, 3, 4, false, ROOM))
	_fill(rings, main.world.planet_buffer(eye, across, 3, 4, true, ROOM))
	names.queue_redraw()

func _fill(mm: MultiMesh, b: PackedFloat32Array) -> void:
	mm.visible_instance_count = int(b[0])
	mm.buffer = b.slice(1)

func touch(e: InputEvent) -> void:
	if main.going: return
	if e is InputEventScreenTouch:
		if e.pressed:
			fingers[e.index] = e.position
			drag = 0.0 if fingers.size() == 1 else 99.0
			if fly: fly.kill()
			push = Vector3.ZERO
		else:
			fingers.erase(e.index)
			if drag < 12.0: _tap(e.position)
	elif e is InputEventScreenDrag and fingers.has(e.index):
		var before := fingers.duplicate()
		fingers[e.index] = e.position
		var k := 2.0 * AWAY * tan(deg_to_rad(camera.fov / 2.0)) / get_viewport().get_visible_rect().size.y
		if fingers.size() == 1:
			drag += e.relative.length()
			var d := Vector3(-e.relative.x, e.relative.y, 0.0) * k
			eye += d
			push = push.lerp(d / maxf(get_process_delta_time(), 0.004), 0.3)
		elif fingers.size() == 2:
			var f := fingers.keys()
			var a: float = before[f[0]].distance_to(before[f[1]])
			var b: float = fingers[f[0]].distance_to(fingers[f[1]])
			eye.z -= (b - a) * 0.12 # pinch to fly deeper
	elif e is InputEventMouseButton and e.pressed:
		if e.button_index == MOUSE_BUTTON_WHEEL_UP: eye.z -= 4.0
		elif e.button_index == MOUSE_BUTTON_WHEEL_DOWN: eye.z += 4.0

func _tap(p: Vector2) -> void:
	var best := 70.0
	var hit := chosen
	for q: Vector3i in main.world.near_planets(eye, 4, 4):
		var s: Vector4 = main.world.planet_spot(q)
		var d := camera.unproject_position(Vector3(s.x, s.y, s.z)).distance_to(p)
		if d < best:
			best = d
			hit = q
	if best < 70.0:
		main.feel.play("select", -2.0, 0.85 + 0.3 * absf(sin(hit.x * 1.7 + hit.y * 2.9 + hit.z)))
		main.feel.buzz(14, 0.4)
		go_to(hit)
