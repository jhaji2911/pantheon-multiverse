## Names and marks drawn over the planets in focus.
class_name MapNames
extends Control

var map: Node3D

func _draw() -> void:
	if map.near > 0.05: return
	var w: SimWorld = map.main.world
	var cam: Camera3D = map.camera
	var font := ThemeDB.fallback_font
	var awake := {}
	for i in w.awake_count():
		var a := w.awake_place(i)
		awake[Vector3i(a.x, a.y, a.z)] = true
	for q: Vector3i in w.near_planets(map.eye, 4, 4):
		var s := w.planet_spot(q)
		var p := Vector3(s.x, s.y, s.z)
		if p.z > map.eye.z + 4.0: continue
		var c := cam.unproject_position(p)
		if not Rect2(Vector2.ZERO, size).grow(60).has_point(c): continue
		var r := cam.unproject_position(p + Vector3(s.w, 0, 0)).distance_to(c) * 1.3
		var on: bool = q == map.chosen
		if on: draw_arc(c, r, 0, TAU, 48, Color("ff8566"), 3.0, true)
		elif awake.has(q): draw_arc(c, r, 0, TAU, 48, Color("fdf0e8aa"), 1.2, true)
		var t := w.place_name(q)
		var at := c + Vector2(-60, r + 16)
		draw_string_outline(font, at, t, HORIZONTAL_ALIGNMENT_CENTER, 120, 14, 6, Color("150c12"))
		draw_string(font, at, t, HORIZONTAL_ALIGNMENT_CENTER, 120, 14, Color("ff9c82") if on else Color("d3b3b4"))
