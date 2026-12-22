shader_type spatial;
render_mode specular_disabled;
#include "res://shaders/bend.gdshaderinc"

// UV.x says which limb a vertex belongs to, UV.y where that limb is in its cycle, UV2 where it joins the body.
// Anything closer than this is cut away, so trees never hide the body you are in.
uniform float near_cut = 0.0;
uniform mat3 alien = mat3(1.0);
varying vec3 tint;

mat2 turn(float a) { float c = cos(a), s = sin(a); return mat2(vec2(c, s), vec2(-s, c)); }

void vertex() {
	float t = world_time + INSTANCE_CUSTOM.x, m = INSTANCE_CUSTOM.y;
	int limb = int(UV.x + 0.5);
	if (limb == 1 || limb == 2) { // wings, slow or fast
		float side = UV.y, a = limb == 1 ? sin(t * 5.0) * 0.45 * m + 0.12 : sin(t * 34.0) * 0.8 * m;
		vec2 p = VERTEX.yz - UV2; p = turn(-side * a) * p; VERTEX.yz = p + UV2; NORMAL.yz = turn(-side * a) * NORMAL.yz;
	} else if (limb == 3) { // legs
		float a = sin(t * 9.0 + UV.y) * 0.6 * m;
		VERTEX.xy = turn(a) * (VERTEX.xy - UV2) + UV2; NORMAL.xy = turn(a) * NORMAL.xy;
	} else if (limb == 4) { // tail
		VERTEX.xz = turn(sin(t * 4.0) * 0.4) * (VERTEX.xz - vec2(UV2.x, 0.0)) + vec2(UV2.x, 0.0);
	} else if (limb == 5) { // stem or trunk, swaying more with height
		VERTEX.x += sin(world_time * 1.1 + INSTANCE_CUSTOM.x) * 0.03 * VERTEX.y * VERTEX.y;
	}
	tint = clamp(alien * COLOR.rgb, 0.0, 2.0);
	if (!IN_SHADOW_PASS) POSITION = PROJECTION_MATRIX * bend(MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
}

void fragment() {
	if (-VERTEX.z < near_cut) discard;
	ALBEDO = tint * tint;
	ROUGHNESS = 1.0;
}
