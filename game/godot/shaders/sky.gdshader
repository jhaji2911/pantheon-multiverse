shader_type sky;

uniform vec3 top : source_color;
uniform vec3 low : source_color;
uniform vec3 sun_dir;
uniform vec3 sun_tone : source_color;
uniform float night = 0.0;

float h3(vec3 p) { return fract(sin(dot(p, vec3(12.9, 78.2, 37.7))) * 43758.5); }

void sky() {
	vec3 n = EYEDIR;
	float a = max(0.0, dot(n, sun_dir));
	vec3 c = mix(low, top, pow(clamp(n.y * 1.5 + 0.06, 0.0, 1.0), 0.6));
	c += sun_tone * (pow(a, 900.0) * 2.0 + pow(a, 24.0) * 0.25);
	if (night > 0.05) {
		vec3 g = floor(n * 170.0);
		c += step(0.9965, h3(g)) * night * smoothstep(0.55, 0.0, length(fract(n * 170.0) - 0.5));
	}
	COLOR = c;
}
