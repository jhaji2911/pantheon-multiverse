## Builds the creature and plant meshes from simple solids.
## Limb numbers and pivots go into UV and UV2, where life.gdshader reads them.
class_name Shapes

var _v := PackedVector3Array()
var _n := PackedVector3Array()
var _c := PackedColorArray()
var _uv := PackedVector2Array()
var _uv2 := PackedVector2Array()
var _limb := Vector2.ZERO
var _pivot := Vector2.ZERO

static var _ball: Array
static var _dot: Array
static var _cone: Array
static var _rod: Array
static var _blob: Array

static func _solids() -> void:
	if _ball: return
	_ball = _sphere(12, 6)
	_dot = _sphere(6, 3)
	_blob = _sphere(7, 4)
	_cone = _tube(0.0, 7)
	_rod = _tube(0.8, 6)

static func _sphere(sides: int, rings: int) -> Array:
	var m := SphereMesh.new()
	m.radius = 1.0
	m.height = 2.0
	m.radial_segments = sides
	m.rings = rings
	return m.get_mesh_arrays()

static func _tube(top: float, sides: int) -> Array:
	var m := CylinderMesh.new()
	m.top_radius = top
	m.bottom_radius = 1.0
	m.height = 1.0
	m.radial_segments = sides
	m.rings = 0
	return m.get_mesh_arrays()

func limb(kind: int, phase := 0.0, pivot := Vector2.ZERO) -> Shapes:
	_limb = Vector2(kind, phase)
	_pivot = pivot
	return self

func add(solid: Array, colour: String, pos: Vector3, size: Vector3, rot := Vector3.ZERO) -> Shapes:
	var b := Basis.from_euler(rot, EULER_ORDER_XYZ) * Basis.from_scale(size)
	var nb := b.inverse().transposed()
	var verts: PackedVector3Array = solid[Mesh.ARRAY_VERTEX]
	var norms: PackedVector3Array = solid[Mesh.ARRAY_NORMAL]
	var tone := Color(colour)
	for i: int in solid[Mesh.ARRAY_INDEX]:
		var n := (nb * norms[i]).normalized()
		_v.append(b * verts[i] + pos)
		_n.append(n)
		_c.append(tone.lightened(0.08) if n.y < -0.35 else tone)
		_uv.append(_limb)
		_uv2.append(_pivot)
	return self

func ball(colour: String, pos: Vector3, size: Vector3, rot := Vector3.ZERO) -> Shapes:
	return add(_ball, colour, pos, size, rot)

func dot(colour: String, pos: Vector3, r: float) -> Shapes:
	return add(_dot, colour, pos, Vector3(r, r, r))

func eyes(x: float, y: float, z: float, r: float) -> Shapes:
	for s: float in [1.0, -1.0]:
		dot("16100f", Vector3(x, y, z * s), r)
		dot("ffffff", Vector3(x + r * 0.55, y + r * 0.5, z * s), r * 0.35)
	return self

func legs(colour: String, front: float, back: float, z: float, h: float) -> Shapes:
	for l: Array in [[front, z, 0.0], [front, -z, PI], [back, z, PI], [back, -z, 0.0]]:
		limb(3, l[2], Vector2(l[0], h))
		add(_rod, colour, Vector3(l[0], h * 0.5, l[1]), Vector3(0.15, h, 0.15))
		ball("2a1a1c", Vector3(l[0] + 0.07, 0.05, l[1]), Vector3(0.2, 0.09, 0.15))
	return limb(0)

func done(mat: Material) -> ArrayMesh:
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = _v
	a[Mesh.ARRAY_NORMAL] = _n
	a[Mesh.ARRAY_COLOR] = _c
	a[Mesh.ARRAY_TEX_UV] = _uv
	a[Mesh.ARRAY_TEX_UV2] = _uv2
	var m := ArrayMesh.new()
	m.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a)
	m.surface_set_material(0, mat)
	return m

static func creature(kind: int, mat: Material) -> ArrayMesh:
	_solids()
	var s := Shapes.new()
	match kind:
		0: # Glider
			s.ball("ff8a6b", Vector3.ZERO, Vector3(1.15, 0.3, 0.5)).ball("ff9d80", Vector3(0.95, 0.08, 0), Vector3(0.45, 0.27, 0.38))
			s.ball("ffd9c2", Vector3(0.1, -0.12, 0), Vector3(0.95, 0.24, 0.4)).add(_cone, "d8583c", Vector3(-1.75, 0, 0), Vector3(0.12, 1.7, 0.12), Vector3(0, 0, PI / 2)).eyes(1.2, 0.18, 0.24, 0.1)
			for q: float in [1.0, -1.0]:
				s.limb(1, q, Vector2(0.05, q * 0.3)).ball("ff8a6b", Vector3(-0.05, 0.05, q * 1.15), Vector3(0.72, 0.07, 0.95), Vector3(0, -q * 0.25, 0))
				s.ball("e56a4c", Vector3(-0.42, 0.05, q * 1.95), Vector3(0.38, 0.05, 0.62), Vector3(0, -q * 0.6, 0))
				for i in 3: s.dot("ffe0c8", Vector3(0.05 - i * 0.2, 0.12, q * (0.85 + i * 0.45)), 0.1)
		1: # Fang
			s.ball("e9ddc6", Vector3(-0.2, 1.05, 0), Vector3(1.2, 0.48, 0.46)).ball("f7eddc", Vector3(0.6, 1.12, 0), Vector3(0.66, 0.56, 0.52))
			s.ball("f7eddc", Vector3(1.4, 1.42, 0), Vector3(0.5, 0.36, 0.36), Vector3(0, 0, -0.2)).ball("d9c9ab", Vector3(1.85, 1.27, 0), Vector3(0.42, 0.19, 0.23)).dot("2a1a1c", Vector3(2.24, 1.28, 0), 0.09)
			for q: float in [1.0, -1.0]:
				s.add(_cone, "c9b48f", Vector3(1.22, 1.86, q * 0.22), Vector3(0.13, 0.42, 0.1), Vector3(q * 0.25, 0, 0.2)).add(_cone, "ffffff", Vector3(2.05, 1.06, q * 0.12), Vector3(0.05, 0.24, 0.05), Vector3(PI, 0, 0))
			for i in 4: s.ball("7c6650", Vector3(0.35 - i * 0.4, 1.12 - i * 0.02, 0), Vector3(0.07, 0.53 - i * 0.045, 0.5 - i * 0.03))
			s.eyes(1.68, 1.55, 0.24, 0.08).legs("d9c9ab", 0.65, -0.85, 0.3, 1.0)
			s.limb(4, 0.0, Vector2(-1.3, 0)).add(_cone, "cbb894", Vector3(-2.05, 1.25, 0), Vector3(0.15, 1.6, 0.15), Vector3(0, 0, PI / 2 - 0.1))
		2: # Echo
			s.ball("cf9be6", Vector3(-0.1, 1, 0), Vector3(0.95, 0.72, 0.7)).ball("ead2f4", Vector3(0, 0.76, 0), Vector3(0.8, 0.5, 0.6))
			s.ball("d9aeee", Vector3(0.8, 1.42, 0), Vector3(0.52, 0.46, 0.46)).ball("e7b7c9", Vector3(1.28, 1.34, 0), Vector3(0.14, 0.1, 0.13)).ball("b77fd2", Vector3(-1.02, 1.1, 0), Vector3(0.2, 0.2, 0.2))
			for q: float in [1.0, -1.0]:
				s.ball("b77fd2", Vector3(0.55, 2.2, q * 0.52), Vector3(0.13, 0.82, 0.46), Vector3(q * 0.42, 0, 0.15)).ball("f3c3d6", Vector3(0.63, 2.2, q * 0.52), Vector3(0.08, 0.64, 0.32), Vector3(q * 0.42, 0, 0.15))
			s.legs("b77fd2", 0.42, -0.55, 0.38, 0.7)
		3: # Mote, kept light because there are so many
			s.add(_blob, "ffd166", Vector3(-0.1, 0, 0), Vector3(0.95, 0.52, 0.5)).add(_blob, "ffdf94", Vector3(0.8, 0.06, 0), Vector3(0.42, 0.4, 0.4))
			for i in 2: s.add(_blob, "6b4318", Vector3(-0.5 + i * 0.5, 0, 0), Vector3(0.1, 0.51, 0.49))
			s.dot("16100f", Vector3(1.05, 0.16, 0.24), 0.13).dot("16100f", Vector3(1.05, 0.16, -0.24), 0.13)
			for q: float in [1.0, -1.0]: s.limb(2, q, Vector2(0.42, q * 0.15)).add(_blob, "fff3cf", Vector3(-0.1, 0.42, q * 0.9), Vector3(0.42, 0.03, 0.8), Vector3(0, -q * 0.3, 0))
		4: # Bloom
			s.limb(5).add(_rod, "4e8a3e", Vector3(0, 0.95, 0), Vector3(0.09, 1.9, 0.09)).ball("5f9f4a", Vector3(0.42, 0.55, 0.1), Vector3(0.5, 0.05, 0.2), Vector3(0, 0.2, 0.5)).ball("5f9f4a", Vector3(-0.4, 0.8, -0.1), Vector3(0.45, 0.05, 0.18), Vector3(0, 0.2, -0.5))
			for i in 14:
				var inner := i > 6
				var a := i / 7.0 * TAU + (0.45 if inner else 0.0)
				var k := 0.72 if inner else 1.05
				var up := 0.5 if inner else 0.18
				s.add(_blob, "ff92b4" if inner else "ff6f9c", Vector3(cos(a) * k * 0.75, 2 + up * 0.55, sin(a) * k * 0.75), Vector3(0.62 * k, 0.08, 0.34), Vector3(0, -a, up))
			s.ball("ffe08a", Vector3(0, 2.12, 0), Vector3(0.36, 0.24, 0.36))
	return s.done(mat)

static func plant(kind: int, mat: Material) -> ArrayMesh:
	_solids()
	var s := Shapes.new().limb(5)
	match kind:
		0:
			s.add(_rod, "8a7a70", Vector3(0, 0.55, 0), Vector3(0.13, 1.1, 0.13))
			for b: Array in [[0, 1.7, 0, 0.8, "e8e8e8"], [0.5, 1.35, 0.25, 0.5, "cfcfcf"], [-0.45, 1.4, -0.3, 0.52, "d8d8d8"], [-0.1, 2.15, 0.1, 0.5, "ffffff"]]:
				s.add(_blob, b[4], Vector3(b[0], b[1], b[2]), Vector3(b[3], b[3] * 0.86, b[3]))
		1:
			s.add(_rod, "8a7a70", Vector3(0, 0.3, 0), Vector3(0.11, 0.7, 0.11))
			for b: Array in [[0.9, 0.78, 1.1, "bdbdbd"], [1.5, 0.58, 1.0, "dadada"], [2.15, 0.36, 0.95, "ffffff"]]:
				s.add(_cone, b[3], Vector3(0, b[0], 0), Vector3(b[1], b[2], b[1]))
		2:
			s.add(_rod, "c2a98c", Vector3(0.05, 0.9, 0), Vector3(0.09, 1.9, 0.09), Vector3(0, 0, -0.06))
			for i in 7:
				var a := i / 7.0 * TAU
				s.add(_dot, "ffffff" if i % 2 else "d5d5d5", Vector3(0.1 + cos(a) * 0.62, 1.78, sin(a) * 0.62), Vector3(0.66, 0.05, 0.16), Vector3(0, -a, -0.42))
		3:
			for i in 7:
				var a := i * 2.4
				s.add(_cone, "ffffff" if i % 2 else "cfcfcf", Vector3(cos(a) * 0.24, 0.42, sin(a) * 0.24), Vector3(0.07, 0.95 - (i % 3) * 0.15, 0.07), Vector3(sin(a) * 0.45, 0, -cos(a) * 0.45))
	return s.done(mat)
