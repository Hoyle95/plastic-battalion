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
    float tolerance = max(0.05, center * 12.0 * push.globals.up_slope / push.globals.resolution.y);
    for (int y = -2; y <= 2; y++)
    {
        for (int x = -2; x <= 2; x++)
        {
            float2 s = textures[AO_RAW].Load(int3(clamp(int2(id) + int2(x, y), 0, edge), 0)).rg;
            float dz = (s.g - center) / tolerance;
            float w = (abs(x) == 2 ? 0.5 : 1.0) * (abs(y) == 2 ? 0.5 : 1.0) / (1.0 + dz * dz * dz * dz);
            sum += s.r * w;
            weight += w;
        }
    }
    images[push.target][id] = float4(sum / weight, center, 0.0, 0.0);
}
