#include "common.slang"
#include "room_io.slang"

[shader("vertex")]
Inside vertex_main(uint id : SV_VulkanVertexID)
{
    Vertex v = push.vertices[id];
    Inside o;
    o.world = vertex_local(v);
    o.clip = mul(push.globals.view_projection, float4(o.world, 1.0));
    o.normal = vertex_normal(v);
    float4 color = unorm8(v.words[3]);
    o.color = pow(color.rgb, 2.2);
    o.uv = float2(float(v.words[1] >> 16) / 65535.0, color.a);
    float3 light = unorm8(v.words[4]).rgb;
    o.light = light * light * 8.0;
    o.kind = v.words[4] >> 24;
    return o;
}
