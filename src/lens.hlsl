cbuffer Frame : register(b0)
{
    float4 view;
    float4 light;
    float4 optics;
    float4 geom[4];
    float4 form[4];
    float4 optic[4];
    float4 tint[4];
    float4 origin;
};

Texture2D sharp : register(t0);
Texture2D light_frost : register(t1);
Texture2D heavy_frost : register(t2);
SamplerState linear_clamp : register(s0);

struct Material
{
    float4 form;
    float4 optic;
    float4 tint;
};

float4 vs_main(uint id : SV_VertexID) : SV_Position
{
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

float round_box_grad(float2 p, float2 half_size, float radius, out float2 grad)
{
    radius = min(radius, min(half_size.x, half_size.y));
    float2 q = abs(p) - half_size + radius;
    float2 s = float2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
    float2 mq = max(q, 0.0);
    float outside = length(mq);
    float2 g = (outside > 1e-5)
        ? (mq / outside)
        : ((q.x > q.y) ? float2(1.0, 0.0) : float2(0.0, 1.0));
    grad = g * s;
    return outside + min(max(q.x, q.y), 0.0) - radius;
}

float shape_distance(uint i, float2 p, out float2 grad)
{
    return round_box_grad(p - geom[i].xy, geom[i].zw, form[i].x, grad);
}

float body(float2 p, out float4 weight, out float2 grad)
{
    uint count = (uint)view.w;
    float d = shape_distance(0, p, grad);
    weight = float4(1.0, 0.0, 0.0, 0.0);
    [unroll] for (uint i = 1; i < 4; i++)
    {
        if (i >= count)
            break;
        float2 other_grad;
        float other = shape_distance(i, p, other_grad);
        float k = max(form[i].y, 1e-3);
        float h = saturate(0.5 + 0.5 * (other - d) / k);
        d = lerp(other, d, h) - k * h * (1.0 - h);
        grad = lerp(other_grad, grad, h);
        float4 mine = float4(i == 0, i == 1, i == 2, i == 3);
        weight = weight * h + mine * (1.0 - h);
    }
    return d;
}

Material material(float4 w)
{
    Material m;
    m.form = form[0] * w.x + form[1] * w.y + form[2] * w.z + form[3] * w.w;
    m.optic = optic[0] * w.x + optic[1] * w.y + optic[2] * w.z + optic[3] * w.w;
    m.tint = tint[0] * w.x + tint[1] * w.y + tint[2] * w.z + tint[3] * w.w;
    return m;
}

float2 centre_of(float4 w)
{
    return geom[0].xy * w.x + geom[1].xy * w.y + geom[2].xy * w.z + geom[3].xy * w.w;
}

float2 half_of(float4 w)
{
    return geom[0].zw * w.x + geom[1].zw * w.y + geom[2].zw * w.z + geom[3].zw * w.w;
}

float3 backdrop(float2 p, float frost)
{
    float2 uv = p / view.xy;
    [branch] if (frost <= 0.001)
        return sharp.SampleLevel(linear_clamp, uv, 0).rgb;
    float3 soft = light_frost.SampleLevel(linear_clamp, uv, 0).rgb;
    [branch] if (frost >= 0.999 && frost <= 1.001)
        return soft;
    [branch] if (frost < 1.0)
        return lerp(sharp.SampleLevel(linear_clamp, uv, 0).rgb, soft, frost);
    return lerp(soft, heavy_frost.SampleLevel(linear_clamp, uv, 0).rgb, saturate(frost - 1.0));
}

float4 ps_main(float4 position : SV_Position) : SV_Target
{
    float2 p = position.xy - origin.xy;
    float unit = view.z;
    float4 w;
    float2 grad;
    float d = body(p, w, grad);
    if (d > 22.0 * unit)
        return float4(0.0, 0.0, 0.0, 0.0);
    Material m = material(w);
    float edge_cov = saturate(0.5 - d);
    float cover = edge_cov * m.form.z;
    bool dark = light.w > 0.5;
    float shadow = 0.0;
    if (edge_cov < 1.0)
    {
        float2 sp = p - float2(0.0, 5.5 * unit);
        float4 sw;
        float2 sgrad;
        float sd = body(sp, sw, sgrad);
        float sop = material(sw).form.z;
        float soft = exp(-max(sd, 0.0) / (8.5 * unit));
        float tight = exp(-max(d, 0.0) / (2.0 * unit));
        float fade = smoothstep(22.0 * unit, 0.0, max(d, 0.0));
        shadow = (soft * (dark ? 0.30 : 0.19) + tight * (dark ? 0.22 : 0.12)) * sop * fade;
    }
    if (edge_cov <= 0.0)
        return float4(0.0, 0.0, 0.0, shadow);
    float depth = max(-d, 0.0);

    float2 dir = grad / max(length(grad), 1e-4);

    float band = max(m.form.w, 1.0);
    float t = saturate(depth / band);
    float edge = 1.0 - t;
    float u = edge;
    float u2 = u * u;
    float u3 = u2 * u;
    float u4 = u2 * u2;
    float h = pow(max(1.0 - u4, 1e-4), 0.25);
    float dh = u3 / max(h * h * h, 0.14);
    float inv_n = rsqrt(1.0 + dh * dh);
    float sin_i = dh * inv_n;
    float cos_i = inv_n;
    float sin_t = sin_i / 1.52;
    float cos_t = sqrt(max(1.0 - sin_t * sin_t, 1e-4));
    float sin_d = max(sin_i * cos_t - cos_i * sin_t, 0.0);
    float cos_d = max(cos_i * cos_t + sin_i * sin_t, 0.2);
    float refract_curve = saturate((sin_d / cos_d) * 1.15);
    float rim_clear = smoothstep(0.25, 0.92, edge);

    float2 centre = centre_of(w);
    float2 local = p - centre;
    float2 magnified = local / (m.optic.z * (1.0 - edge) + 1.0);
    float2 bend = -dir * m.optic.x * refract_curve;
    float2 at = centre + magnified;
    float split = optics.x;
    float frost = m.optic.y * lerp(1.0, 0.16, rim_clear);
    float3 glass;
    [branch] if (split > 0.0 && refract_curve > 0.01)
    {
        glass = float3(backdrop(at + bend * (1.0 + split), frost).r,
                       backdrop(at + bend, frost).g,
                       backdrop(at + bend * (1.0 - split), frost).b);
    }
    else
    {
        glass = backdrop(at + bend, frost);
    }

    float luma = dot(glass, float3(0.2126, 0.7152, 0.0722));
    float sat = lerp(optics.y, min(optics.y + 0.35, 1.95), rim_clear * 0.85);
    glass = max(lerp(luma.xxx, glass, sat), 0.0);

    float tint_a = m.tint.a * lerp(1.0, 0.28, rim_clear);
    if (dark)
    {
        glass *= 1.0 - tint_a * 0.46;
    }
    glass = lerp(glass, m.tint.rgb, tint_a);

    float2 to_light = normalize(float2(-0.60, -0.80));
    if (light.z > 0.5)
    {
        float2 towards = light.xy - centre;
        float reach = length(towards);
        if (reach > 1.0)
            to_light = normalize(lerp(to_light, towards / reach, 0.75));
    }
    float facing = dot(dir, to_light);
    float lit = saturate(facing);
    float back = saturate(-facing);

    float rim = m.optic.w;
    float3 white = float3(1.0, 1.0, 1.0);
    if (edge > 0.0)
    {
        float rim_width = optics.w * unit;
        float line_ = 1.0 - smoothstep(0.0, rim_width, depth);
        float glow_band = 1.0 - smoothstep(0.0, rim_width * 2.8, depth);
        float primary = lit * sqrt(lit);
        float opposite = back * back * sqrt(back);
        float rim_light = line_ * (0.16 + 0.74 * primary + 0.48 * opposite) * rim;
        float soft_sheen = glow_band * (0.04 + 0.14 * primary + 0.09 * opposite) * rim;
        glass = lerp(glass, white, saturate(rim_light) * (dark ? 0.88 : 0.96));
        glass += white * soft_sheen * (dark ? 0.55 : 0.75);

        float fresnel = (edge * edge * edge) * (0.06 + 0.11 * lit) * rim;
        glass += fresnel * (dark ? 0.65 : 0.90);

        float hair = 1.0 - smoothstep(0.0, 0.85 * unit, depth);
        float subtle_edge = hair * (dark ? 0.24 : 0.12) * (1.0 - 0.55 * lit);
        glass = lerp(glass, dark ? float3(0.0, 0.0, 0.0) : float3(0.20, 0.24, 0.32), subtle_edge);
    }

    float2 half_size = half_of(w);
    float from_top = saturate((local.y + half_size.y) / max(half_size.y * 1.15, 1.0));
    float above = 1.0 - from_top;
    glass += white * optics.z * above * above * above * (dark ? 0.08 : 0.14);

    glass = saturate(glass);
    float out_a = cover + shadow * (1.0 - edge_cov);
    return float4(glass * cover, out_a);
}
