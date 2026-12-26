//! The graphics card (or Windows' own stand-in for one): turns a picture of the screen into what a packer wants, and back again.
//! Two small programs on the card do the colours and the size, so it works the same on every make.
use windows::{Win32::{Foundation::HMODULE, Graphics::{Direct3D::{Fxc::D3DCompile, *}, Direct3D11::*, Dxgi::{Common::*, *}}}, core::{Interface, PCSTR, Result, s}};

const CODE: &str = r#"
Texture2D a : register(t0); Texture2D b : register(t1); SamplerState s : register(s0); cbuffer c : register(b0) { float4 k; }
struct V { float4 p : SV_Position; float2 u : TEXCOORD0; };
V vs(uint i : SV_VertexID) { V o; o.u = float2((i << 1) & 2, i & 2); o.p = float4(o.u * float2(2, -2) + float2(-1, 1), 0, 1); return o; }
float y(V v) : SV_Target { return dot(a.Sample(s, v.u * k.xy).rgb, float3(0.1826, 0.6142, 0.0620)) + 0.0627; }
float2 uv(V v) : SV_Target { float3 c = a.Sample(s, v.u * k.xy).rgb; return float2(dot(c, float3(-0.1006, -0.3386, 0.4392)), dot(c, float3(0.4392, -0.3989, -0.0403))) + 0.502; }
float4 small(V v) : SV_Target { float2 u = v.u * k.xy, d = float2(ddx(u.x), ddy(u.y)) * 0.25; return float4((a.Sample(s, u + d).rgb + a.Sample(s, u - d).rgb + a.Sample(s, u + float2(d.x, -d.y)).rgb + a.Sample(s, u + float2(-d.x, d.y)).rgb) / 4, 1); }
float4 rgb(V v) : SV_Target { float l = 1.1644 * (a.Sample(s, v.u * k.xy).r - 0.0627); float2 m = b.Sample(s, v.u * k.xy).rg - 0.502;
  if (k.z > 0.5) return float4(saturate(float3(l + 1.5960 * m.y, l - 0.3918 * m.x - 0.8130 * m.y, l + 2.0172 * m.x)), 1);
  return float4(saturate(float3(l + 1.7927 * m.y, l - 0.2132 * m.x - 0.5329 * m.y, l + 2.1124 * m.x)), 1); }
"#;
fn compile(what: PCSTR, kind: PCSTR) -> Result<Vec<u8>> { let mut o = None; unsafe { D3DCompile(CODE.as_ptr() as _, CODE.len(), None, None, None, what, kind, 0, 0, &mut o, None)? } let o = o.expect("code"); Ok(unsafe { std::slice::from_raw_parts(o.GetBufferPointer() as *const u8, o.GetBufferSize()) }.to_vec()) }

pub struct Card { pub dev: ID3D11Device, pub ctx: ID3D11DeviceContext, vs: ID3D11VertexShader, y: ID3D11PixelShader, uv: ID3D11PixelShader, rgb: ID3D11PixelShader, small: ID3D11PixelShader, sam: ID3D11SamplerState, con: ID3D11Buffer }
impl Card {
    pub fn new() -> Result<Self> { unsafe {
        let mut r = None; for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] { let (mut d, mut c) = (None, None); if D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)).is_ok() && let (Some(d), Some(c)) = (d, c) { r = Some((d, c)); break } }
        let (dev, ctx) = r.ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))?; if let Ok(m) = ctx.cast::<ID3D11Multithread>() { let _ = m.SetMultithreadProtected(true); }
        let mut vs = None; dev.CreateVertexShader(&compile(s!("vs"), s!("vs_4_0"))?, None, Some(&mut vs))?; let ps = |n| -> Result<ID3D11PixelShader> { let mut p = None; dev.CreatePixelShader(&compile(n, s!("ps_4_0"))?, None, Some(&mut p))?; Ok(p.expect("a program")) }; let (y, uv, rgb, small) = (ps(s!("y"))?, ps(s!("uv"))?, ps(s!("rgb"))?, ps(s!("small"))?);
        let mut sam = None; dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, ..Default::default() }, Some(&mut sam))?;
        let mut con = None; dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut con))?;
        Ok(Card { dev, ctx, vs: vs.unwrap(), y, uv, rgb, small, sam: sam.unwrap(), con: con.unwrap() })
    } }
    pub fn picture(&self, w: u32, h: u32, f: DXGI_FORMAT, bind: i32, read: bool) -> Result<ID3D11Texture2D> { let mut t = None; unsafe { self.dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: f, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: if read { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT }, BindFlags: bind as u32, CPUAccessFlags: if read { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 }, MiscFlags: 0 }, None, Some(&mut t))? } Ok(t.expect("a picture")) }
    pub fn look(&self, t: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> { let mut v = None; unsafe { self.dev.CreateShaderResourceView(t, None, Some(&mut v))? } Ok(v.expect("a view")) }
    fn draw(&self, to: &ID3D11RenderTargetView, at: D3D11_VIEWPORT, ps: &ID3D11PixelShader, from: &[Option<ID3D11ShaderResourceView>], k: [f32; 4]) { unsafe {
        let c = &self.ctx; c.UpdateSubresource(&self.con, 0, None, k.as_ptr() as _, 0, 0); c.OMSetRenderTargets(Some(&[Some(to.clone())]), None); c.RSSetViewports(Some(&[at])); c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST); c.IASetInputLayout(None); c.VSSetShader(&self.vs, None); c.PSSetShader(ps, None); c.PSSetConstantBuffers(0, Some(&[Some(self.con.clone())])); c.PSSetSamplers(0, Some(&[Some(self.sam.clone())])); c.PSSetShaderResources(0, Some(from)); c.Draw(3, 0); c.PSSetShaderResources(0, Some(&[None, None])); c.OMSetRenderTargets(Some(&[None]), None);
    } }
    fn target(&self, t: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> { let mut v = None; unsafe { self.dev.CreateRenderTargetView(t, None, Some(&mut v))? } Ok(v.expect("a target")) }
}
fn whole(w: u32, h: u32) -> D3D11_VIEWPORT { D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() } }

/// From the screen to NV12 in ordinary memory, in the size that is wanted.
pub struct Shrink { w: u32, h: u32, y: [ID3D11Texture2D; 2], uv: [ID3D11Texture2D; 2], ty: ID3D11RenderTargetView, tuv: ID3D11RenderTargetView }
impl Shrink {
    pub fn new(c: &Card, w: u32, h: u32) -> Result<Self> { let r = D3D11_BIND_RENDER_TARGET.0; let y = [c.picture(w, h, DXGI_FORMAT_R8_UNORM, r, false)?, c.picture(w, h, DXGI_FORMAT_R8_UNORM, 0, true)?]; let uv = [c.picture(w / 2, h / 2, DXGI_FORMAT_R8G8_UNORM, r, false)?, c.picture(w / 2, h / 2, DXGI_FORMAT_R8G8_UNORM, 0, true)?]; let (ty, tuv) = (c.target(&y[0])?, c.target(&uv[0])?); Ok(Shrink { w, h, y, uv, ty, tuv }) }
    pub fn size(&self) -> (u32, u32) { (self.w, self.h) }
    /// `part`: how much of the picture is really the window.
    pub fn run(&self, c: &Card, from: &ID3D11ShaderResourceView, part: (f32, f32)) -> Result<Vec<u8>> {
        let (k, f) = ([part.0, part.1, 0.0, 0.0], [Some(from.clone())]); c.draw(&self.ty, whole(self.w, self.h), &c.y, &f, k); c.draw(&self.tuv, whole(self.w / 2, self.h / 2), &c.uv, &f, k); let mut o = Vec::with_capacity((self.w * self.h * 3 / 2) as usize);
        for (t, rows) in [(&self.y, self.h), (&self.uv, self.h / 2)] { unsafe { c.ctx.CopyResource(&t[1], &t[0]); let mut m = D3D11_MAPPED_SUBRESOURCE::default(); c.ctx.Map(&t[1], 0, D3D11_MAP_READ, 0, Some(&mut m))?; for r in 0..rows { o.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add((r * m.RowPitch) as usize), self.w as usize)) } c.ctx.Unmap(&t[1], 0) } } Ok(o)
    }
}

/// A small picture in ordinary memory, for myself.
pub struct Small { w: u32, h: u32, p: [ID3D11Texture2D; 2], to: ID3D11RenderTargetView }
impl Small {
    pub fn new(c: &Card, w: u32, h: u32) -> Result<Self> { let p = [c.picture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET.0, false)?, c.picture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, 0, true)?]; let to = c.target(&p[0])?; Ok(Small { w, h, p, to }) }
    pub fn size(&self) -> (u32, u32) { (self.w, self.h) }
    pub fn run(&self, c: &Card, from: &ID3D11ShaderResourceView, part: (f32, f32)) -> Result<Vec<u8>> {
        c.draw(&self.to, whole(self.w, self.h), &c.small, &[Some(from.clone())], [part.0, part.1, 0.0, 0.0]); let mut o = Vec::with_capacity((self.w * self.h * 4) as usize);
        unsafe { c.ctx.CopyResource(&self.p[1], &self.p[0]); let mut m = D3D11_MAPPED_SUBRESOURCE::default(); c.ctx.Map(&self.p[1], 0, D3D11_MAP_READ, 0, Some(&mut m))?; for r in 0..self.h { o.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add((r * m.RowPitch) as usize), self.w as usize * 4)) } c.ctx.Unmap(&self.p[1], 0) } Ok(o)
    }
}

/// The friend's pictures on a sheet that the window shows.
pub struct Sheet { pub chain: IDXGISwapChain1, w: u32, h: u32, to: Option<ID3D11RenderTargetView>, pic: Option<(u32, u32, ID3D11Texture2D, ID3D11Texture2D, ID3D11ShaderResourceView, ID3D11ShaderResourceView)>, k: [f32; 4] }
impl Sheet {
    pub fn new(c: &Card, w: u32, h: u32) -> Result<Self> { unsafe { let f: IDXGIFactory2 = c.dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?; let (w, h) = (w.max(8), h.max(8)); let chain = f.CreateSwapChainForComposition(&c.dev, &DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, /* one on the screen, one that waits for it, and one to draw on: so drawing never has to wait for the screen */ BufferCount: 3, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() }, None)?; Ok(Sheet { chain, w, h, to: None, pic: None, k: [1.0, 1.0, 0.0, 0.0] }) } }
    pub fn resize(&mut self, w: u32, h: u32, scale: f32) { let (w, h) = (w.max(8), h.max(8)); unsafe { if (w, h) != (self.w, self.h) { self.to = None; if self.chain.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).is_ok() { self.w = w; self.h = h } } if let Ok(c) = self.chain.cast::<IDXGISwapChain2>() { let s = 1.0 / scale.max(0.1); let _ = c.SetMatrixTransform(&DXGI_MATRIX_3X2_F { _11: s, _22: s, ..Default::default() }); } } }
    /// NV12 in memory: `stride` bytes a row, `rows` rows of light before the colours, of which `w` x `h` are the picture.
    pub fn put(&mut self, c: &Card, d: &[u8], stride: u32, rows: u32, w: u32, h: u32, old: bool) -> Result<()> {
        if d.len() < (stride * rows * 3 / 2) as usize || w == 0 || h == 0 { return Ok(()) } if self.pic.as_ref().is_none_or(|p| (p.0, p.1) != (stride, rows)) { let b = D3D11_BIND_SHADER_RESOURCE.0; let y = c.picture(stride, rows, DXGI_FORMAT_R8_UNORM, b, false)?; let uv = c.picture(stride / 2, rows / 2, DXGI_FORMAT_R8G8_UNORM, b, false)?; let (a, e) = (c.look(&y)?, c.look(&uv)?); self.pic = Some((stride, rows, y, uv, a, e)) }
        let p = self.pic.as_ref().expect("made"); unsafe { c.ctx.UpdateSubresource(&p.2, 0, None, d.as_ptr() as _, stride, 0); c.ctx.UpdateSubresource(&p.3, 0, None, d[(stride * rows) as usize..].as_ptr() as _, stride, 0) } self.k = [w as f32 / stride as f32, h as f32 / rows as f32, old as u8 as f32, w as f32 / h as f32]; self.draw(c)
    }
    pub fn draw(&mut self, c: &Card) -> Result<()> {
        if self.to.is_none() { let t: ID3D11Texture2D = unsafe { self.chain.GetBuffer(0)? }; self.to = Some(c.target(&t)?) } let (to, Some(p)) = (self.to.as_ref().expect("made"), &self.pic) else { return Ok(()) }; let (w, h, r) = (self.w as f32, self.h as f32, self.k[3]); let (vw, vh) = if w / h > r { (h * r, h) } else { (w, w / r) };
        unsafe { c.ctx.ClearRenderTargetView(to, &[0.0, 0.0, 0.0, 1.0]) } c.draw(to, D3D11_VIEWPORT { TopLeftX: ((w - vw) / 2.0).round(), TopLeftY: ((h - vh) / 2.0).round(), Width: vw.round(), Height: vh.round(), MinDepth: 0.0, MaxDepth: 1.0 }, &c.rgb, &[Some(p.4.clone()), Some(p.5.clone())], self.k); unsafe { self.chain.Present(0, DXGI_PRESENT(0)).ok() }
    }
}
