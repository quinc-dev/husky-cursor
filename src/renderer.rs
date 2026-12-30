use crate::rig::{Prim, RigFrame, Uniforms, MAX_PRIMS};
use std::ffi::c_void;
use std::path::Path;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    ID3DBlob, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
    ID3D11RenderTargetView, ID3D11Texture2D, ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER,
    D3D11_BIND_RENDER_TARGET, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING, D3D11_VIEWPORT, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};

const SHADER_SRC: &str = include_str!("shader/cat.hlsl");
const D3DCOMPILE_OPTIMIZATION_LEVEL3: u32 = 1 << 15;

/// Premultiplied top-down BGRA memory surface backed by a GDI DIBSection
/// so both Direct3D 11 readback and `UpdateLayeredWindow` share one buffer.
pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub dc: HDC,
    pub bits: *mut u8,
    dib: HBITMAP,
    old: HGDIOBJ,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Result<Self, String> {
        let w = w.max(8);
        let h = h.max(8);
        unsafe {
            let dc = CreateCompatibleDC(HDC::default());
            if dc.is_invalid() {
                return Err("CreateCompatibleDC failed".into());
            }
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0)
                .map_err(|e| format!("CreateDIBSection failed: {e}"))?;
            let old = SelectObject(dc, dib);
            Ok(Self {
                w,
                h,
                dc,
                bits: bits as *mut u8,
                dib,
                old,
            })
        }
    }

    pub fn clear(&mut self) {
        let len = (self.w * self.h * 4) as usize;
        unsafe {
            std::ptr::write_bytes(self.bits, 0, len);
        }
    }

    /// Fraction of pixels with non-trivial alpha (used by headless `--self-test`).
    pub fn opaque_coverage(&self) -> f32 {
        let count = (self.w * self.h) as usize;
        let mut lit = 0usize;
        unsafe {
            let slice = std::slice::from_raw_parts(self.bits, count * 4);
            for px in slice.chunks_exact(4) {
                if px[3] > 20 {
                    lit += 1;
                }
            }
        }
        lit as f32 / count.max(1) as f32
    }

    /// Writes a 32-bit BGRA BMP flattened onto a light checkerboard so visual QA can inspect alpha cleanly.
    pub fn save_preview_bmp(&self, path: &Path) -> std::io::Result<()> {
        let w = self.w as u32;
        let h = self.h as u32;
        let row_bytes = w * 4;
        let pixel_bytes = row_bytes * h;
        let file_size = 54 + pixel_bytes;

        let mut buf = Vec::with_capacity(file_size as usize);
        buf.extend_from_slice(b"BM");
        buf.extend_from_slice(&file_size.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&54u32.to_le_bytes());

        buf.extend_from_slice(&40u32.to_le_bytes());
        buf.extend_from_slice(&(w as i32).to_le_bytes());
        buf.extend_from_slice(&(-(h as i32)).to_le_bytes()); // top-down
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&32u16.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&pixel_bytes.to_le_bytes());
        buf.extend_from_slice(&2835u32.to_le_bytes());
        buf.extend_from_slice(&2835u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());

        unsafe {
            let src = std::slice::from_raw_parts(self.bits, pixel_bytes as usize);
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    let (b, g, r, a) = (src[i] as f32, src[i + 1] as f32, src[i + 2] as f32, src[i + 3] as f32 / 255.0);
                    let checker = if ((x / 16) + (y / 16)) % 2 == 0 { 236.0 } else { 214.0 };
                    let inv = 1.0 - a;
                    buf.push((b + checker * inv).clamp(0.0, 255.0) as u8);
                    buf.push((g + checker * inv).clamp(0.0, 255.0) as u8);
                    buf.push((r + checker * inv).clamp(0.0, 255.0) as u8);
                    buf.push(255);
                }
            }
        }
        std::fs::write(path, buf)
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_invalid() {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.dib);
                let _ = DeleteDC(self.dc);
            }
        }
    }
}

struct Target {
    w: i32,
    h: i32,
    tex: ID3D11Texture2D,
    staging: [ID3D11Texture2D; 2],
    rtv: ID3D11RenderTargetView,
    idx: usize,
    primed: bool,
    last_used: u64,
}

pub struct Renderer {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb_u: ID3D11Buffer,
    cb_p: ID3D11Buffer,
    targets: Vec<Target>,
    clock: u64,
}

impl Renderer {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let mut dev = None;
            let mut ctx = None;
            let hr = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            );
            if hr.is_err() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    Some(&mut ctx),
                )
                .map_err(|e| format!("D3D11CreateDevice (WARP) failed: {e}"))?;
            }
            let dev = dev.ok_or("D3D11 device missing")?;
            let ctx = ctx.ok_or("D3D11 context missing")?;

            let vs_bytes = compile_shader_cached("vs\0", "vs_4_0\0")?;
            let ps_bytes = compile_shader_cached("fs\0", "ps_4_0\0")?;

            let mut vs = None;
            dev.CreateVertexShader(&vs_bytes, None, Some(&mut vs))
                .map_err(|e| format!("CreateVertexShader failed: {e}"))?;

            let mut ps = None;
            dev.CreatePixelShader(&ps_bytes, None, Some(&mut ps))
                .map_err(|e| format!("CreatePixelShader failed: {e}"))?;

            let cb_u = make_cb(&dev, std::mem::size_of::<Uniforms>())?;
            let cb_p = make_cb(&dev, std::mem::size_of::<Prim>() * MAX_PRIMS)?;

            Ok(Self {
                dev,
                ctx,
                vs: vs.ok_or("VS missing")?,
                ps: ps.ok_or("PS missing")?,
                cb_u,
                cb_p,
                targets: Vec::with_capacity(6),
                clock: 0,
            })
        }
    }

    fn reset(&mut self) -> Result<(), String> {
        let fresh = Self::new()?;
        *self = fresh;
        Ok(())
    }

    fn get_target(&mut self, w: i32, h: i32) -> Result<usize, String> {
        self.clock += 1;
        if let Some(idx) = self.targets.iter().position(|t| t.w == w && t.h == h) {
            self.targets[idx].last_used = self.clock;
            return Ok(idx);
        }
        if self.targets.len() >= 6 {
            if let Some((oldest_idx, _)) = self
                .targets
                .iter()
                .enumerate()
                .min_by_key(|(_, t)| t.last_used)
            {
                self.targets.remove(oldest_idx);
            }
        }
        unsafe {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w as u32,
                Height: h as u32,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let mut tex = None;
            self.dev
                .CreateTexture2D(&desc, None, Some(&mut tex))
                .map_err(|e| format!("CreateTexture2D failed: {e}"))?;
            let tex = tex.ok_or("tex missing")?;

            let mut sdesc = desc;
            sdesc.Usage = D3D11_USAGE_STAGING;
            sdesc.BindFlags = 0;
            sdesc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut st0 = None;
            self.dev
                .CreateTexture2D(&sdesc, None, Some(&mut st0))
                .map_err(|e| format!("CreateTexture2D staging0 failed: {e}"))?;
            let mut st1 = None;
            self.dev
                .CreateTexture2D(&sdesc, None, Some(&mut st1))
                .map_err(|e| format!("CreateTexture2D staging1 failed: {e}"))?;
            let staging = [st0.ok_or("staging0 missing")?, st1.ok_or("staging1 missing")?];

            let mut rtv = None;
            self.dev
                .CreateRenderTargetView(&tex, None, Some(&mut rtv))
                .map_err(|e| format!("CreateRenderTargetView failed: {e}"))?;
            let rtv = rtv.ok_or("rtv missing")?;

            self.targets.push(Target {
                w,
                h,
                tex,
                staging,
                rtv,
                idx: 0,
                primed: false,
                last_used: self.clock,
            });
            Ok(self.targets.len() - 1)
        }
    }

    pub fn draw(&mut self, frame: &RigFrame, surface: &mut Surface, scale: f32) -> Result<(), String> {
        if self.draw_inner(frame, surface, scale).is_err() {
            self.reset()?;
            self.draw_inner(frame, surface, scale)?;
        }
        Ok(())
    }

    fn draw_inner(&mut self, frame: &RigFrame, surface: &mut Surface, scale: f32) -> Result<(), String> {
        let n = frame.prims.len().min(MAX_PRIMS);
        let mut u = frame.u;
        u.view.x = scale;
        u.view.y = surface.h as f32;
        u.view.z = n as f32;

        let mut prim_buf = [Prim::default(); MAX_PRIMS];
        prim_buf[..n].copy_from_slice(&frame.prims[..n]);

        let tidx = self.get_target(surface.w, surface.h)?;
        unsafe {
            let ctx = &self.ctx;
            ctx.UpdateSubresource(&self.cb_u, 0, None, &u as *const Uniforms as *const c_void, 0, 0);
            ctx.UpdateSubresource(
                &self.cb_p,
                0,
                None,
                prim_buf.as_ptr() as *const c_void,
                0,
                0,
            );

            let t = &self.targets[tidx];
            let rtvs = [Some(t.rtv.clone())];
            ctx.OMSetRenderTargets(Some(&rtvs), None);
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: surface.w as f32,
                Height: surface.h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            ctx.RSSetViewports(Some(&[vp]));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            let cbs = [Some(self.cb_u.clone()), Some(self.cb_p.clone())];
            ctx.PSSetConstantBuffers(0, Some(&cbs));
            ctx.Draw(3, 0);
            // Double-buffered async staging ping-pong: eliminates GPU->CPU pipeline stalls!
            let t = &mut self.targets[tidx];
            let write_i = t.idx;
            let read_i = if t.primed { 1 - write_i } else { write_i };
            ctx.CopyResource(&t.staging[write_i], &t.tex);

            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(&t.staging[read_i], 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .map_err(|e| format!("Map staging failed: {e}"))?;

            let row_bytes = (surface.w * 4) as usize;
            let src_base = mapped.pData as *const u8;
            let pitch = mapped.RowPitch as usize;
            for y in 0..surface.h as usize {
                std::ptr::copy_nonoverlapping(
                    src_base.add(y * pitch),
                    surface.bits.add(y * row_bytes),
                    row_bytes,
                );
            }
            ctx.Unmap(&t.staging[read_i], 0);
            t.primed = true;
            t.idx = 1 - write_i;
        }
        Ok(())
    }
}

fn compile_shader_cached(entry: &str, target: &str) -> Result<Vec<u8>, String> {
    // Simple deterministic FNV-1a hash of shader source + entry + target for cache key.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in SHADER_SRC.bytes().chain(entry.bytes()).chain(target.bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let cache_dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("husky-cursor")
        .join("shaders");
    let tag = entry.trim_end_matches('\0');
    let cache_file = cache_dir.join(format!("{tag}_{h:016x}.dxbc"));
    if let Ok(bytes) = std::fs::read(&cache_file) {
        if bytes.len() >= 32 {
            return Ok(bytes);
        }
    }
    let blob = compile_shader(entry, target)?;
    let bytes = unsafe {
        std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize())
            .to_vec()
    };
    let _ = std::fs::create_dir_all(&cache_dir);
    let _ = std::fs::write(&cache_file, &bytes);
    Ok(bytes)
}

fn compile_shader(entry: &str, target: &str) -> Result<ID3DBlob, String> {
    let mut code = None;
    let mut err = None;
    let src_name = b"cat.hlsl\0";
    let hr = unsafe {
        D3DCompile(
            SHADER_SRC.as_ptr() as *const c_void,
            SHADER_SRC.len(),
            PCSTR(src_name.as_ptr()),
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(target.as_ptr()),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut err),
        )
    };
    if hr.is_err() {
        let msg = if let Some(blob) = err {
            unsafe {
                let slice = std::slice::from_raw_parts(
                    blob.GetBufferPointer() as *const u8,
                    blob.GetBufferSize(),
                );
                String::from_utf8_lossy(slice).trim().to_string()
            }
        } else {
            format!("{hr:?}")
        };
        return Err(format!("HLSL compile error ({entry}): {msg}"));
    }
    code.ok_or_else(|| "D3DCompile returned empty blob".into())
}

fn make_cb(dev: &ID3D11Device, bytes: usize) -> Result<ID3D11Buffer, String> {
    let aligned = ((bytes + 15) / 16 * 16) as u32;
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: aligned,
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        ..Default::default()
    };
    let mut buf = None;
    unsafe {
        dev.CreateBuffer(&desc, None, Some(&mut buf))
            .map_err(|e| format!("CreateBuffer failed: {e}"))?;
    }
    buf.ok_or_else(|| "Constant buffer missing".into())
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn pcwstr(buf: &[u16]) -> PCWSTR {
    PCWSTR(buf.as_ptr())
}
