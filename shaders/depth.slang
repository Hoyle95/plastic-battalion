#include "common.slang"

[shader("vertex")]
float4 vertex_main(uint id : SV_VulkanVertexID, uint index : SV_VulkanInstanceID) : SV_Position
{
    precise float4 p = mul(push.globals.view_projection, float4(place(push.instances[pick(index)], vertex_local(push.vertices[id])), 1.0));
    return p;
}
