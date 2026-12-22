shader_type spatial;
render_mode specular_disabled;

global uniform float world_time;
// COLOR: starlight, unused, space bend. INSTANCE_CUSTOM: seed, heat, hue.
varying vec3 p;
varying flat vec4 law;
varying flat vec3 more;

float h(vec3 q) { q = fract(q * 0.3183 + 0.1); q *= 17.0; return fract(q.x * q.y * q.z * (q.x + q.y + q.z)); }
float vn(vec3 q) {
	vec3 i = floor(q), f = fract(q); f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(h(i), h(i + vec3(1, 0, 0)), f.x), mix(h(i + vec3(0, 1, 0)), h(i + vec3(1, 1, 0)), f.x), f.y),
		mix(mix(h(i + vec3(0, 0, 1)), h(i + vec3(1, 0, 1)), f.x), mix(h(i + vec3(0, 1, 1)), h(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

void vertex() {
	law = INSTANCE_CUSTOM;
	more = COLOR.rgb;
	p = NORMAL;
	// Folded universes ripple.
	VERTEX += NORMAL * more.b * 0.09 * sin(NORMAL.y * 9.0 + world_time * 2.0 + law.x);
}

void fragment() {
	float a = world_time * (0.1 + 0.12 * fract(law.x)), c = cos(a), s = sin(a);
	vec3 q = vec3(p.x * c - p.z * s, p.y, p.x * s + p.z * c), o = vec3(law.x);
	float v = vn(q * 1.5 + o) * 0.6 + vn(q * 3.7 + o) * 0.27 + vn(q * 9.0 + o) * 0.13;
	float t = law.y + 0.25 - p.y * p.y * 0.62 - max(0.0, v - 0.55) * 1.2;
	float dry = vn(q * 1.9 + o + 40.0);
	vec3 sea = mix(vec3(0.07, 0.2, 0.42), vec3(0.2, 0.5, 0.62), smoothstep(0.3, 0.5, v));
	vec3 land = mix(vec3(0.8, 0.68, 0.46), vec3(0.24, 0.48, 0.2), smoothstep(0.3, 0.6, dry));
	land = mix(land, vec3(0.5, 0.46, 0.42), smoothstep(0.62, 0.7, v));
	vec3 col = mix(sea, land, smoothstep(0.49, 0.505, v));
	float ca = cos(law.z), sa = sin(law.z);
	col = mat3(vec3(0.213 + ca * 0.787 - sa * 0.213, 0.213 - ca * 0.213 + sa * 0.143, 0.213 - ca * 0.213 - sa * 0.787),
		vec3(0.715 - ca * 0.715 - sa * 0.715, 0.715 + ca * 0.285 + sa * 0.14, 0.715 - ca * 0.715 + sa * 0.715),
		vec3(0.072 - ca * 0.072 + sa * 0.928, 0.072 - ca * 0.072 - sa * 0.283, 0.072 + ca * 0.928 + sa * 0.072)) * col;
	float lava = smoothstep(1.5, 1.65, t);
	col = mix(col, v < 0.5 ? vec3(0.95, 0.35, 0.08) : mix(vec3(0.42, 0.25, 0.2), vec3(0.24, 0.17, 0.16), dry), lava);
	col = mix(col, vec3(0.93, 0.96, 0.98), smoothstep(0.62, 0.5, t));
	float cloud = smoothstep(0.5, 0.95, vn(vec3(q.x * 2.2, q.y * 4.5, q.z * 2.2) + o + world_time * 0.04) * 0.75 + v * 0.45);
	col = mix(col, vec3(0.97), cloud * 0.7 * (1.0 - lava));
	ALBEDO = col * col * (0.35 + more.r * 0.9);
	float rim = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 3.0);
	EMISSION = rim * mix(vec3(0.25, 0.5, 0.8), vec3(1.0, 0.4, 0.15), lava) * 0.5 + (v < 0.5 ? lava * vec3(0.7, 0.16, 0.02) : vec3(0.0));
	ROUGHNESS = 1.0;
}
