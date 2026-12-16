cbuffer Step : register(b0)
{
    float4 area;
    float4 taps;
};

Texture2D source : register(t0);
SamplerState linear_clamp : register(s0);

float4 down_ps(float4 position : SV_Position) : SV_Target
{
    float2 centre = position.xy * area.z;
    float reach = area.z * 0.25;
    float2 texel = 1.0 / area.xy;
    float4 sum = source.SampleLevel(linear_clamp, (centre + float2(-reach, -reach)) * texel, 0);
    sum += source.SampleLevel(linear_clamp, (centre + float2(reach, -reach)) * texel, 0);
    sum += source.SampleLevel(linear_clamp, (centre + float2(-reach, reach)) * texel, 0);
    sum += source.SampleLevel(linear_clamp, (centre + float2(reach, reach)) * texel, 0);
    return sum * 0.25;
}

float4 blur_ps(float4 position : SV_Position) : SV_Target
{
    int2 last = int2(area.xy) - 1;
    int2 at = int2(position.xy);
    int2 stride = int2(taps.xy);
    int radius = int(taps.w);
    float spread = -0.5 / max(taps.z * taps.z, 1e-4);
    float4 sum = 0.0;
    float total = 0.0;
    [loop]
    for (int i = -radius; i <= radius; i++)
    {
        float weight = exp(float(i * i) * spread);
        sum += weight * source.Load(int3(clamp(at + stride * i, int2(0, 0), last), 0));
        total += weight;
    }
    return sum / total;
}
