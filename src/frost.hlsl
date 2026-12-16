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
    float2 inv = 1.0 / area.xy;
    float2 uv = position.xy * inv;
    float2 stride = taps.xy * inv;
    float2 lo = 0.5 * inv;
    float2 hi = (area.zw - 0.5) * inv;
    int radius = int(taps.w);
    float spread = -0.5 / max(taps.z * taps.z, 1e-4);
    float4 sum = source.SampleLevel(linear_clamp, clamp(uv, lo, hi), 0);
    float total = 1.0;
    [loop]
    for (int i = 1; i <= radius; i += 2)
    {
        float w1 = exp(float(i * i) * spread);
        if (i + 1 <= radius)
        {
            float w2 = exp(float((i + 1) * (i + 1)) * spread);
            float w = w1 + w2;
            float2 delta = stride * (float(i) + w2 / w);
            sum += w * (source.SampleLevel(linear_clamp, clamp(uv + delta, lo, hi), 0) +
                        source.SampleLevel(linear_clamp, clamp(uv - delta, lo, hi), 0));
            total += 2.0 * w;
        }
        else
        {
            float2 delta = stride * float(i);
            sum += w1 * (source.SampleLevel(linear_clamp, clamp(uv + delta, lo, hi), 0) +
                         source.SampleLevel(linear_clamp, clamp(uv - delta, lo, hi), 0));
            total += 2.0 * w1;
        }
    }
    return sum / total;
}
