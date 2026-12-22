// Curves the world away from the camera and folds it when space bends.
global uniform float bend_warp;
global uniform float bend_focus;
global uniform float world_time;

vec4 bend(vec4 v) {
	float far = max(0.0, -v.z - bend_focus);
	v.y += -far * far * 0.00016 + bend_warp * (far * far * 0.0011 + sin(v.x * 0.018 + world_time * 0.9) * bend_focus * 0.03 + sin(v.z * 0.03 - world_time * 1.3) * bend_focus * 0.018);
	return v;
}
