shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled, shadows_disabled;
#include "res://shaders/bend.gdshaderinc"

uniform vec3 tone : source_color = vec3(0.17, 0.49, 0.65);
uniform float alpha = 0.7;
uniform float flow = 1.0;
uniform float glow = 0.0;
varying vec3 wp;

void vertex() {
	wp = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	POSITION = PROJECTION_MATRIX * bend(MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
}

void fragment() {
	float t = world_time * flow;
	vec2 p = wp.xz * 0.09;
	vec2 g = vec2(cos(p.x * 1.3 + p.y * 0.7 + t) + 0.6 * cos(p.x * 2.9 - p.y * 1.7 - t * 1.4), cos(p.y * 1.5 - p.x * 0.6 + t * 1.1) + 0.6 * cos(p.y * 3.1 + p.x * 1.9 + t * 1.6)) * 0.07 * flow;
	NORMAL = normalize((VIEW_MATRIX * vec4(normalize(vec3(g.x, 1.0, g.y)), 0.0)).xyz);
	ALBEDO = tone;
	EMISSION = tone * glow;
	ROUGHNESS = 0.12;
	SPECULAR = 0.6;
	ALPHA = alpha;
}
