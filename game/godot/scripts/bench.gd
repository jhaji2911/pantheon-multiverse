## The milestone 1 test: 1,000 creatures for 15 minutes, watching for the phone slowing as it warms.
class_name Bench
extends Node

const TARGET := 1000
const GOAL_FPS := 30.0

var minutes := 15.0
var main: Node3D
var running := false
var elapsed := 0.0
var frames: PackedFloat32Array = []
var by_minute: Array[float] = []
var count := 0
var span := 0.0
var least := 0

func _init(m: Node3D) -> void:
	main = m

func toggle() -> void:
	if running: _finish(true)
	else: _begin()

func _begin() -> void:
	running = true
	elapsed = -3.0
	frames = []
	by_minute = []
	count = 0
	span = 0.0
	least = 1 << 30
	main.speed = 1.0
	main.world.fill(TARGET + 100)
	main.hud.stress.text = "Stop test"
	main.hud.say("Stress test: %d creatures for %d minutes. Keep the app open." % [TARGET, int(minutes)])

func _process(delta: float) -> void:
	if not running: return
	elapsed += delta
	if main.world.total() < TARGET: main.world.fill(TARGET + 100)
	if elapsed < 0.0: return # let the first frames settle
	least = mini(least, main.world.total())
	frames.append(delta)
	count += 1
	span += delta
	if span >= 60.0:
		by_minute.append(count / span)
		count = 0
		span = 0.0
	if elapsed >= minutes * 60.0: _finish(false)

func _finish(early: bool) -> void:
	running = false
	main.world.end_fill()
	main.hud.stress.text = "Stress test"
	if frames.is_empty(): return
	if span > 5.0: by_minute.append(count / span)
	var sorted := frames.duplicate()
	sorted.sort()
	var slow: float = sorted[int(sorted.size() * 0.99)]
	var worst: float = by_minute.min() if by_minute else frames.size() / elapsed
	var verdict := "Stopped early after %.1f minutes" % (elapsed / 60.0) if early else ("PASS" if worst >= GOAL_FPS else "FAIL")
	main.hud.show_report("%s\nAverage %.0f fps, slowest minute %.0f\n1 frame in 100 took over %.0f ms\nSim %.1f ms a step, at least %d creatures\nBy minute: %s\n%s, %s, %s" % [
		verdict, frames.size() / elapsed, worst, slow * 1000.0, main.world.step_ms(), least,
		" ".join(by_minute.map(func(f: float) -> String: return "%.0f" % f)),
		OS.get_model_name(), RenderingServer.get_video_adapter_name(), DisplayServer.window_get_size()])
