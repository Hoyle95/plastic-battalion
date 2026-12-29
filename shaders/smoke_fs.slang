#include "common.slang"

[shader("fragment")]
float4 fragment_main(float4 clip : SV_Position) : SV_Target
{
    Globals* g = push.globals;
    float depth = smoke_depth(int2(clip.xy));
    float2 at = (clip.xy - 0.5) * 0.5;
    int2 low = int2(floor(at));
    float2 f = at - float2(low);
    int2 edge = int2(g.half_resolution) - 1;
    float tolerance = max(0.1, depth * 4.0 * g.up_slope / g.resolution.y);
    float3 sum = 0.0;
    float weight = 0.0;
    for (int i = 0; i < 4; i++)
    {
        int2 step = int2(i & 1, i >> 1);
        float4 s = textures[SMOKE].Load(int3(clamp(low + step, 0, edge), 0));
        float off = (s.a - depth) / tolerance;
        float w = ((step.x == 1 ? f.x : 1.0 - f.x) * (step.y == 1 ? f.y : 1.0 - f.y) + 0.001) / (1.0 + off * off);
        sum += s.rgb * w;
        weight += w;
    }
    float3 smoke = sum / weight;
    if (smoke.b < 0.003)
        discard;
    float3 color = SOOT + (float3(0.026, 0.027, 0.03) * smoke.r + float3(0.03, 0.026, 0.022) * smoke.g) / smoke.b;
    return float4(squeeze(color), smoke.b);
}
