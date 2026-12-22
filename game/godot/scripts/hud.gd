## Everything drawn over the world.
class_name Hud
extends CanvasLayer

const INK := Color("fdf0e8")
const SOFT := Color("d3b3b4")
const HOT := Color("ff8566")
const PANEL := Color("1c1118e0")
const RAISE := Color("402733")

var main: Node3D
var title: Label
var info: Label
var meter: Label
var toast: Label
var toast_left := 0.0
var pick_row: HBoxContainer
var body_box: VBoxContainer
var body_text: Label
var energy: ProgressBar
var eye: Button
var stress: Button
var report: PanelContainer
var report_text: Label
var wait := 0.0

func build(m: Node3D) -> void:
	main = m
	var root := MarginContainer.new()
	root.set_anchors_preset(Control.PRESET_FULL_RECT)
	root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.theme = _theme()
	add_child(root)
	_fit(root)
	get_viewport().size_changed.connect(_fit.bind(root))
	var col := _box(VBoxContainer.new(), root)
	var top := _box(HBoxContainer.new(), col)
	var where := _box(VBoxContainer.new(), _panel(top))
	title = _label(where, "Home", 24, INK)
	info = _label(where, "", 14, SOFT)
	var gap := _box(Control.new(), top)
	gap.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	meter = _label(_panel(top), "", 13, SOFT)
	meter.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	toast = _label(col, "Drag to move. Tap a creature to become it.", 16, INK)
	toast.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	toast.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	toast.add_theme_constant_override("outline_size", 8)
	toast.add_theme_color_override("font_outline_color", Color("1c1118"))
	toast_left = 6.0
	var fill := _box(Control.new(), col)
	fill.size_flags_vertical = Control.SIZE_EXPAND_FILL
	report = _panel(col)
	report.visible = false
	var rep := _box(VBoxContainer.new(), report)
	report_text = _label(rep, "", 15, INK)
	report_text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var rr := _box(HBoxContainer.new(), rep)
	_button(rr, "Copy results", func() -> void: DisplayServer.clipboard_set(report_text.text); say("Copied"))
	_button(rr, "Close", func() -> void: report.visible = false)
	var low := _box(VBoxContainer.new(), _panel(col))
	body_box = _box(VBoxContainer.new(), low)
	body_text = _label(body_box, "", 17, INK)
	energy = ProgressBar.new()
	energy.show_percentage = false
	energy.custom_minimum_size.y = 8
	body_box.add_child(energy)
	var br := _box(HBoxContainer.new(), body_box)
	eye = _button(br, "Eye view", func() -> void: main.eye_view = not main.eye_view)
	_button(br, "Leave body", main.leave)
	var pick := _box(VBoxContainer.new(), low)
	_label(pick, "Become", 14, SOFT)
	pick_row = _box(HBoxContainer.new(), pick)
	for k in 5: _button(pick_row, main.world.kind_name(k), main.become.bind(k))
	var row := _box(HBoxContainer.new(), low)
	for s: Array in [["Pause", 0.0], ["1x", 1.0], ["3x", 3.0]]: _button(row, s[0], func() -> void: main.speed = s[1])
	stress = _button(row, "Stress test", main.bench.toggle)
	stress.add_theme_color_override("font_color", HOT)
	body_changed()

func _fit(root: MarginContainer) -> void:
	var win := DisplayServer.window_get_size()
	var safe := DisplayServer.get_display_safe_area()
	var k := root.get_viewport_rect().size.x / maxf(1.0, win.x)
	var phone := OS.has_feature("mobile")
	root.add_theme_constant_override("margin_top", 12 + int(safe.position.y * k if phone else 0.0))
	root.add_theme_constant_override("margin_bottom", 12 + int(maxf(0.0, win.y - safe.end.y) * k if phone else 0.0))
	root.add_theme_constant_override("margin_left", 12)
	root.add_theme_constant_override("margin_right", 12)

func _theme() -> Theme:
	var t := Theme.new()
	t.default_font_size = 15
	for s: Array in [["normal", RAISE], ["hover", RAISE.lightened(0.1)], ["pressed", HOT.darkened(0.3)]]:
		var b := StyleBoxFlat.new()
		b.bg_color = s[1]
		b.set_corner_radius_all(10)
		b.content_margin_left = 9
		b.content_margin_right = 9
		t.set_stylebox(s[0], "Button", b)
	t.set_stylebox("focus", "Button", StyleBoxEmpty.new())
	t.set_color("font_color", "Button", INK)
	var bar := StyleBoxFlat.new()
	bar.bg_color = HOT
	bar.set_corner_radius_all(4)
	t.set_stylebox("fill", "ProgressBar", bar)
	var back := bar.duplicate()
	back.bg_color = RAISE
	t.set_stylebox("background", "ProgressBar", back)
	return t

func _box(c: Control, parent: Node) -> Control:
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	parent.add_child(c)
	return c

func _panel(parent: Node) -> PanelContainer:
	var p := PanelContainer.new()
	var s := StyleBoxFlat.new()
	s.bg_color = PANEL
	s.set_corner_radius_all(14)
	s.set_content_margin_all(10)
	p.add_theme_stylebox_override("panel", s)
	p.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	parent.add_child(p)
	return p

func _label(parent: Node, text: String, size: int, tone: Color) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", tone)
	parent.add_child(l)
	return l

func _button(parent: Node, text: String, act: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.custom_minimum_size.y = 46
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.pressed.connect(act)
	parent.add_child(b)
	return b

func say(text: String) -> void:
	toast.text = text
	toast_left = 4.0

func body_changed() -> void:
	body_box.visible = not main.you.is_empty()

func _process(delta: float) -> void:
	toast_left -= delta
	toast.modulate.a = clampf(toast_left * 2.0, 0.0, 1.0)
	wait -= delta
	if wait > 0.0: return
	wait = 0.25
	var w: SimWorld = main.world
	info.text = "Year %d, %s, %d°C" % [w.year(), w.season_name().to_lower(), w.celsius(main.at.x, main.at.y)]
	meter.text = "%d fps\n%d alive\n%.1f ms sim" % [Engine.get_frames_per_second(), w.total(), w.step_ms()]
	if not main.you.is_empty():
		var y: PackedFloat32Array = main.you
		body_text.text = "You are a%s %s, generation %d%s" % ["n" if y[1] == 2.0 else "", w.kind_name(int(y[1])), int(y[9]), ", sick" if y[10] > 0.0 else ""]
		energy.value = y[7]
		if y[1] == 4.0: toast_left = maxf(toast_left, 0.0)

func show_report(text: String) -> void:
	report_text.text = text
	report.visible = true
