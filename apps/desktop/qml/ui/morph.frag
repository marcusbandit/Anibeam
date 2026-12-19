#version 440

// Liquid morph of a trigger into the pane it opens: two rounded boxes (the pill, the growing
// pane) joined by a smooth minimum, so the pill stretches into the pane like a drop and pulls
// back out of it. The approach is banditshell's blob field (components/blob/island.frag),
// cut down to a flat fill and a one pixel line. Rebuild with:
//   qsb --glsl "100es,120,150" --hlsl 50 --msl 12 -o morph.frag.qsb morph.frag

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    // width and height of the item in pixels
    vec4 size;
    // x, y, width, height of each box
    vec4 pill;
    vec4 bud;
    // pill radius, bud radius, neck (how far the join reaches), pill scale (0 gone, 1 whole)
    vec4 params;
    vec4 fillColour;
    vec4 lineColour;
};

float sdBox(vec2 p, vec2 halfSize, float radius) {
    float r = min(radius, min(halfSize.x, halfSize.y));
    vec2 q = abs(p) - halfSize + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - r;
}

float smin(float a, float b, float k) {
    if (k <= 0.0)
        return min(a, b);
    float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

void main() {
    vec2 p = qt_TexCoord0 * size.xy;

    vec2 budHalf = bud.zw * 0.5;
    float d = sdBox(p - (bud.xy + budHalf), budHalf, params.y);

    if (params.w > 0.001 && pill.z > 0.0 && pill.w > 0.0) {
        vec2 pillHalf = pill.zw * 0.5 * params.w;
        float dp = sdBox(p - (pill.xy + pill.zw * 0.5), pillHalf, params.x * params.w);
        d = smin(d, dp, params.z);
    }

    float aa = max(fwidth(d), 0.0001);
    float cover = 1.0 - smoothstep(-aa, aa, d);
    float ring = smoothstep(-1.0 - aa, -1.0 + aa, d) * cover;

    vec4 body = vec4(fillColour.rgb * fillColour.a, fillColour.a) * cover;
    vec4 line = vec4(lineColour.rgb * lineColour.a, lineColour.a) * ring;
    fragColor = (line + body * (1.0 - line.a)) * qt_Opacity;
}
