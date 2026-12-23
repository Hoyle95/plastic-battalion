#include "common.slang"
#include "ui_io.slang"

[shader("vertex")]
UiVarying vertex_main(uint id : SV_VulkanVertexID)
{
    Quad quad = ((Quad*)push.instances)[id / 6];
    uint corner = id % 6 == 0 ? 0 : id % 6 == 1 ? 1 : id % 6 == 2 ? 2 : id % 6 == 3 ? 2 : id % 6 == 4 ? 1 : 3;
    float2 way = float2(corner & 1, corner >> 1);
    float grow = quad.kind == 2 ? quad.data.z + 1.0 : 0.0;
    UiVarying o;
    o.at = lerp(float2(-grow), quad.size + grow, way);
    o.size = quad.size;
    o.data = quad.data;
    o.paint = uint4(quad.back, quad.edge, quad.kind);
    o.clip = float4((quad.low + o.at) / push.globals.resolution * 2.0 - 1.0, 0.0, 1.0);
    return o;
}
