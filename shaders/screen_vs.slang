[shader("vertex")]
float4 vertex_main(uint id : SV_VulkanVertexID) : SV_Position
{
    return float4(float2(id << 1 & 2, id & 2) * 2.0 - 1.0, 0.0, 1.0);
}
