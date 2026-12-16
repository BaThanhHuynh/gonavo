use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct3D::{
    D3D_FEATURE_LEVEL_10_0, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX,
    D3D11_BUFFER_DESC, D3D11_COMPARISON_NEVER, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_SAMPLER_DESC,
    D3D11_SDK_VERSION, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIEWPORT, ID3D11Buffer, ID3D11Device, ID3D11Device1, ID3D11DeviceContext,
    ID3D11DeviceContext1, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11SamplerState,
    ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader, ID3DDeviceContextState,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTDUPL_MOVE_RECT, IDXGIDevice,
    IDXGIOutput1, IDXGIOutput5, IDXGIOutputDuplication,
};
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::core::{Interface, Result};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SRCCOPY,
    SelectObject,
};

const VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/lens.vs"));
const PIXEL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/lens.ps"));
const DOWN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/frost-down.ps"));
const BLUR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/frost-blur.ps"));
const MAX_RADIUS: f32 = 48.0;
const FROST_DIVISORS: [i32; 2] = [2, 4];
pub const MAX_PANES: usize = 4;

pub struct Backdrop {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
    pub luminance: f32,
}

pub fn capture(left: i32, top: i32, width: i32, height: i32) -> Option<Backdrop> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let copied = unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return None;
        }
        let memory = CreateCompatibleDC(screen);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut copied = false;
        if !memory.is_null() && !bitmap.is_null() && !bits.is_null() {
            let previous = SelectObject(memory, bitmap);
            if BitBlt(memory, 0, 0, width, height, screen, left, top, SRCCOPY) != 0 {
                std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), pixels.len());
                copied = true;
            }
            SelectObject(memory, previous);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !memory.is_null() {
            DeleteDC(memory);
        }
        ReleaseDC(null_mut(), screen);
        copied
    };
    if !copied {
        return None;
    }
    let mut sum = 0.0f32;
    let mut count = 0u32;
    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        pixel[3] = 255;
        if index % 7 == 0 {
            sum += (0.0722 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.2126 * pixel[2] as f32)
                / 255.0;
            count += 1;
        }
    }
    Some(Backdrop {
        width,
        height,
        pixels,
        luminance: sum / count.max(1) as f32,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub melt: f32,
    pub opacity: f32,
    pub band: f32,
    pub refract: f32,
    pub frost: f32,
    pub magnify: f32,
    pub rim: f32,
    pub tint: D2D1_COLOR_F,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub panes: Vec<Pane>,
    pub pointer: Option<(f32, f32)>,
    pub dark: bool,
    pub scale: f32,
    pub split: f32,
    pub vibrance: f32,
    pub sheen: f32,
    pub rim_width: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Constants {
    view: [f32; 4],
    light: [f32; 4],
    optics: [f32; 4],
    geom: [[f32; 4]; MAX_PANES],
    form: [[f32; 4]; MAX_PANES],
    optic: [[f32; 4]; MAX_PANES],
    tint: [[f32; 4]; MAX_PANES],
    origin: [f32; 4],
}

impl Constants {
    fn new(frame: &Frame, width: i32, height: i32) -> Self {
        let mut constants = Constants {
            view: [
                width as f32,
                height as f32,
                frame.scale,
                frame.panes.len().clamp(1, MAX_PANES) as f32,
            ],
            light: match frame.pointer {
                Some((x, y)) => [x, y, 1.0, frame.dark as u8 as f32],
                None => [0.0, 0.0, 0.0, frame.dark as u8 as f32],
            },
            optics: [frame.split, frame.vibrance, frame.sheen, frame.rim_width],
            ..Default::default()
        };
        for (index, pane) in frame.panes.iter().take(MAX_PANES).enumerate() {
            let (hx, hy) = (pane.width.max(0.0) / 2.0, pane.height.max(0.0) / 2.0);
            constants.geom[index] = [pane.left + hx, pane.top + hy, hx, hy];
            constants.form[index] = [pane.radius, pane.melt, pane.opacity, pane.band];
            constants.optic[index] = [pane.refract, pane.frost, pane.magnify, pane.rim];
            let tint = pane.tint;
            constants.tint[index] = [tint.r, tint.g, tint.b, tint.a.clamp(0.0, 1.0)];
        }
        constants
    }

    fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts((self as *const Self).cast(), size_of::<Self>()) }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Pass {
    area: [f32; 4],
    taps: [f32; 4],
}

struct Pictures {
    size: (i32, i32),
    sharp: ID3D11Texture2D,
    views: [Option<ID3D11ShaderResourceView>; 3],
    _frosts: [ID3D11Texture2D; 2],
    targets: [ID3D11RenderTargetView; 2],
    _scratch: ID3D11Texture2D,
    scratch_view: Option<ID3D11ShaderResourceView>,
    scratch_target: ID3D11RenderTargetView,
}

fn frost_size((width, height): (i32, i32), divisor: i32) -> (i32, i32) {
    (
        (width + divisor - 1) / divisor,
        (height + divisor - 1) / divisor,
    )
}

struct Live {
    duplication: IDXGIOutputDuplication,
    origin: (i32, i32),
    size: (i32, i32),
}

struct CaptureDib {
    size: (i32, i32),
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut c_void,
}

impl CaptureDib {
    fn new(screen: HDC, width: i32, height: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(screen);
            if dc.is_null() {
                return None;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            Some(Self {
                size: (width, height),
                dc,
                bitmap,
                previous,
                bits,
            })
        }
    }
}

impl Drop for CaptureDib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub struct Lens {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    context1: ID3D11DeviceContext1,
    state: ID3DDeviceContextState,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    down: ID3D11PixelShader,
    blur: ID3D11PixelShader,
    constants: ID3D11Buffer,
    pass: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    pictures: Option<Pictures>,
    live: Option<Live>,
    dib: Option<CaptureDib>,
}

fn texture_desc(width: i32, height: i32, bind: i32) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: width as u32,
        Height: height as u32,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    }
}

impl Lens {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        if unsafe { device.GetFeatureLevel() }.0 < D3D_FEATURE_LEVEL_10_0.0 {
            return Err(windows::core::Error::empty());
        }
        let mut vertex = None;
        let mut pixel = None;
        let mut down = None;
        let mut blur = None;
        let mut constants = None;
        let mut pass = None;
        let mut sampler = None;
        let mut state = None;
        let buffer = |bytes: usize| D3D11_BUFFER_DESC {
            ByteWidth: bytes as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        unsafe {
            device.CreateVertexShader(VERTEX, None, Some(&mut vertex))?;
            device.CreatePixelShader(PIXEL, None, Some(&mut pixel))?;
            device.CreatePixelShader(DOWN, None, Some(&mut down))?;
            device.CreatePixelShader(BLUR, None, Some(&mut blur))?;
            device.CreateBuffer(&buffer(size_of::<Constants>()), None, Some(&mut constants))?;
            device.CreateBuffer(&buffer(size_of::<Pass>()), None, Some(&mut pass))?;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            device.cast::<ID3D11Device1>()?.CreateDeviceContextState(
                0,
                &[device.GetFeatureLevel()],
                D3D11_SDK_VERSION,
                &ID3D11Device::IID,
                None,
                Some(&mut state),
            )?;
        }
        let missing = windows::core::Error::empty;
        let context = unsafe { device.GetImmediateContext() }?;
        Ok(Self {
            device: device.clone(),
            context1: context.cast()?,
            context,
            state: state.ok_or_else(missing)?,
            vertex: vertex.ok_or_else(missing)?,
            pixel: pixel.ok_or_else(missing)?,
            down: down.ok_or_else(missing)?,
            blur: blur.ok_or_else(missing)?,
            constants: constants.ok_or_else(missing)?,
            pass: pass.ok_or_else(missing)?,
            sampler: sampler.ok_or_else(missing)?,
            pictures: None,
            live: None,
            dib: None,
        })
    }

    fn isolated<T>(&self, work: impl FnOnce(&ID3D11DeviceContext) -> T) -> T {
        let mut previous = None;
        unsafe {
            self.context1
                .SwapDeviceContextState(&self.state, Some(&mut previous))
        };
        let result = work(&self.context);
        unsafe {
            self.context.ClearState();
            if let Some(previous) = previous {
                self.context1.SwapDeviceContextState(&previous, None);
            }
        }
        result
    }

    pub fn backdrop_size(&self) -> Option<(i32, i32)> {
        self.pictures.as_ref().map(|pictures| pictures.size)
    }

    pub fn release(&mut self) {
        self.live = None;
        self.pictures = None;
        self.dib = None;
        unsafe { self.context.Flush() };
    }

    fn pictures(&mut self, size: (i32, i32)) -> Result<&Pictures> {
        if self.pictures.as_ref().map(|pictures| pictures.size) != Some(size) {
            self.pictures = None;
            self.pictures = Some(self.create_pictures(size)?);
        }
        self.pictures
            .as_ref()
            .ok_or_else(windows::core::Error::empty)
    }

    fn create_pictures(&self, (width, height): (i32, i32)) -> Result<Pictures> {
        let texture = |(width, height): (i32, i32), bind: i32| -> Result<ID3D11Texture2D> {
            let mut texture = None;
            unsafe {
                self.device.CreateTexture2D(
                    &texture_desc(width, height, bind),
                    None,
                    Some(&mut texture),
                )
            }?;
            texture.ok_or_else(windows::core::Error::empty)
        };
        let view = |texture: &ID3D11Texture2D| -> Result<Option<ID3D11ShaderResourceView>> {
            let mut view = None;
            unsafe {
                self.device
                    .CreateShaderResourceView(texture, None, Some(&mut view))
            }?;
            Ok(view)
        };
        let target = |texture: &ID3D11Texture2D| -> Result<ID3D11RenderTargetView> {
            let mut view = None;
            unsafe {
                self.device
                    .CreateRenderTargetView(texture, None, Some(&mut view))
            }?;
            view.ok_or_else(windows::core::Error::empty)
        };
        let size = (width, height);
        let frosted = D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0;
        let sharp = texture(size, D3D11_BIND_SHADER_RESOURCE.0)?;
        let frosts = [
            texture(frost_size(size, FROST_DIVISORS[0]), frosted)?,
            texture(frost_size(size, FROST_DIVISORS[1]), frosted)?,
        ];
        let scratch = texture(frost_size(size, FROST_DIVISORS[0]), frosted)?;
        Ok(Pictures {
            size,
            views: [view(&sharp)?, view(&frosts[0])?, view(&frosts[1])?],
            targets: [target(&frosts[0])?, target(&frosts[1])?],
            scratch_view: view(&scratch)?,
            scratch_target: target(&scratch)?,
            sharp,
            _frosts: frosts,
            _scratch: scratch,
        })
    }

    fn frost(&self, light: f32, heavy: f32) -> Result<()> {
        let pictures = self
            .pictures
            .as_ref()
            .ok_or_else(windows::core::Error::empty)?;
        self.isolated(|context| {
            let (width, height) = pictures.size;
            let run = |shader: &ID3D11PixelShader,
                       pass: Pass,
                       source: &Option<ID3D11ShaderResourceView>,
                       target: &ID3D11RenderTargetView,
                       (w, h): (i32, i32)| unsafe {
                context.UpdateSubresource(&self.pass, 0, None, (&raw const pass).cast(), 0, 0);
                context.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
                context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                    TopLeftX: 0.0,
                    TopLeftY: 0.0,
                    Width: w as f32,
                    Height: h as f32,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                }]));
                context.PSSetShader(shader, None);
                context.PSSetShaderResources(0, Some(std::slice::from_ref(source)));
                context.Draw(3, 0);
                context.PSSetShaderResources(0, Some(&[None]));
                context.OMSetRenderTargets(None, None);
            };
            unsafe {
                context.IASetInputLayout(None);
                context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                context.VSSetShader(&self.vertex, None);
                context.PSSetConstantBuffers(0, Some(&[Some(self.pass.clone())]));
                context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            }
            let scratch_size = frost_size(pictures.size, FROST_DIVISORS[0]);
            for (index, (deviation, divisor)) in
                [light, heavy].into_iter().zip(FROST_DIVISORS).enumerate()
            {
                let small = frost_size(pictures.size, divisor);
                let target = &pictures.targets[index];
                run(
                    &self.down,
                    Pass {
                        area: [width as f32, height as f32, divisor as f32, 0.0],
                        taps: [0.0; 4],
                    },
                    &pictures.views[0],
                    target,
                    small,
                );
                let sigma = (deviation / divisor as f32).max(0.0);
                if sigma < 0.2 {
                    continue;
                }
                let radius = (sigma * 3.0).ceil().min(MAX_RADIUS);
                run(
                    &self.blur,
                    Pass {
                        area: [
                            small.0 as f32,
                            small.1 as f32,
                            small.0 as f32,
                            small.1 as f32,
                        ],
                        taps: [1.0, 0.0, sigma, radius],
                    },
                    &pictures.views[index + 1],
                    &pictures.scratch_target,
                    small,
                );
                run(
                    &self.blur,
                    Pass {
                        area: [
                            scratch_size.0 as f32,
                            scratch_size.1 as f32,
                            small.0 as f32,
                            small.1 as f32,
                        ],
                        taps: [0.0, 1.0, sigma, radius],
                    },
                    &pictures.scratch_view,
                    target,
                    small,
                );
            }
        });
        Ok(())
    }

    pub fn capture_backdrop(
        &mut self,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        light: f32,
        heavy: f32,
    ) -> Result<Option<f32>> {
        if width <= 0 || height <= 0 {
            return Ok(None);
        }
        let captured = unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return Ok(None);
            }
            if self.dib.as_ref().map(|dib| dib.size) != Some((width, height)) {
                self.dib = CaptureDib::new(screen, width, height);
            }
            let mut result: Result<Option<f32>> = Ok(None);
            if let Some(dib) = self.dib.as_ref() {
                let (dc, bits) = (dib.dc, dib.bits);
                if BitBlt(dc, 0, 0, width, height, screen, left, top, SRCCOPY) != 0 {
                    let total = width as usize * height as usize;
                    let raw = std::slice::from_raw_parts(bits as *const u8, total * 4);
                    let mut sum = 0.0f32;
                    let mut count = 0u32;
                    let mut idx = 0usize;
                    while idx < total {
                        let at = idx * 4;
                        sum += (0.0722 * raw[at] as f32
                            + 0.7152 * raw[at + 1] as f32
                            + 0.2126 * raw[at + 2] as f32)
                            / 255.0;
                        count += 1;
                        idx += 29;
                    }
                    let luminance = sum / count.max(1) as f32;
                    result = (|| -> Result<Option<f32>> {
                        let sharp = self.pictures((width, height))?.sharp.clone();
                        self.context
                            .UpdateSubresource(&sharp, 0, None, bits, width as u32 * 4, 0);
                        self.frost(light, heavy)?;
                        Ok(Some(luminance))
                    })();
                }
            }
            ReleaseDC(null_mut(), screen);
            result
        };
        if captured.is_err() {
            self.pictures = None;
        }
        captured
    }

    pub fn set_backdrop(&mut self, backdrop: &Backdrop, light: f32, heavy: f32) -> Result<()> {
        let size = (backdrop.width, backdrop.height);
        let sharp = self.pictures(size)?.sharp.clone();
        unsafe {
            self.context.UpdateSubresource(
                &sharp,
                0,
                None,
                backdrop.pixels.as_ptr().cast(),
                backdrop.width as u32 * 4,
                0,
            )
        };
        let frosted = self.frost(light, heavy);
        if frosted.is_err() {
            self.pictures = None;
        }
        frosted
    }

    pub fn start_live(&mut self, monitor: HMONITOR) -> Result<()> {
        self.live = None;
        let adapter = unsafe { self.device.cast::<IDXGIDevice>()?.GetAdapter() }?;
        let mut index = 0;
        while let Ok(output) = unsafe { adapter.EnumOutputs(index) } {
            index += 1;
            let desc = unsafe { output.GetDesc() }?;
            if desc.Monitor != monitor {
                continue;
            }
            if !matches!(
                desc.Rotation,
                DXGI_MODE_ROTATION_IDENTITY | DXGI_MODE_ROTATION_UNSPECIFIED
            ) {
                break;
            }
            let duplication = match output.cast::<IDXGIOutput5>() {
                Ok(output) => unsafe {
                    output.DuplicateOutput1(&self.device, 0, &[DXGI_FORMAT_B8G8R8A8_UNORM])
                },
                Err(_) => unsafe { output.cast::<IDXGIOutput1>()?.DuplicateOutput(&self.device) },
            }?;
            let area = desc.DesktopCoordinates;
            self.live = Some(Live {
                duplication,
                origin: (area.left, area.top),
                size: (area.right - area.left, area.bottom - area.top),
            });
            return Ok(());
        }
        Err(windows::core::Error::empty())
    }

    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    pub fn stop_live(&mut self) {
        self.live = None;
    }

    pub fn poll_live(
        &mut self,
        window: (i32, i32, i32, i32),
        light: f32,
        heavy: f32,
    ) -> Result<bool> {
        let Some(live) = &self.live else {
            return Ok(false);
        };
        let duplication = live.duplication.clone();
        let (origin, output) = (live.origin, live.size);
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource = None;
        if let Err(error) = unsafe { duplication.AcquireNextFrame(0, &mut info, &mut resource) } {
            if error.code() == DXGI_ERROR_WAIT_TIMEOUT {
                return Ok(false);
            }
            self.live = None;
            return Err(error);
        }
        let copied = (|| -> Result<bool> {
            let (left, top, width, height) = window;
            let size = (width, height);
            let fresh = self.pictures.as_ref().map(|pictures| pictures.size) != Some(size);
            if info.LastPresentTime == 0 && !fresh {
                return Ok(false);
            }
            let (x, y) = (left - origin.0, top - origin.1);
            let bounds = RECT {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            };
            if !fresh && !touched(&duplication, &info, &bounds) {
                return Ok(false);
            }
            let desktop: ID3D11Texture2D = resource
                .as_ref()
                .ok_or_else(windows::core::Error::empty)?
                .cast()?;
            let area = D3D11_BOX {
                left: x.clamp(0, output.0) as u32,
                top: y.clamp(0, output.1) as u32,
                front: 0,
                right: (x + width).clamp(0, output.0) as u32,
                bottom: (y + height).clamp(0, output.1) as u32,
                back: 1,
            };
            if area.right <= area.left || area.bottom <= area.top {
                return Ok(false);
            }
            let sharp = self.pictures(size)?.sharp.clone();
            let inner = (
                area.left as i32 - x,
                area.top as i32 - y,
                area.right as i32 - x,
                area.bottom as i32 - y,
            );
            if fresh && inner != (0, 0, width, height) {
                self.clear_outside(&sharp, size, inner);
            }
            unsafe {
                self.context.CopySubresourceRegion(
                    &sharp,
                    0,
                    (area.left as i32 - x) as u32,
                    (area.top as i32 - y) as u32,
                    0,
                    &desktop,
                    0,
                    Some(&area),
                )
            };
            self.frost(light, heavy)?;
            Ok(true)
        })();
        let released = unsafe { duplication.ReleaseFrame() };
        if released.is_err() {
            self.live = None;
        }
        match (copied, released) {
            (Err(error), _) | (Ok(_), Err(error)) => Err(error),
            (Ok(changed), Ok(())) => Ok(changed),
        }
    }

    fn clear_outside(
        &self,
        texture: &ID3D11Texture2D,
        (width, height): (i32, i32),
        (left, top, right, bottom): (i32, i32, i32, i32),
    ) {
        let strips = [
            (0, 0, width, top),
            (0, bottom, width, height),
            (0, top, left, bottom),
            (right, top, width, bottom),
        ];
        for (l, t, r, b) in strips {
            if r <= l || b <= t {
                continue;
            }
            let zeros = vec![0u8; (r - l) as usize * (b - t) as usize * 4];
            unsafe {
                self.context.UpdateSubresource(
                    texture,
                    0,
                    Some(&D3D11_BOX {
                        left: l as u32,
                        top: t as u32,
                        front: 0,
                        right: r as u32,
                        bottom: b as u32,
                        back: 1,
                    }),
                    zeros.as_ptr().cast(),
                    (r - l) as u32 * 4,
                    0,
                )
            };
        }
    }

    pub fn render(
        &mut self,
        frame: &Frame,
        size: (i32, i32),
        surface: &ID3D11Texture2D,
        offset: (i32, i32),
    ) -> Result<bool> {
        let Some(pictures) = &self.pictures else {
            return Ok(false);
        };
        if pictures.size != size || frame.panes.is_empty() {
            return Ok(false);
        }
        let mut view: Option<ID3D11RenderTargetView> = None;
        unsafe {
            self.device
                .CreateRenderTargetView(surface, None, Some(&mut view))
        }?;
        let view = view.ok_or_else(windows::core::Error::empty)?;
        let mut constants = Constants::new(frame, size.0, size.1);
        constants.origin = [offset.0 as f32, offset.1 as f32, 0.0, 0.0];
        self.isolated(|context| unsafe {
            context.UpdateSubresource(
                &self.constants,
                0,
                None,
                constants.bytes().as_ptr().cast(),
                0,
                0,
            );
            context.OMSetRenderTargets(Some(&[Some(view.clone())]), None);
            context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: offset.0 as f32,
                TopLeftY: offset.1 as f32,
                Width: size.0 as f32,
                Height: size.1 as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.vertex, None);
            context.PSSetShader(&self.pixel, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            context.PSSetShaderResources(0, Some(&pictures.views));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            context.Draw(3, 0);
        });
        Ok(true)
    }
}

fn touched(
    duplication: &IDXGIOutputDuplication,
    info: &DXGI_OUTDUPL_FRAME_INFO,
    bounds: &RECT,
) -> bool {
    if info.TotalMetadataBufferSize == 0 {
        return true;
    }
    let meets = |rect: &RECT| {
        rect.left < bounds.right
            && bounds.left < rect.right
            && rect.top < bounds.bottom
            && bounds.top < rect.bottom
    };
    let capacity = info.TotalMetadataBufferSize as usize;
    let mut moves =
        vec![DXGI_OUTDUPL_MOVE_RECT::default(); capacity / size_of::<DXGI_OUTDUPL_MOVE_RECT>() + 1];
    let mut used = 0u32;
    let fetched = unsafe {
        duplication.GetFrameMoveRects(
            (moves.len() * size_of::<DXGI_OUTDUPL_MOVE_RECT>()) as u32,
            moves.as_mut_ptr(),
            &mut used,
        )
    };
    if fetched.is_err() {
        return true;
    }
    let count = used as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>();
    if moves[..count]
        .iter()
        .any(|step| meets(&step.DestinationRect))
    {
        return true;
    }
    let mut dirty = vec![RECT::default(); capacity / size_of::<RECT>() + 1];
    let fetched = unsafe {
        duplication.GetFrameDirtyRects(
            (dirty.len() * size_of::<RECT>()) as u32,
            dirty.as_mut_ptr(),
            &mut used,
        )
    };
    if fetched.is_err() {
        return true;
    }
    let count = used as usize / size_of::<RECT>();
    dirty[..count].iter().any(meets)
}

#[cfg(test)]
mod tests {
    use super::*;

    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
        D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_USAGE_STAGING, D3D11CreateDevice,
    };

    const OFFSET: (i32, i32) = (24, 16);

    fn warp() -> ID3D11Device {
        let mut device = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
            .unwrap();
        }
        device.unwrap()
    }

    fn surface(device: &ID3D11Device, (width, height): (i32, i32)) -> ID3D11Texture2D {
        let mut texture = None;
        unsafe {
            device.CreateTexture2D(
                &texture_desc(
                    width + OFFSET.0 * 2,
                    height + OFFSET.1 * 2,
                    D3D11_BIND_RENDER_TARGET.0,
                ),
                None,
                Some(&mut texture),
            )
        }
        .unwrap();
        texture.unwrap()
    }

    fn backdrop(width: i32, height: i32) -> Backdrop {
        let len = width as usize * height as usize * 4;
        if let Some(pixels) = std::env::var_os("GONAVO_LENS_BACKDROP")
            .and_then(|path| std::fs::read(path).ok())
            .filter(|pixels| pixels.len() == len)
        {
            return Backdrop {
                width,
                height,
                pixels,
                luminance: 0.4,
            };
        }
        let mut pixels = vec![255u8; len];
        for y in 0..height {
            for x in 0..width {
                let at = (y as usize * width as usize + x as usize) * 4;
                let stripe = (x / 24 + y / 24) % 2 == 0;
                let block = (x / 160 + y / 120) % 3;
                pixels[at] = if stripe { 240 } else { 30 };
                pixels[at + 1] = (block * 110) as u8;
                pixels[at + 2] = ((x * 255) / width) as u8;
            }
        }
        Backdrop {
            width,
            height,
            pixels,
            luminance: 0.4,
        }
    }

    fn read_back(lens: &Lens, surface: &ID3D11Texture2D) -> Vec<u8> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { surface.GetDesc(&mut desc) };
        let (width, height) = (desc.Width as usize, desc.Height as usize);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut stage = None;
        unsafe { lens.device.CreateTexture2D(&desc, None, Some(&mut stage)) }.unwrap();
        let stage: ID3D11Texture2D = stage.unwrap();
        let mut out = vec![0u8; width * height * 4];
        unsafe {
            lens.context.CopyResource(&stage, surface);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            lens.context
                .Map(&stage, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .unwrap();
            for row in 0..height {
                std::ptr::copy_nonoverlapping(
                    (mapped.pData as *const u8).add(row * mapped.RowPitch as usize),
                    out.as_mut_ptr().add(row * width * 4),
                    width * 4,
                );
            }
            lens.context.Unmap(&stage, 0);
        }
        out
    }

    fn pane(left: f32, top: f32, width: f32, height: f32, radius: f32, scale: f32) -> Pane {
        Pane {
            left: left * scale,
            top: top * scale,
            width: width * scale,
            height: height * scale,
            radius: radius * scale,
            melt: 0.0,
            opacity: 1.0,
            band: 22.0 * scale,
            refract: 13.0 * scale,
            frost: 1.55,
            magnify: 0.06,
            rim: 1.18,
            tint: D2D1_COLOR_F {
                r: 0.06,
                g: 0.07,
                b: 0.10,
                a: 0.50,
            },
        }
    }

    #[test]
    fn lens_draws_glass_inside_its_shapes_only() {
        let scale = 1.5f32;
        let pad = 24.0f32;
        let (width, height) = (
            ((520.0 + pad * 2.0) * scale) as i32,
            ((577.0 + pad * 2.0) * scale) as i32,
        );
        let device = warp();
        let mut lens = Lens::new(&device).unwrap();
        let canvas = surface(&device, (width, height));
        let mut view = None;
        unsafe { device.CreateRenderTargetView(&canvas, None, Some(&mut view)) }.unwrap();
        unsafe {
            lens.context
                .ClearRenderTargetView(&view.unwrap(), &[0.0, 0.0, 1.0, 1.0])
        };
        let picture = backdrop(width, height);
        lens.set_backdrop(&picture, 4.0 * scale, 26.0 * scale)
            .unwrap();
        assert_eq!(lens.backdrop_size(), Some((width, height)));
        let bar = pane(pad, pad, 520.0, 85.0, 42.5, scale);
        let sheet = Pane {
            melt: 12.0 * scale,
            frost: 1.85,
            magnify: 0.03,
            ..pane(pad, pad + 96.0, 520.0, 380.0, 30.0, scale)
        };
        let frame = Frame {
            panes: vec![bar, sheet],
            pointer: Some(((pad + 420.0) * scale, (pad + 30.0) * scale)),
            dark: true,
            scale,
            split: 0.08,
            vibrance: 1.45,
            sheen: 1.0,
            rim_width: 1.4,
        };
        let size = (width, height);
        assert!(
            !lens
                .render(&frame, (width + 1, height), &canvas, OFFSET)
                .unwrap()
        );
        assert!(lens.render(&frame, size, &canvas, OFFSET).unwrap());
        let crop = |pixels: Vec<u8>| -> Vec<u8> {
            let stride = (width + OFFSET.0 * 2) as usize * 4;
            (0..height as usize)
                .flat_map(|row| {
                    let start = (row + OFFSET.1 as usize) * stride + OFFSET.0 as usize * 4;
                    pixels[start..start + width as usize * 4].to_vec()
                })
                .collect()
        };
        let whole = read_back(&lens, &canvas);
        assert_eq!(
            &whole[..4],
            &[255, 0, 0, 255],
            "the surface around the lens stays put"
        );
        let glass = crop(whole);
        let alpha = |x: f32, y: f32| {
            glass[((y * scale) as usize * width as usize + (x * scale) as usize) * 4 + 3]
        };
        assert_eq!(
            alpha(pad + 260.0, pad + 42.0),
            255,
            "the bar is opaque glass"
        );
        assert_eq!(
            alpha(pad + 260.0, pad + 300.0),
            255,
            "the sheet is opaque glass"
        );
        let gap_shadow = alpha(pad + 260.0, pad + 89.0);
        assert!(
            gap_shadow > 0 && gap_shadow < 255,
            "the bar casts a soft elevation shadow into the gap: {gap_shadow}"
        );
        assert_eq!(
            alpha(1.0, 1.0),
            0,
            "nothing outside the bar's shadow margin"
        );
        assert_eq!(
            alpha(pad + 260.0, pad + 560.0),
            0,
            "nothing under the sheet"
        );
        if let Some(dir) = std::env::var_os("GONAVO_UI_SNAPSHOT_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("lens-{width}x{height}.bgra")), &glass).unwrap();
            let white = D2D1_COLOR_F {
                r: 0.975,
                g: 0.982,
                b: 0.996,
                a: 0.64,
            };
            let light = Frame {
                dark: false,
                panes: frame
                    .panes
                    .iter()
                    .map(|pane| Pane {
                        tint: white,
                        ..*pane
                    })
                    .collect(),
                ..frame.clone()
            };
            lens.render(&light, size, &canvas, OFFSET).unwrap();
            std::fs::write(dir.join("lens-light.bgra"), crop(read_back(&lens, &canvas))).unwrap();
            let bud = Frame {
                panes: vec![
                    bar,
                    Pane {
                        height: 30.0 * scale,
                        melt: 40.0 * scale,
                        radius: 15.0 * scale,
                        ..sheet
                    },
                ],
                ..frame.clone()
            };
            lens.render(&bud, size, &canvas, OFFSET).unwrap();
            std::fs::write(dir.join("lens-bud.bgra"), crop(read_back(&lens, &canvas))).unwrap();
        }
        lens.release();
        assert_eq!(lens.backdrop_size(), None);
        assert!(!lens.render(&frame, size, &canvas, OFFSET).unwrap());
    }

    #[test]
    fn constants_match_the_shader_layout() {
        assert_eq!(size_of::<Constants>(), 16 * (4 + 4 * MAX_PANES));
        assert_eq!(size_of::<Constants>() % 16, 0);
    }

    #[test]
    fn constants_place_each_pane_by_its_centre_and_half_size() {
        let pane = Pane {
            left: 10.0,
            top: 20.0,
            width: 100.0,
            height: 40.0,
            radius: 20.0,
            melt: 0.0,
            opacity: 1.0,
            band: 12.0,
            refract: 8.0,
            frost: 1.0,
            magnify: 0.05,
            rim: 1.0,
            tint: D2D1_COLOR_F {
                r: 0.1,
                g: 0.2,
                b: 0.3,
                a: 1.5,
            },
        };
        let frame = Frame {
            panes: vec![pane; 6],
            pointer: Some((4.0, 5.0)),
            dark: true,
            scale: 1.5,
            split: 0.1,
            vibrance: 1.6,
            sheen: 1.0,
            rim_width: 1.4,
        };
        let constants = Constants::new(&frame, 300, 200);
        assert_eq!(constants.view, [300.0, 200.0, 1.5, MAX_PANES as f32]);
        assert_eq!(constants.light, [4.0, 5.0, 1.0, 1.0]);
        assert_eq!(constants.geom[0], [60.0, 40.0, 50.0, 20.0]);
        assert_eq!(constants.tint[0][3], 1.0);
    }
}
