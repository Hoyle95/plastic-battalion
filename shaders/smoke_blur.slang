#include "common.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    int2 edge = int2(push.globals.half_resolution) - 1;
    if (any(int2(id) > edge))
        return;
    float depth = textures[SMOKE_RAW].Load(int3(id, 0)).a;
    float tolerance = max(0.3, depth * 12.0 * push.globals.up_slope / push.globals.resolution.y);
    float3 sum = 0.0;
    float weight = 0.0;
    for (int y = -2; y < 2; y++)
    {
        for (int x = -2; x < 2; x++)
        {
            float4 s = textures[SMOKE_RAW].Load(int3(clamp(int2(id) + int2(x, y), 0, edge), 0));
            float off = (s.a - depth) / tolerance;
            float w = 1.0 / (1.0 + off * off * off * off);
            sum += s.rgb * w;
            weight += w;
        }
    }
    images[push.target][id] = float4(sum / weight, depth);
}
