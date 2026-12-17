use std::cell::{Cell, RefCell};
use std::mem::size_of;
use windows::Foundation::{IPropertyValue, PropertyValue, Size};
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
};
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionColorBrush, CompositionDrawingSurface,
    CompositionEffectSourceParameter, CompositionGraphicsDevice,
    CompositionRoundedRectangleGeometry, Compositor, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{E_INVALIDARG, HMODULE, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_BORDER_MODE_HARD, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAUSSIANBLUR_OPTIMIZATION_SPEED,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1_SATURATION_PROP_SATURATION, D2D1CreateFactory,
    ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter, IDXGIDevice, IDXGIDevice3,
    IDXGIFactory1,
};
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositionGraphicsDeviceInterop,
    ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{GUID, HSTRING, IInspectable, Interface, PCWSTR, Result, implement};

use crate::lens::{Backdrop, Frame, Lens};
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows_numerics::{Matrix3x2, Vector2, Vector3};

const FROST: f32 = 18.0;
const VIBRANCE: f32 = 1.9;

#[derive(Clone, Copy, PartialEq)]
pub struct Shape {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

struct Layer {
    visual: ContainerVisual,
    blur: SpriteVisual,
    geometry: CompositionRoundedRectangleGeometry,
    tint: CompositionColorBrush,
    shape: Option<Shape>,
    color: Color,
    opacity: Cell<f32>,
}

pub struct Scene {
    _queue: Option<DispatcherQueueController>,
    compositor: Compositor,
    _target: DesktopWindowTarget,
    graphics: CompositionGraphicsDevice,
    dxgi: RefCell<Option<IDXGIDevice3>>,
    surface: RefCell<Option<(CompositionDrawingSurface, ICompositionDrawingSurfaceInterop)>>,
    root: ContainerVisual,
    layers: Vec<Layer>,
    frost_brush: RefCell<Option<CompositionBrush>>,
    lens_visual: SpriteVisual,
    lens_surface: RefCell<Option<(CompositionDrawingSurface, ICompositionDrawingSurfaceInterop)>>,
    backdrop_gen: Cell<u64>,
    drawn_glass: RefCell<Option<(u64, Frame)>>,
    content: SpriteVisual,
    size: (i32, i32),
    frost_params: (f32, f32),
    presence: Cell<Option<(f32, f32, Vector2)>>,
    surface_valid: Cell<bool>,
    lens: RefCell<Option<Lens>>,
    lens_wanted: Cell<bool>,
    devices: RefCell<(ID3D11Device, ID2D1Device, bool)>,
}

impl Scene {
    pub fn new(hwnd: HWND, width: i32, height: i32, layers: usize) -> Result<Self> {
        let queue = if DispatcherQueue::GetForCurrentThread().is_ok() {
            None
        } else {
            Some(unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_STA,
                })
            }?)
        };
        let compositor = Compositor::new()?;
        let target = unsafe {
            compositor
                .cast::<ICompositorDesktopInterop>()?
                .CreateDesktopWindowTarget(hwnd, false)
        }?;
        let root = compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        let children = root.Children()?;
        let mut built = Vec::with_capacity(layers);
        for _ in 0..layers {
            let visual = compositor.CreateContainerVisual()?;
            let geometry = compositor.CreateRoundedRectangleGeometry()?;
            visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&geometry)?)?;
            visual.SetIsVisible(false)?;
            let blur = compositor.CreateSpriteVisual()?;
            blur.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            let tint = compositor.CreateColorBrush()?;
            let cover = compositor.CreateSpriteVisual()?;
            cover.SetBrush(&tint)?;
            cover.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            let parts = visual.Children()?;
            parts.InsertAtTop(&blur)?;
            parts.InsertAtTop(&cover)?;
            children.InsertAtTop(&visual)?;
            built.push(Layer {
                visual,
                blur,
                geometry,
                tint,
                shape: None,
                color: Color::default(),
                opacity: Cell::new(1.0),
            });
        }
        let (d2d, dxgi, d3d, hardware) = direct2d()?;
        let graphics = unsafe {
            compositor
                .cast::<ICompositorInterop>()?
                .CreateGraphicsDevice(&d2d)
        }?;
        let lens_visual = compositor.CreateSpriteVisual()?;
        lens_visual.SetSize(Vector2 {
            X: width as f32,
            Y: height as f32,
        })?;
        lens_visual.SetIsVisible(false)?;
        children.InsertAtTop(&lens_visual)?;
        let content = compositor.CreateSpriteVisual()?;
        content.SetSize(Vector2 {
            X: width as f32,
            Y: height as f32,
        })?;
        children.InsertAtTop(&content)?;
        Ok(Self {
            _queue: queue,
            compositor,
            _target: target,
            graphics,
            dxgi: RefCell::new(dxgi),
            surface: RefCell::new(None),
            root,
            layers: built,
            frost_brush: RefCell::new(None),
            lens_visual,
            lens_surface: RefCell::new(None),
            backdrop_gen: Cell::new(0),
            drawn_glass: RefCell::new(None),
            content,
            size: (width, height),
            frost_params: (FROST, VIBRANCE),
            presence: Cell::new(None),
            surface_valid: Cell::new(false),
            lens: RefCell::new(None),
            lens_wanted: Cell::new(false),
            devices: RefCell::new((d3d, d2d, hardware)),
        })
    }

    fn ensure_frost(&self) -> Result<()> {
        if self.frost_brush.borrow().is_some() {
            return Ok(());
        }
        let brush = frost(&self.compositor, self.frost_params.0, self.frost_params.1)?;
        for layer in &self.layers {
            layer.blur.SetBrush(&brush)?;
        }
        self.frost_brush.replace(Some(brush));
        Ok(())
    }

    fn clear_frost(&self) {
        if self.frost_brush.borrow_mut().take().is_some() {
            for layer in &self.layers {
                let _ = layer.blur.SetBrush(None);
            }
        }
    }

    pub fn set_frost(&mut self, blur_radius: f32, vibrance: f32) -> Result<()> {
        if (self.frost_params.0 - blur_radius).abs() < 0.05
            && (self.frost_params.1 - vibrance).abs() < 0.01
        {
            return Ok(());
        }
        self.frost_params = (blur_radius, vibrance);
        if self.frost_brush.borrow().is_some() {
            let brush = frost(&self.compositor, blur_radius, vibrance)?;
            for layer in &self.layers {
                layer.blur.SetBrush(&brush)?;
            }
            self.frost_brush.replace(Some(brush));
        }
        Ok(())
    }

    pub fn resize(&mut self, width: i32, height: i32) -> Result<()> {
        if self.size == (width, height) {
            return Ok(());
        }
        if let Some((_, interop)) = self.surface.borrow().as_ref() {
            unsafe {
                interop.Resize(SIZE {
                    cx: width,
                    cy: height,
                })
            }?;
        }
        self.content.SetSize(Vector2 {
            X: width as f32,
            Y: height as f32,
        })?;
        self.lens_visual.SetSize(Vector2 {
            X: width as f32,
            Y: height as f32,
        })?;
        self.size = (width, height);
        self.surface_valid.set(false);
        self.release_backdrop();
        Ok(())
    }

    pub fn set_glass(&mut self, index: usize, shape: Option<Shape>) -> Result<()> {
        if self.layers[index].shape == shape {
            return Ok(());
        }
        if shape.is_some() {
            self.ensure_frost()?;
        }
        let layer = &mut self.layers[index];
        match shape {
            Some(shape) => {
                let size = Vector2 {
                    X: shape.width,
                    Y: shape.height,
                };
                layer.visual.SetOffset(Vector3 {
                    X: shape.left,
                    Y: shape.top,
                    Z: 0.0,
                })?;
                layer.visual.SetSize(size)?;
                layer.geometry.SetSize(size)?;
                layer.geometry.SetCornerRadius(Vector2 {
                    X: shape.radius,
                    Y: shape.radius,
                })?;
                layer.visual.SetIsVisible(true)?;
            }
            None => layer.visual.SetIsVisible(false)?,
        }
        layer.shape = shape;
        if self.layers.iter().all(|l| l.shape.is_none()) {
            self.clear_frost();
        }
        Ok(())
    }

    pub fn set_tint(&mut self, index: usize, color: D2D1_COLOR_F) -> Result<()> {
        let layer = &mut self.layers[index];
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = Color {
            A: channel(color.a),
            R: channel(color.r),
            G: channel(color.g),
            B: channel(color.b),
        };
        if layer.color != color {
            layer.tint.SetColor(color)?;
            layer.color = color;
        }
        Ok(())
    }

    pub fn set_opacity(&self, index: usize, opacity: f32) -> Result<()> {
        let slot = &self.layers[index].opacity;
        if (slot.get() - opacity).abs() < 1e-4 {
            return Ok(());
        }
        self.layers[index].visual.SetOpacity(opacity)?;
        slot.set(opacity);
        Ok(())
    }

    pub fn set_presence(&self, opacity: f32, scale: f32, center: Vector2) -> Result<()> {
        if let Some((prev_o, prev_s, prev_c)) = self.presence.get()
            && (prev_o - opacity).abs() < 1e-4
            && (prev_s - scale).abs() < 1e-4
            && (prev_c.X - center.X).abs() < 0.05
            && (prev_c.Y - center.Y).abs() < 0.05
        {
            return Ok(());
        }
        self.root.SetOpacity(opacity)?;
        self.root.SetCenterPoint(Vector3 {
            X: center.X,
            Y: center.Y,
            Z: 0.0,
        })?;
        self.root.SetScale(Vector3 {
            X: scale,
            Y: scale,
            Z: 1.0,
        })?;
        self.presence.set(Some((opacity, scale, center)));
        Ok(())
    }

    pub fn recover(&self) -> Result<()> {
        let (d2d, dxgi, d3d, hardware) = renew_direct2d()?;
        unsafe {
            self.graphics
                .cast::<ICompositionGraphicsDeviceInterop>()?
                .SetRenderingDevice(&d2d)
        }?;
        self.dxgi.replace(dxgi);
        self.lens.replace(None);
        self.hide_lens_layer();
        let _ = self.content.SetBrush(None);
        self.surface.replace(None);
        self.surface_valid.set(false);
        self.backdrop_gen
            .set(self.backdrop_gen.get().wrapping_add(1));
        self.devices.replace((d3d, d2d, hardware));
        if self.lens_wanted.get() {
            self.enable_lens();
        }
        Ok(())
    }

    pub fn enable_lens(&self) -> bool {
        self.lens_wanted.set(true);
        if self.lens.borrow().is_none() {
            let devices = self.devices.borrow();
            let (d3d, _, hardware) = &*devices;
            if *hardware {
                self.lens.replace(Lens::new(d3d).ok());
            }
        }
        self.has_lens()
    }

    pub fn has_lens(&self) -> bool {
        self.lens.borrow().is_some()
    }

    pub fn set_backdrop(&self, backdrop: &Backdrop, light: f32, heavy: f32) -> bool {
        let mut lens = self.lens.borrow_mut();
        let Some(lens) = lens.as_mut() else {
            return false;
        };
        if lens.set_backdrop(backdrop, light, heavy).is_err() {
            lens.release();
            self.hide_lens_layer();
            return false;
        }
        self.backdrop_gen
            .set(self.backdrop_gen.get().wrapping_add(1));
        true
    }

    pub fn capture_backdrop(
        &self,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        light: f32,
        heavy: f32,
    ) -> Option<f32> {
        let mut lens = self.lens.borrow_mut();
        let lens = lens.as_mut()?;
        match lens.capture_backdrop(left, top, width, height, light, heavy) {
            Ok(Some(luminance)) => {
                self.backdrop_gen
                    .set(self.backdrop_gen.get().wrapping_add(1));
                Some(luminance)
            }
            _ => {
                lens.release();
                self.hide_lens_layer();
                None
            }
        }
    }

    pub fn start_live(&self, monitor: HMONITOR) -> bool {
        self.lens
            .borrow_mut()
            .as_mut()
            .is_some_and(|lens| lens.start_live(monitor).is_ok())
    }

    pub fn stop_live(&self) {
        if let Some(lens) = self.lens.borrow_mut().as_mut() {
            lens.stop_live();
        }
    }

    pub fn is_live(&self) -> bool {
        self.lens.borrow().as_ref().is_some_and(Lens::is_live)
    }

    pub fn poll_live(&self, window: (i32, i32, i32, i32), light: f32, heavy: f32) -> Result<bool> {
        let changed = match self.lens.borrow_mut().as_mut() {
            Some(lens) => lens.poll_live(window, light, heavy)?,
            None => false,
        };
        if changed {
            self.backdrop_gen
                .set(self.backdrop_gen.get().wrapping_add(1));
        }
        Ok(changed)
    }

    pub fn refracts(&self) -> bool {
        self.lens
            .borrow()
            .as_ref()
            .and_then(Lens::backdrop_size)
            .is_some_and(|size| size == self.size)
    }

    pub fn suspend_lens(&self) {
        if let Some(lens) = self.lens.borrow_mut().as_mut() {
            lens.stop_live();
        }
        let _ = self.lens_visual.SetIsVisible(false);
        self.drawn_glass.replace(None);
    }

    pub fn release_backdrop(&self) {
        if let Some(lens) = self.lens.borrow_mut().as_mut() {
            lens.release();
        }
        self.hide_lens_layer();
    }

    pub fn release_idle(&self) {
        self.release_backdrop();
        let _ = self.content.SetBrush(None);
        self.surface.replace(None);
        self.surface_valid.set(false);
        if self.layers.iter().all(|l| l.shape.is_none()) {
            self.clear_frost();
        }
        self.trim();
    }

    fn ensure_content_interop(&self) -> Result<ICompositionDrawingSurfaceInterop> {
        if let Some((_, interop)) = self.surface.borrow().as_ref() {
            return Ok(interop.clone());
        }
        let surface = self.graphics.CreateDrawingSurface(
            Size {
                Width: self.size.0 as f32,
                Height: self.size.1 as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        self.content
            .SetBrush(&self.compositor.CreateSurfaceBrushWithSurface(&surface)?)?;
        self.content.SetSize(Vector2 {
            X: self.size.0 as f32,
            Y: self.size.1 as f32,
        })?;
        let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        self.surface.replace(Some((surface, interop.clone())));
        self.surface_valid.set(false);
        Ok(interop)
    }

    fn hide_lens_layer(&self) {
        let _ = self.lens_visual.SetIsVisible(false);
        let _ = self.lens_visual.SetBrush(None);
        self.lens_surface.replace(None);
        self.drawn_glass.replace(None);
    }

    fn ensure_lens_interop(&self) -> Result<ICompositionDrawingSurfaceInterop> {
        if let Some((_, interop)) = self.lens_surface.borrow().as_ref() {
            return Ok(interop.clone());
        }
        let surface = self.graphics.CreateDrawingSurface(
            Size {
                Width: self.size.0 as f32,
                Height: self.size.1 as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        self.lens_visual
            .SetBrush(&self.compositor.CreateSurfaceBrushWithSurface(&surface)?)?;
        self.lens_visual.SetSize(Vector2 {
            X: self.size.0 as f32,
            Y: self.size.1 as f32,
        })?;
        let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        self.lens_surface.replace(Some((surface, interop.clone())));
        Ok(interop)
    }

    pub fn redraw_lens(&self, frame: &Frame) -> Result<bool> {
        if !self.refracts() || frame.panes.is_empty() {
            self.hide_lens_layer();
            return Ok(false);
        }
        let generation = self.backdrop_gen.get();
        if self
            .drawn_glass
            .borrow()
            .as_ref()
            .is_some_and(|(drawn_gen, drawn_frame)| {
                *drawn_gen == generation && drawn_frame == frame
            })
        {
            return Ok(true);
        }
        let interop = self.ensure_lens_interop()?;
        let mut offset = POINT::default();
        let context: ID2D1DeviceContext = unsafe { interop.BeginDraw(None, &mut offset) }?;
        let rendered = match self.lens.borrow_mut().as_mut() {
            Some(lens) => target_texture(&context)
                .and_then(|surface| lens.render(frame, self.size, &surface, (offset.x, offset.y))),
            None => Ok(false),
        };
        let ended = unsafe { interop.EndDraw() };
        let ok = rendered.and_then(|drawn| ended.map(|()| drawn))?;
        if ok {
            self.lens_visual.SetIsVisible(true)?;
            self.drawn_glass.replace(Some((generation, frame.clone())));
        } else {
            self.hide_lens_layer();
        }
        Ok(ok)
    }

    pub fn trim(&self) {
        {
            let devices = self.devices.borrow();
            unsafe {
                devices.1.ClearResources(0);
                if let Ok(context) = devices.0.GetImmediateContext() {
                    context.ClearState();
                    context.Flush();
                }
            }
        }
        if let Some(dxgi) = self.dxgi.borrow().as_ref() {
            unsafe { dxgi.Trim() };
        }
    }

    pub fn surface_valid(&self) -> bool {
        self.surface_valid.get()
    }

    pub fn draw(
        &self,
        scale: f32,
        glass: Option<&Frame>,
        paint: impl FnOnce(&ID2D1DeviceContext) -> Result<()>,
    ) -> Result<()> {
        self.draw_region(scale, None, glass, paint)
    }

    pub fn draw_region(
        &self,
        scale: f32,
        dirty: Option<RECT>,
        glass: Option<&Frame>,
        paint: impl FnOnce(&ID2D1DeviceContext) -> Result<()>,
    ) -> Result<()> {
        match glass {
            Some(frame) => {
                self.redraw_lens(frame)?;
            }
            None => {
                if self.lens_surface.borrow().is_some() || self.drawn_glass.borrow().is_some() {
                    self.hide_lens_layer();
                }
            }
        }
        let interop = self.ensure_content_interop()?;
        let region = if self.surface_valid.get() {
            match dirty {
                Some(r) => {
                    let clamped = RECT {
                        left: r.left.clamp(0, self.size.0),
                        top: r.top.clamp(0, self.size.1),
                        right: r.right.clamp(0, self.size.0),
                        bottom: r.bottom.clamp(0, self.size.1),
                    };
                    if clamped.right <= clamped.left || clamped.bottom <= clamped.top {
                        return Ok(());
                    }
                    if clamped.left == 0
                        && clamped.top == 0
                        && clamped.right == self.size.0
                        && clamped.bottom == self.size.1
                    {
                        None
                    } else {
                        Some(clamped)
                    }
                }
                None => None,
            }
        } else {
            None
        };
        let mut offset = POINT::default();
        let context: ID2D1DeviceContext = match region {
            Some(rect) => unsafe { interop.BeginDraw(Some(&rect), &mut offset) }?,
            None => unsafe { interop.BeginDraw(None, &mut offset) }?,
        };
        let painted = match region {
            Some(rect) => {
                let shift = Matrix3x2::translation(
                    (offset.x - rect.left) as f32,
                    (offset.y - rect.top) as f32,
                );
                let clip = D2D_RECT_F {
                    left: rect.left as f32,
                    top: rect.top as f32,
                    right: rect.right as f32,
                    bottom: rect.bottom as f32,
                };
                unsafe {
                    context.SetTransform(&shift);
                    context.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
                    context.Clear(Some(&D2D1_COLOR_F::default()));
                    context.SetTransform(&(Matrix3x2::scale(scale, scale) * shift));
                }
                let res = paint(&context);
                unsafe { context.PopAxisAlignedClip() };
                res
            }
            None => {
                let shift = Matrix3x2::translation(offset.x as f32, offset.y as f32);
                unsafe {
                    context.SetTransform(&shift);
                    context.Clear(Some(&D2D1_COLOR_F::default()));
                    context.SetTransform(&(Matrix3x2::scale(scale, scale) * shift));
                }
                paint(&context)
            }
        };
        let ended = unsafe { interop.EndDraw() };
        let result = painted.and(ended);
        if result.is_ok() && region.is_none() {
            self.surface_valid.set(true);
        }
        result
    }
}

fn target_texture(context: &ID2D1DeviceContext) -> Result<ID3D11Texture2D> {
    let target: ID2D1Bitmap1 = unsafe { context.GetTarget() }?.cast()?;
    unsafe { target.GetSurface() }?.cast()
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    name: RefCell<HSTRING>,
    id: GUID,
    source: IGraphicsEffectSource,
    properties: Vec<(u32, IInspectable)>,
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }

    fn SetName(&self, name: &HSTRING) -> Result<()> {
        self.name.replace(name.clone());
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }

    fn GetNamedPropertyMapping(
        &self,
        _name: &PCWSTR,
        _index: *mut u32,
        _mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        Err(E_INVALIDARG.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.properties.len() as u32)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        self.properties
            .iter()
            .find(|(key, _)| *key == index)
            .map_or_else(|| Err(E_INVALIDARG.into()), |(_, value)| value.cast())
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(E_INVALIDARG.into())
        }
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

fn effect(
    name: &str,
    id: GUID,
    source: IGraphicsEffectSource,
    properties: Vec<(u32, IInspectable)>,
) -> IGraphicsEffect {
    Effect {
        name: RefCell::new(HSTRING::from(name)),
        id,
        source,
        properties,
    }
    .into()
}

fn frost(compositor: &Compositor, blur_radius: f32, vibrance: f32) -> Result<CompositionBrush> {
    let built = (|| -> Result<CompositionBrush> {
        let source: IGraphicsEffectSource =
            CompositionEffectSourceParameter::Create(&HSTRING::from("backdrop"))?.cast()?;
        let blur = effect(
            "frost",
            CLSID_D2D1GaussianBlur,
            source,
            vec![
                (
                    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                    PropertyValue::CreateSingle(blur_radius)?,
                ),
                (
                    D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
                    PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_SPEED.0 as u32)?,
                ),
                (
                    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                    PropertyValue::CreateUInt32(D2D1_BORDER_MODE_HARD.0 as u32)?,
                ),
            ],
        );
        let vivid = effect(
            "vivid",
            CLSID_D2D1Saturation,
            blur.cast()?,
            vec![(
                D2D1_SATURATION_PROP_SATURATION.0 as u32,
                PropertyValue::CreateSingle(vibrance)?,
            )],
        );
        let brush = compositor.CreateEffectFactory(&vivid)?.CreateBrush()?;
        brush.SetSourceParameter(
            &HSTRING::from("backdrop"),
            &compositor.CreateHostBackdropBrush()?,
        )?;
        brush.cast()
    })();
    match built {
        Ok(brush) => Ok(brush),
        Err(_) => compositor
            .CreateHostBackdropBrush()
            .and_then(|brush| brush.cast())
            .or_else(|_| {
                compositor
                    .CreateColorBrushWithColor(Color {
                        A: 230,
                        R: 22,
                        G: 20,
                        B: 20,
                    })
                    .and_then(|brush| brush.cast())
            }),
    }
}

fn display_adapter() -> Option<IDXGIAdapter> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let mut index = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(index) } {
        index += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        if unsafe { adapter.EnumOutputs(0) }.is_ok() {
            return adapter.cast().ok();
        }
    }
    None
}

type Devices = (ID2D1Device, Option<IDXGIDevice3>, ID3D11Device, bool);

thread_local! {
    static SHARED: RefCell<Option<Devices>> = const { RefCell::new(None) };
}

fn direct2d() -> Result<Devices> {
    let cached = SHARED.with(|slot| slot.borrow().clone());
    if let Some(devices) = cached
        && unsafe { devices.2.GetDeviceRemovedReason() }.is_ok()
    {
        return Ok(devices);
    }
    renew_direct2d()
}

fn renew_direct2d() -> Result<Devices> {
    let devices = create_direct2d()?;
    SHARED.with(|slot| slot.replace(Some(devices.clone())));
    Ok(devices)
}

pub fn release_shared() {
    SHARED.with(|slot| slot.replace(None));
}

pub fn shared_device() -> Result<(ID2D1Device, ID3D11Device)> {
    direct2d().map(|(d2d, _, d3d, _)| (d2d, d3d))
}

fn create_direct2d() -> Result<Devices> {
    let (device, hardware) = display_adapter()
        .and_then(|adapter| create_d3d(Some(&adapter), D3D_DRIVER_TYPE_UNKNOWN).ok())
        .map(|device| (device, true))
        .or_else(|| {
            [
                (D3D_DRIVER_TYPE_HARDWARE, true),
                (D3D_DRIVER_TYPE_WARP, false),
            ]
            .into_iter()
            .find_map(|(driver, hardware)| create_d3d(None, driver).ok().map(|d| (d, hardware)))
        })
        .ok_or_else(windows::core::Error::from_thread)?;
    let dxgi: IDXGIDevice = device.cast()?;
    let dxgi3 = dxgi.cast::<IDXGIDevice3>().ok();
    let factory: ID2D1Factory1 =
        unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
    let d2d = unsafe { factory.CreateDevice(&dxgi) }?;
    Ok((d2d, dxgi3, device, hardware))
}

fn create_d3d(adapter: Option<&IDXGIAdapter>, driver: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut device = None;
    unsafe {
        D3D11CreateDevice(
            adapter,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
    }?;
    device.ok_or_else(windows::core::Error::from_thread)
}
