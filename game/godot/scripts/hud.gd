## Everything drawn over the world.
class_name Hud
extends CanvasLayer

const INK := Color("fdf0e8")
const SOFT := Color("d3b3b4")
const HOT := Color("ff8566")
const PANEL := Color("1c1118e0")
const RAISE := Color("402733")

const LAWS := [["gravity", "Gravity", 2.0], ["heat", "Heat", 2.0], ["light", "Starlight", 2.0], ["warp", "Space bend", 2.0], ["mutation", "Mutation", 2.0], ["seasons", "Seasons", 2.0], ["slice", "4th axis", 1.0]]
const WISHES := ["Frozen", "Burning", "Weightless", "Crushing", "Folded", "Like home", "Strangest", "Anywhere"]

var main: Node3D
var title: Label
var info: Label
var meter: Label
var toast: Label
var toast_left := 0.0
var veil := ColorRect.new()
var report: PanelContainer
var report_text: Label
var wait := 0.0

# In a world
var world_panel: PanelContainer
var body_box: VBoxContainer
var body_text: Label
var energy: ProgressBar
var pace: Button
var law_panel: PanelContainer
var sliders := {}
var law_words := {}
var more_panel: PanelContainer
var futures: HBoxContainer
var stress: Button

# On the map
var map_panel: PanelContainer
var place_name: Label
var place_story: Label
var place_bars := {}
var awake_row: HBoxContainer
var awake_key := ""
var next_picture := 0
var wish_count := 0

func build(m: Node3D) -> void:
	main = m
	layer = 2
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
	title = _label(where, "", 24, INK)
	info = _label(where, "", 14, SOFT)
	var gap := _box(Control.new(), top)
	gap.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	meter = _label(_panel(top), "", 13, SOFT)
	meter.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	toast = _label(col, "", 16, INK)
	toast.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	toast.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	toast.add_theme_constant_override("outline_size", 8)
	toast.add_theme_color_override("font_outline_color", Color("1c1118"))
	var fill := _box(Control.new(), col)
	fill.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_build_report(col)
	_build_laws(col)
	_build_more(col)
	_build_world(col)
	_build_map(col)
	veil.color = Color("fff4ea00")
	veil.set_anchors_preset(Control.PRESET_FULL_RECT)
	veil.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(veil)
	arrived()
	mode_changed()
	say("Drag to move. Tap a creature to become it.")

func _build_report(col: Node) -> void:
	report = _panel(col)
	report.visible = false
	var rep := _box(VBoxContainer.new(), report)
	report_text = _label(rep, "", 15, INK)
	report_text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var rr := _box(HBoxContainer.new(), rep)
	_button(rr, "Copy results", func() -> void: DisplayServer.clipboard_set(report_text.text); say("Copied"))
	_button(rr, "Close", func() -> void: report.visible = false)

func _build_laws(col: Node) -> void:
	law_panel = _panel(col)
	law_panel.visible = false
	var box := _box(VBoxContainer.new(), law_panel)
	for l: Array in LAWS:
		var row := _box(HBoxContainer.new(), box)
		var n := _label(row, l[1], 15, INK)
		n.custom_minimum_size.x = 92
		var s := HSlider.new()
		s.max_value = l[2]
		s.step = 0.01
		s.custom_minimum_size = Vector2(60, 40)
		s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(s)
		sliders[l[0]] = s
		law_words[l[0]] = _label(row, "", 13, SOFT)
		law_words[l[0]].custom_minimum_size.x = 72
		law_words[l[0]].horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		s.value_changed.connect(func(v: float) -> void:
			law_words[l[0]].text = _word(l[0], v)
			if l[0] != "slice": main.world.set_law(l[0], v)
			var notch := int(v * 10.0)
			if s.get_meta("notch", -1) != notch:
				s.set_meta("notch", notch)
				main.feel.buzz(6, 0.25))
		if l[0] == "slice": s.drag_ended.connect(func(_c: bool) -> void: main.world.begin_slice(s.value))
	var row := _box(HBoxContainer.new(), box)
	_button(row, "Scramble", func() -> void:
		for l: Array in LAWS: sliders[l[0]].value = randf() * l[2]
		main.world.begin_slice(sliders["slice"].value))
	_button(row, "Calm", func() -> void:
		for l: Array in LAWS: if l[0] != "slice": sliders[l[0]].value = 0.0 if l[0] == "warp" else 1.0)

func _build_more(col: Node) -> void:
	more_panel = _panel(col)
	more_panel.visible = false
	var box := _box(VBoxContainer.new(), more_panel)
	var row := _box(HBoxContainer.new(), box)
	var sound := _button(row, "", func() -> void: pass )
	var buzz := _button(row, "", func() -> void: pass )
	var show := func() -> void:
		sound.text = "Sound on" if main.feel.sound else "Sound off"
		buzz.text = "Haptics on" if main.feel.haptics else "Haptics off"
	sound.pressed.connect(func() -> void: main.feel.set_sound(not main.feel.sound); show.call())
	buzz.pressed.connect(func() -> void: main.feel.set_haptics(not main.feel.haptics); show.call())
	show.call()
	_label(box, "Futures of this universe", 14, SOFT)
	futures = _box(HBoxContainer.new(), box)
	stress = _button(box, "Stress test", main.bench.toggle)

func _build_world(col: Node) -> void:
	world_panel = _panel(col)
	var low := _box(VBoxContainer.new(), world_panel)
	body_box = _box(VBoxContainer.new(), low)
	body_text = _label(body_box, "", 17, INK)
	energy = ProgressBar.new()
	energy.show_percentage = false
	energy.custom_minimum_size.y = 8
	body_box.add_child(energy)
	var br := _box(HBoxContainer.new(), body_box)
	_hot(_button(br, "Shift reality", main.shift_reality))
	_button(br, "Eye view", func() -> void: main.eye_view = not main.eye_view)
	_button(br, "Leave", main.leave)
	_label(low, "Become", 14, SOFT)
	var pick := _box(HBoxContainer.new(), low)
	for k in 5: _button(pick, main.world.kind_name(k), main.become.bind(k))
	var row := _box(HBoxContainer.new(), low)
	_hot(_button(row, "Multiverse", main.open_map))
	_button(row, "Laws", func() -> void: _toggle(law_panel))
	pace = _button(row, "1x", func() -> void:
		main.speed = {1.0: 3.0, 3.0: 0.0, 0.0: 1.0}[main.speed]
		pace.text = {1.0: "1x", 3.0: "3x", 0.0: "Paused"}[main.speed])
	_button(row, "More", func() -> void: _toggle(more_panel))

func _build_map(col: Node) -> void:
	map_panel = _panel(col)
	var box := _box(VBoxContainer.new(), map_panel)
	var head := _box(HBoxContainer.new(), box)
	var words := _box(VBoxContainer.new(), head)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	place_name = _label(words, "", 21, INK)
	place_story = _label(words, "", 14, SOFT)
	place_story.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	var go := _hot(_button(head, "Enter", func() -> void: main.enter_place(main.map.chosen)))
	go.size_flags_horizontal = Control.SIZE_SHRINK_END
	go.custom_minimum_size.x = 90
	var bars := GridContainer.new()
	bars.columns = 4
	bars.add_theme_constant_override("h_separation", 8)
	_box(bars, box)
	for i in 6:
		_label(bars, LAWS[i][1], 13, SOFT)
		var b := ProgressBar.new()
		b.show_percentage = false
		b.max_value = 2.0
		b.custom_minimum_size.y = 8
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		bars.add_child(b)
		place_bars[i] = b
	_scroll_row(box, func(row: HBoxContainer) -> void:
		for i in WISHES.size(): _button(row, WISHES[i], _wish.bind(i)), 50)
	_label(box, "Alive right now", 14, SOFT)
	_scroll_row(box, func(row: HBoxContainer) -> void: awake_row = row, 112)

func _scroll_row(parent: Node, fill: Callable, tall_by: int) -> void:
	var s := ScrollContainer.new()
	s.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	s.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_SHOW_NEVER
	s.custom_minimum_size.y = tall_by
	parent.add_child(s)
	fill.call(_box(HBoxContainer.new(), s))

func _toggle(p: PanelContainer) -> void:
	var on := not p.visible
	law_panel.visible = false
	more_panel.visible = false
	p.visible = on

func _word(law: String, v: float) -> String:
	if law == "slice": return "Slice %d" % roundi(v * 100)
	var ends: Array = {"gravity": ["Weightless", "Crushing"], "heat": ["Frozen", "Burning"], "light": ["Dark", "Blinding"], "warp": ["Flat", "Folded"], "mutation": ["Stable", "Wild"], "seasons": ["None", "Extreme"]}[law]
	return ends[0] if v < 0.35 else ends[1] if v > 1.65 else "Bent" if law == "warp" else "Low" if v < 0.8 else "High" if v > 1.2 else "Earth-like"

func _wish(i: int) -> void:
	wish_count += 1
	var corner := Vector3i(randi_range(-20000, 20000), randi_range(-20000, 20000), main.map.chosen.z)
	main.map.go_to(main.world.find_place(i, corner))

## Called whenever we find ourselves in another universe or timeline.
func arrived() -> void:
	title.text = main.world.title()
	for l: Array in LAWS:
		sliders[l[0]].set_value_no_signal(main.world.law(l[0]))
		law_words[l[0]].text = _word(l[0], main.world.law(l[0]))
	for c in futures.get_children(): c.queue_free()
	var here: Vector3i = main.world.place()
	for i in main.world.awake_count():
		var a: Vector4i = main.world.awake_place(i)
		if Vector3i(a.x, a.y, a.z) != here: continue
		var b := _button(futures, "Original" if a.w == 0 else "Future %d" % (a.w + 1), main.enter_place.bind(here, a.w))
		if i == 0: b.disabled = true
	_hot(_button(futures, "Split", main.split_timeline))
	body_changed()

func mode_changed() -> void:
	var m: bool = main.on_map
	world_panel.visible = not m
	map_panel.visible = m
	law_panel.visible = false
	more_panel.visible = false
	meter.get_parent().visible = not m
	title.text = "Multiverse" if m else main.world.title()
	if m: info.text = "Drag to explore. Pinch to go deeper."
	place_changed()

func place_changed() -> void:
	var p: Vector3i = main.map.chosen
	place_name.text = main.world.place_name(p)
	place_story.text = main.world.place_story(p)
	var l: PackedFloat32Array = main.world.place_laws(p)
	for i in 6: place_bars[i].value = l[i]

func tall() -> bool:
	var r := get_viewport().get_visible_rect().size
	return r.y > r.x

func fade(to: float, seconds: float) -> void:
	var t := create_tween()
	t.tween_property(veil, "color:a", to, seconds)
	await t.finished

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
	t.set_stylebox("grabber_area", "HSlider", bar)
	t.set_stylebox("grabber_area_highlight", "HSlider", bar)
	var rail := back.duplicate()
	rail.content_margin_top = 4
	rail.content_margin_bottom = 4
	t.set_stylebox("slider", "HSlider", rail)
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
	b.pressed.connect(func() -> void: main.feel.tap())
	b.pressed.connect(act)
	parent.add_child(b)
	return b

func _hot(b: Button) -> Button:
	var s := StyleBoxFlat.new()
	s.bg_color = HOT
	s.set_corner_radius_all(10)
	s.content_margin_left = 9
	s.content_margin_right = 9
	for n: String in ["normal", "hover", "pressed"]: b.add_theme_stylebox_override(n, s)
	for n: String in ["font_color", "font_hover_color", "font_pressed_color"]: b.add_theme_color_override(n, Color("2a0d07"))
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
	if main.on_map:
		_show_awake()
		return
	info.text = "Year %d, %s, %d°C" % [w.year(), w.season_name().to_lower(), w.celsius(main.at.x, main.at.y)]
	meter.text = "%d fps\n%d alive\n%.1f ms sim" % [Engine.get_frames_per_second(), w.total(), w.step_ms()]
	if not main.you.is_empty():
		var y: PackedFloat32Array = main.you
		body_text.text = "You are a%s %s, generation %d%s" % ["n" if y[1] == 2.0 else "", w.kind_name(int(y[1])), int(y[9]), ", sick" if y[10] > 0.0 else ""]
		energy.value = y[7]

## Live pictures of the universes that are awake, one refreshed at a time.
func _show_awake() -> void:
	var w: SimWorld = main.world
	var key := ""
	for i in w.awake_count(): key += str(w.awake_place(i))
	if key != awake_key:
		awake_key = key
		for c in awake_row.get_children(): c.free()
		for i in w.awake_count():
			var a := w.awake_place(i)
			var b := _button(awake_row, w.awake_title(i), main.enter_place.bind(Vector3i(a.x, a.y, a.z), a.w))
			b.custom_minimum_size = Vector2(84, 108)
			b.icon = _picture(i)
			b.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
			b.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
			b.add_theme_font_size_override("font_size", 13)
	elif awake_row.get_child_count() > 0:
		next_picture = (next_picture + 1) % awake_row.get_child_count()
		(awake_row.get_child(next_picture) as Button).icon = _picture(next_picture)

func _picture(i: int) -> ImageTexture:
	return ImageTexture.create_from_image(main.world.awake_picture(i, 64))

func show_report(text: String) -> void:
	report_text.text = text
	report.visible = true
