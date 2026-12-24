#include "common.slang"
#include "ring_io.slang"

[shader("vertex")]
RingVarying vertex_main(uint id : SV_VulkanVertexID, uint index : SV_VulkanInstanceID)
{
    Globals* g = push.globals;
    uint corner = id == 0 ? 0 : id == 1 ? 1 : id == 2 ? 2 : id == 3 ? 2 : id == 4 ? 1 : 3;
    float2 at = float2(corner & 1, corner >> 1) * 2.0 - 1.0;
    float2 centre = g.marker;
    float radius = 0.0;
    RingVarying o;
    o.shape = float2(0.14, 0.95);
    o.sort = 0.0;
    if (index == g.unit_count)
    {
        if (g.marker_age < 1.0)
            radius = lerp(6.0, 1.6, sqrt(g.marker_age));
        o.shape = float2(0.16, (1.0 - g.marker_age * g.marker_age) * (g.marker_kind > 0.0 ? -1.0 : 1.0));
    }
    else if (index > g.unit_count)
    {
        uint n = (index - g.unit_count - 1) * 4;
        centre = float2(g.chosen[n], g.chosen[n + 1]);
        radius = g.chosen[n + 2];
        o.sort = floor(g.chosen[n + 3]);
        o.shape.x = (o.sort > 0.0 ? 0.35 : 0.3) / max(radius, 1.0);
        if (o.sort > 0.0)
            o.shape.y = frac(g.chosen[n + 3]);
    }
    else
    {
        Instance i = push.instances[g.prop_count + index];
        centre = i.position.xz;
        radius = (i.kind & 3) == 2 ? ((i.kind & 4) != 0 ? 3.6 : 1.75) : 0.0;
    }
    o.at = at * 1.15;
    o.world = centre + o.at * radius;
    o.clip = mul(g.view_projection, float4(centre.x + o.at.x * radius, 0.05, centre.y + o.at.y * radius, 1.0));
    return o;
}
