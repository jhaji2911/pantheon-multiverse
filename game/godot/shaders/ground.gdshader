shader_type spatial;
render_mode specular_disabled;
#include "res://shaders/bend.gdshaderinc"

uniform sampler2D land : repeat_enable, filter_linear_mipmap;
uniform float world_size = 2560.0;
uniform float heat = 1.0;
uniform float texel = 0.001;
uniform mat3 alien = mat3(1.0);
varying vec2 at;

const float SEA = 0.44;

void vertex() {
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz / world_size;
	if (!IN_SHADOW_PASS) POSITION = PROJECTION_MATRIX * bend(MODELVIEW_MATRIX * vec4(VERTEX, 1.0));
}

// The biome comes from temperature, rainfall and height. Keep in step with sim::terrain::paint.
void fragment() {
	vec2 hr = texture(land, at).rg;
	float v = hr.r, w = hr.g;
	float t = heat + 0.2 * cos(6.28318 * (fract(at.y) - 0.5)) - 0.03 - max(0.0, v - 0.5) * 1.1;
	vec3 c;
	if (v < SEA) {
		float e = sqrt(clamp((SEA - v) / 0.13, 0.0, 1.0));
		c = mix(vec3(0.59, 0.63, 0.51), vec3(0.17, 0.23, 0.33), e);
		c = mix(c, vec3(0.88, 0.93, 0.96), clamp((0.62 - t) * 5.0, 0.0, 0.96));
		c = mix(c, vec3(0.74, 0.27, 0.09), clamp((t - 1.62) * 5.0, 0.0, 1.0));
	} else {
		c = mix(vec3(0.59, 0.56, 0.41), vec3(0.8, 0.67, 0.45), clamp((t - 0.75) * 1.6, 0.0, 1.0));
		float veg = clamp((w - 0.22) * 2.0, 0.0, 1.0) * clamp((t - 0.55) * 4.0, 0.0, 1.0) * clamp((1.75 - t) * 3.0, 0.0, 1.0);
		c = mix(c, mix(vec3(0.41, 0.52, 0.26), vec3(0.24, 0.43, 0.19), w), veg);
		c = mix(c, vec3(0.87, 0.81, 0.64), clamp(1.0 - (v - SEA) / 0.023, 0.0, 1.0));
		c = mix(c, vec3(0.49, 0.45, 0.42), clamp((v - 0.62) * 11.0, 0.0, 0.95));
		c = mix(c, vec3(0.23, 0.17, 0.16), clamp((t - 1.62) * 4.0, 0.0, 0.9));
		c = mix(c, vec3(0.94, 0.96, 0.98), clamp((0.64 - t) * 6.0 + (w - 0.5) * 0.6, 0.0, 0.96));
		c *= 1.0 + clamp((v - texture(land, at - vec2(texel)).r) * 22.0, -0.3, 0.25);
	}
	c = clamp(alien * c, 0.0, 1.0);
	ALBEDO = c * c;
	ROUGHNESS = 1.0;
}
