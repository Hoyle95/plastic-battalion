#include "common.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint2 id : SV_DispatchThreadID)
{
    int2 edge = int2(push.globals.half_resolution) - 1;
    if (any(int2(id) > edge))
        return;
    float center = textures[AO_RAW].Load(int3(id, 0)).g;
    float sum = 0.0;
    float weight = 0.0;
    for (int y = -2; y < 2; y++)
    {
        for (int x = -2; x < 2; x++)
        {
            float2 s = textures[AO_RAW].Load(int3(clamp(int2(id) + int2(x, y), 0, edge), 0)).rg;
            float w = saturate(1.0 - abs(s.g - center) / center * 30.0) + 1e-3;
            sum += s.r * w;
            weight += w;
        }
    }
    images[push.target][id] = float4(sum / weight, center, 0.0, 0.0);
}
